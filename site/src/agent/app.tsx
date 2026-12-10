import {
  Button,
  Checkbox,
  Combobox,
  ContextMenu,
  Glass,
  Input,
  Menu,
  Progress,
  ScrollArea,
  SearchField,
  SegmentedControl,
  Select,
  Sidebar,
  SidebarContent,
  SidebarFooter,
  SidebarGroup,
  SidebarGroupAction,
  SidebarGroupContent,
  SidebarGroupLabel,
  SidebarHeader,
  SidebarInset,
  SidebarMenu,
  SidebarMenuAction,
  SidebarMenuBadge,
  SidebarMenuButton,
  SidebarMenuItem,
  SidebarMenuSub,
  SidebarMenuSubButton,
  SidebarMenuSubItem,
  SidebarProvider,
  SidebarSeparator,
  SidebarTrigger,
  Spinner,
  Stepper,
  Slider,
  Switch,
  TabBar,
  Toolbar,
  ToolbarTitle,
  useSidebar,
} from "glisse";
import {
  memo,
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type CSSProperties,
  type KeyboardEvent as ReactKeyboardEvent,
  type ReactNode,
} from "react";

import { WALLPAPERS, Wallpaper } from "../backdrops/wallpaper";
import { CHANGES, INITIAL_THREADS, LOG_LINES, MODELS, MODEL_LABEL, SKILLS, SUGGESTIONS, type Message, type Part, type Thread, type ToolPart } from "./data";
import { AuroraMark, Icon, type IconName } from "./icons";
import { PerformanceHUD } from "./performance";
import { RichText } from "./rich";
import { ACCENTS, DeleteDialog, EnvironmentSheet, RenameDialog, SettingsModal, type SettingsValues, type ThemeChoice } from "./settings";
import "./agent.css";

const DEFAULTS: SettingsValues = {
  theme: "system",
  accent: "blue",
  wallpaper: "ipad",
  motion: true,
  glassBlur: 34,
  hud: true,
  contrast: false,
  name: "Kelvin",
  maxTurns: 8,
  mode: "chat",
};

const STORE = "glisse-agent-settings";

function loadSettings(): SettingsValues {
  try {
    const raw = localStorage.getItem(STORE);
    if (!raw) return DEFAULTS;
    const found = JSON.parse(raw) as Partial<SettingsValues>;
    // A former build had a business-level lite mode; its key is not kept.
    const held = { ...found } as Record<string, unknown>;
    delete held.glass;
    return {
      ...DEFAULTS,
      ...(held as Partial<SettingsValues>),
      theme: found.theme === "light" || found.theme === "dark" || found.theme === "system" ? found.theme : DEFAULTS.theme,
      wallpaper: found.wallpaper && found.wallpaper in WALLPAPERS ? found.wallpaper : DEFAULTS.wallpaper,
      accent: ACCENTS.some((accent) => accent.value === found.accent) ? found.accent! : DEFAULTS.accent,
    };
  } catch {
    return DEFAULTS;
  }
}

function useSystemTheme(): "light" | "dark" {
  const [system, setSystem] = useState<"light" | "dark">(() =>
    typeof matchMedia === "function" && matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light",
  );
  useEffect(() => {
    const query = matchMedia("(prefers-color-scheme: dark)");
    const read = () => setSystem(query.matches ? "dark" : "light");
    query.addEventListener("change", read);
    return () => query.removeEventListener("change", read);
  }, []);
  return system;
}

const clock = () => new Intl.DateTimeFormat("en", { hour: "2-digit", minute: "2-digit", hour12: false }).format(new Date());
const uid = (prefix: string) => `${prefix}-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 6)}`;

/** What a sidebar row shows: its messages, which change every streamed word, aren't in it. */
const threadMark = (thread: Thread) =>
  [thread.id, thread.title, thread.repo, thread.branch, thread.group, thread.updated, thread.pinned ?? false, thread.unread ?? 0, thread.status].join("|");
const sameThreads = (a: Thread[], b: Thread[]) => a.length === b.length && a.every((thread, i) => threadMark(thread) === threadMark(b[i]!));
/** Progress in steps: a bar needn't repaint for every hundredth. */
const progressStep = (progress: number, steps = 8) => Math.round(progress * steps);

const REPLY = (prompt: string) => {
  const said = prompt.replace(/\s+/g, " ").trim();
  const short = said.length > 78 ? `${said.slice(0, 78)}…` : said;
  if (/run it|visual|screenshot|check/i.test(said)) {
    return `Running the visual check now. I'll capture the five scenes at 1× and 2×, compare them against the last good run, and leave the diffs on the thread.\n\nThe glass stays live while it runs, so you can keep scrolling — the check reads from its own compositor layer and won't block the composer.`;
  }
  return `On it. I'll keep “${short}” scoped to the agent surface and measure the frame budget before and after.\n\nFirst I'm reading the parts that paint, then I'll make the smallest change that removes the extra surface. Nothing global, nothing that changes how the glass looks.`;
};

/** The model's answer, as a run: text typed out, then a tool that reports, then a closing line. */
function useRun(
  activeId: string,
  setThreads: React.Dispatch<React.SetStateAction<Thread[]>>,
) {
  const [running, setRunning] = useState(false);
  const [progress, setProgress] = useState(0);
  const run = useRef<{ threadId: string; botId: string } | null>(null);
  const timers = useRef<number[]>([]);
  const intervals = useRef<number[]>([]);

  const clear = useCallback(() => {
    for (const timer of timers.current) clearTimeout(timer);
    for (const timer of intervals.current) clearInterval(timer);
    timers.current = [];
    intervals.current = [];
  }, []);

  useEffect(() => clear, [clear]);

  const patch = useCallback(
    (threadId: string, messageId: string, change: (message: Message) => Message) => {
      setThreads((now) =>
        now.map((thread) =>
          thread.id === threadId
            ? { ...thread, messages: thread.messages.map((message) => (message.id === messageId ? change(message) : message)) }
            : thread,
        ),
      );
    },
    [setThreads],
  );

  const stop = useCallback(() => {
    const held = run.current;
    clear();
    if (held) {
      patch(held.threadId, held.botId, (message) => ({
        ...message,
        streaming: false,
        parts: [
          ...message.parts.map((part) =>
            part.kind === "tool" && part.state === "running"
              ? { ...part, state: "done" as const, progress: false, output: "stopped" }
              : part,
          ),
          { kind: "text" as const, text: "*Stopped here.*" },
        ],
      }));
      setThreads((now) => now.map((thread) => (thread.id === held.threadId ? { ...thread, status: "waiting" } : thread)));
    }
    run.current = null;
    setRunning(false);
    setProgress(0);
  }, [clear, patch, setThreads]);

  const send = useCallback(
    (text: string, model: string) => {
      const prompt = text.trim();
      if (!prompt || running) return;
      const threadId = activeId;
      const user: Message = { id: uid("u"), role: "user", at: clock(), parts: [{ kind: "text", text: prompt }] };
      const botId = uid("a");
      const bot: Message = {
        id: botId,
        role: "assistant",
        at: clock(),
        model: MODEL_LABEL[model] ?? "Aurora Pro",
        parts: [{ kind: "text", text: "" }],
        streaming: true,
      };
      setThreads((now) =>
        now.map((thread) =>
          thread.id === threadId
            ? { ...thread, messages: [...thread.messages, user, bot], status: "running", updated: "now", unread: 0 }
            : thread,
        ),
      );
      setRunning(true);
      setProgress(0.03);
      run.current = { threadId, botId };

      const reply = REPLY(prompt);
      let shown = 0;
      const typing = window.setInterval(() => {
        shown = Math.min(reply.length, shown + 3 + Math.floor(Math.random() * 4));
        patch(threadId, botId, (message) => ({ ...message, parts: [{ kind: "text", text: reply.slice(0, shown) }] }));
        setProgress(Math.min(0.82, 0.05 + (shown / reply.length) * 0.66));
        if (shown >= reply.length) {
          clearInterval(typing);
          timers.current.push(
            window.setTimeout(() => {
              patch(threadId, botId, (message) => ({
                ...message,
                parts: [
                  ...message.parts,
                  {
                    kind: "tool",
                    title: "Ran",
                    detail: "pnpm test --filter agent",
                    state: "running",
                    progress: true,
                    command: "pnpm test --filter agent",
                    output: "starting…",
                  },
                ],
              }));
              setProgress(0.86);
            }, 300),
          );
          timers.current.push(
            window.setTimeout(() => {
              patch(threadId, botId, (message) => ({
                ...message,
                parts: message.parts.map((part) =>
                  part.kind === "tool" ? { ...part, state: "done" as const, progress: false, output: "✓ 24 passed (1.84s)\n  12 composer · 8 inspector · 4 morph" } : part,
                ),
              }));
              setProgress(0.96);
            }, 1600),
          );
          timers.current.push(
            window.setTimeout(() => {
              patch(threadId, botId, (message) => ({
                ...message,
                streaming: false,
                parts: [
                  ...message.parts,
                  {
                    kind: "text",
                    text: "The run is clean, and the thread keeps its scroll while the glass moves. Want me to take the same change to the tab bar's lens?",
                  },
                ],
              }));
              setThreads((now) => now.map((thread) => (thread.id === threadId ? { ...thread, status: "review" } : thread)));
              run.current = null;
              setRunning(false);
              setProgress(0);
            }, 2500),
          );
        }
      }, 34);
      intervals.current.push(typing);
    },
    [activeId, patch, running, setThreads],
  );

  return { running, progress, send, stop };
}

/* The window's bar: the thread it is on, and what is done to the whole app. */
function AppBarView({
  thread,
  running,
  inspector,
  hud,
  onInspector,
  onHud,
  onEnvironment,
  onSettings,
  onTheme,
  theme,
}: {
  thread: Thread;
  running: boolean;
  inspector: boolean;
  hud: boolean;
  onInspector: () => void;
  onHud: () => void;
  onEnvironment: () => void;
  onSettings: () => void;
  onTheme: () => void;
  theme: "light" | "dark";
}) {
  return (
    <Toolbar
      aria-label="Aurora"
      className="agent-bar"
      items={[
        <ToolbarTitle key="title" className="agent-bar-title" title="Aurora" subtitle={`${thread.repo} · ${thread.branch}`} />,
        "spacer",
        <span key="state" className="agent-live" data-running={(running || thread.status === "running") || undefined}>
          {running || thread.status === "running" ? <Spinner size="sm" /> : <i aria-hidden />}
          {running ? "Working" : thread.status === "running" ? "Checking" : thread.status === "review" ? "Ready to review" : "Ready"}
        </span>,
        [
          { label: "Environment", icon: <Icon name="globe" />, onSelect: onEnvironment },
          { label: "Inspector", icon: <Icon name="panel-right" />, pressed: inspector, onSelect: onInspector },
          { label: "Performance", icon: <Icon name="gauge" />, pressed: hud, onSelect: onHud },
        ],
        [
          { label: `Switch to the ${theme === "dark" ? "light" : "dark"} theme`, icon: <Icon name={theme === "dark" ? "sun" : "moon"} />, onSelect: onTheme },
          { label: "Settings", icon: <Icon name="gear" />, onSelect: onSettings },
        ],
      ]}
    />
  );
}

const AppBar = memo(
  AppBarView,
  (a, b) =>
    a.running === b.running &&
    a.inspector === b.inspector &&
    a.hud === b.hud &&
    a.theme === b.theme &&
    a.thread.repo === b.thread.repo &&
    a.thread.branch === b.thread.branch &&
    a.thread.status === b.thread.status &&
    a.onInspector === b.onInspector &&
    a.onHud === b.onHud &&
    a.onEnvironment === b.onEnvironment &&
    a.onSettings === b.onSettings &&
    a.onTheme === b.onTheme,
);

function SidebarSearch({ value, onValueChange }: { value: string; onValueChange: (value: string) => void }) {
  const field = useRef<HTMLInputElement>(null);
  const { isMobile, setOpen, setOpenMobile } = useSidebar();
  useEffect(() => {
    const pressed = (event: KeyboardEvent) => {
      if (event.key !== "/" || event.metaKey || event.ctrlKey || event.altKey || event.defaultPrevented) return;
      if ((event.target as HTMLElement | null)?.closest("input, textarea, select, [contenteditable]")) return;
      event.preventDefault();
      if (isMobile) setOpenMobile(true);
      else setOpen(true);
      requestAnimationFrame(() => field.current?.focus());
    };
    document.addEventListener("keydown", pressed);
    return () => document.removeEventListener("keydown", pressed);
  }, [isMobile, setOpen, setOpenMobile]);
  return (
    <div className="agent-sidebar-search">
      <SearchField
        ref={field}
        aria-label="Search threads"
        placeholder="Search"
        trailing={value ? null : <kbd aria-hidden>/</kbd>}
        value={value}
        onValueChange={onValueChange}
        onKeyDown={(event) => {
          if (event.key === "Escape" && !value) event.currentTarget.blur();
        }}
      />
    </div>
  );
}

const STATUS = {
  running: { label: "Running", icon: "bolt" as IconName },
  review: { label: "Review", icon: "check" as IconName },
  done: { label: "Done", icon: "check" as IconName },
  waiting: { label: "Waiting", icon: "clock" as IconName },
};

function ThreadNavView({
  threads,
  activeId,
  query,
  name,
  onQuery,
  onSelect,
  onNew,
  onPin,
  onRename,
  onDelete,
  onSkill,
  onSettings,
  onSay,
}: {
  threads: Thread[];
  activeId: string;
  query: string;
  name: string;
  onQuery: (query: string) => void;
  onSelect: (id: string) => void;
  onNew: () => void;
  onPin: (id: string) => void;
  onRename: (thread: Thread) => void;
  onDelete: (thread: Thread) => void;
  onSkill: (skill: string) => void;
  onSettings: () => void;
  onSay: (message: string) => void;
}) {
  const [contextId, setContextId] = useState(activeId);
  const found = query.trim().toLowerCase();
  const matching = threads.filter((thread) =>
    [thread.title, thread.repo, thread.branch, thread.summary].some((value) => value.toLowerCase().includes(found)),
  );
  const groups = ["Pinned", "Today", "Yesterday", "Previous 7 Days"]
    .map((title) => ({
      title,
      threads:
        title === "Pinned"
          ? matching.filter((thread) => thread.pinned)
          : matching.filter((thread) => !thread.pinned && thread.group === title),
    }))
    .filter((group) => group.threads.length > 0);
  const context = threads.find((thread) => thread.id === contextId) ?? threads[0]!;
  const initial = name.trim().slice(0, 1).toUpperCase() || "K";

  return (
    <Sidebar aria-label="Threads" className="agent-sidebar" data-lg-own-backdrop value={activeId} onValueChange={onSelect}>
      <SidebarHeader>
        <div className="agent-sidebar-top">
          <div className="agent-lights" aria-hidden>
            <span data-light="close" />
            <span data-light="minimise" />
            <span data-light="zoom" />
          </div>
          <SidebarTrigger />
        </div>
        <div className="agent-brand">
          <AuroraMark size={25} />
          <span className="agent-brand-name">Aurora</span>
          <span className="agent-brand-tag">Agent</span>
        </div>
        <SidebarSearch value={query} onValueChange={onQuery} />
        <div className="agent-new-row">
          <Button variant="filled" icon={<Icon name="plus" />} className="agent-new" onClick={onNew}>
            New agent
          </Button>
          <Menu
            aria-label="New agent options"
            icon={<Icon name="chevron-down" />}
            align="end"
            items={[
              { label: "New agent", icon: <Icon name="plus" />, onSelect: onNew },
              { label: "From a template…", icon: <Icon name="sparkle" />, onSelect: () => onSay("Templates are on their way.") },
              "separator",
              { label: "Open workspace…", icon: <Icon name="folder" />, onSelect: () => onSay("Choose a folder from the Environment sheet.") },
              { label: "Manage skills…", icon: <Icon name="star" />, onSelect: () => onSay("Skills are listed below, under Skills.") },
            ]}
          />
        </div>
      </SidebarHeader>

      <ScrollArea bar="var(--agent-nav-bar)" foot="var(--agent-nav-foot)" className="agent-nav">
        <ContextMenu
          aria-label="Thread"
          className="agent-sidebar-context"
          items={[
            { label: "Open", icon: <Icon name="chevron" />, onSelect: () => onSelect(context.id) },
            { label: context.pinned ? "Unpin" : "Pin", icon: <Icon name={context.pinned ? "star-filled" : "star"} />, onSelect: () => onPin(context.id) },
            { label: "Rename…", icon: <Icon name="pencil" />, onSelect: () => onRename(context) },
            { label: "Duplicate", icon: <Icon name="copy" />, onSelect: () => onSay("Duplicated the thread.") },
            "separator",
            { label: "Delete", icon: <Icon name="trash" />, destructive: true, onSelect: () => onDelete(context) },
          ]}
        >
          <SidebarContent>
            {groups.map((group, at) => (
              <SidebarGroup key={group.title} collapsible defaultOpen>
                {at > 0 && <SidebarSeparator />}
                <SidebarGroupLabel>{group.title}</SidebarGroupLabel>
                {group.title === "Today" && (
                  <SidebarGroupAction aria-label="New agent" onClick={onNew}>
                    <Icon name="plus" />
                  </SidebarGroupAction>
                )}
                <SidebarGroupContent>
                  <SidebarMenu>
                    {group.threads.map((thread) => (
                      <SidebarMenuItem key={thread.id}>
                        <SidebarMenuButton
                          value={thread.id}
                          onContextMenu={() => setContextId(thread.id)}
                          title={thread.title}
                        >
                          <span className="agent-thread-status" data-status={thread.status} aria-hidden />
                          <span className="agent-thread-label">{thread.title}</span>
                          {!thread.unread && <span className="agent-thread-time">{thread.updated}</span>}
                        </SidebarMenuButton>
                        {thread.unread ? <SidebarMenuBadge>{thread.unread}</SidebarMenuBadge> : null}
                        <SidebarMenuAction
                          showOnHover
                          aria-label={thread.pinned ? "Unpin thread" : "Pin thread"}
                          onClick={() => onPin(thread.id)}
                        >
                          <Icon name={thread.pinned ? "star-filled" : "star"} />
                        </SidebarMenuAction>
                      </SidebarMenuItem>
                    ))}
                  </SidebarMenu>
                </SidebarGroupContent>
              </SidebarGroup>
            ))}

            <SidebarGroup collapsible defaultOpen>
              <SidebarSeparator />
              <SidebarGroupLabel>Skills</SidebarGroupLabel>
              <SidebarGroupContent>
                <SidebarMenu>
                  {SKILLS.map((skill) => (
                    <SidebarMenuItem key={skill.title} collapsible defaultOpen={false}>
                      <SidebarMenuButton>
                        <Icon name="sparkle" />
                        <span>{skill.title}</span>
                      </SidebarMenuButton>
                      <SidebarMenuSub>
                        {skill.rows.map((row) => (
                          <SidebarMenuSubItem key={row}>
                            <SidebarMenuSubButton onClick={() => onSkill(row)}>{row}</SidebarMenuSubButton>
                          </SidebarMenuSubItem>
                        ))}
                      </SidebarMenuSub>
                    </SidebarMenuItem>
                  ))}
                </SidebarMenu>
              </SidebarGroupContent>
            </SidebarGroup>

            {!groups.length && <p className="agent-empty-nav">No thread by that name.</p>}
          </SidebarContent>
        </ContextMenu>
      </ScrollArea>

      <SidebarFooter>
        <SidebarMenu>
          <SidebarMenuItem>
            <SidebarMenuButton size="lg" className="agent-user">
              <span className="agent-avatar" aria-hidden>
                {initial}
              </span>
              <span className="agent-user-text">
                <strong>{name}</strong>
                <small>Pro · local</small>
              </span>
            </SidebarMenuButton>
            <SidebarMenuAction aria-label="Settings" onClick={onSettings}>
              <Icon name="gear" />
            </SidebarMenuAction>
          </SidebarMenuItem>
        </SidebarMenu>
      </SidebarFooter>
    </Sidebar>
  );
}

const ThreadNav = memo(
  ThreadNavView,
  (a, b) =>
    a.activeId === b.activeId &&
    a.query === b.query &&
    a.name === b.name &&
    sameThreads(a.threads, b.threads) &&
    a.onQuery === b.onQuery &&
    a.onSelect === b.onSelect &&
    a.onNew === b.onNew &&
    a.onPin === b.onPin &&
    a.onRename === b.onRename &&
    a.onDelete === b.onDelete &&
    a.onSkill === b.onSkill &&
    a.onSettings === b.onSettings &&
    a.onSay === b.onSay,
);

function toolIcon(title: string): IconName {
  if (/run/i.test(title)) return "terminal";
  if (/wrote|patched/i.test(title)) return "diff";
  if (/read/i.test(title)) return "file";
  return "code";
}

function DiffView({ diff }: { diff: NonNullable<ToolPart["diff"]> }) {
  return (
    <div className="agent-diff">
      <div className="agent-diff-head">
        <span>
          <Icon name="file" />
          {diff.file}
        </span>
        <span className="agent-diff-count">
          <b>+{diff.added}</b>
          <i>−{diff.removed}</i>
        </span>
      </div>
      <pre className="agent-diff-code">
        {diff.lines.map((line, index) => (
          <span key={index} data-kind={line.type}>
            {line.type === "add" ? "+" : line.type === "del" ? "−" : " "}
            {line.text}
            {"\n"}
          </span>
        ))}
      </pre>
    </div>
  );
}

function ToolCard({ part }: { part: ToolPart }) {
  return (
    <Glass className="agent-tool" data-state={part.state} data-progress={part.progress ? "" : undefined}>
      <div className="agent-tool-head">
        <span className="agent-tool-icon">
          <Icon name={toolIcon(part.title)} />
        </span>
        <span className="agent-tool-title">
          <strong>{part.title}</strong>
          {part.detail && <span>{part.detail}</span>}
        </span>
        {part.state === "running" ? (
          <Spinner size="sm" aria-label="Running" />
        ) : (
          <span className="agent-tool-check" aria-hidden>
            <Icon name="check" />
          </span>
        )}
      </div>
      {part.command && (
        <pre className="agent-command">
          <span aria-hidden>$ </span>
          {part.command}
        </pre>
      )}
      {part.diff ? <DiffView diff={part.diff} /> : part.output ? <pre className="agent-output">{part.output}</pre> : null}
      {part.progress && <Progress aria-label={part.detail ?? "Running"} className="agent-tool-progress" />}
    </Glass>
  );
}

function MessageRowView({ message }: { message: Message }) {
  if (message.role === "user") {
    return (
      <div className="agent-turn" data-role="user">
        <div className="agent-bubble">
          {message.parts.map((part, index) => (part.kind === "text" ? <p key={index}>{part.text}</p> : null))}
        </div>
        <span className="agent-turn-time">{message.at}</span>
      </div>
    );
  }
  return (
    <div className="agent-turn" data-role="assistant">
      <div className="agent-turn-head">
        <AuroraMark size={26} />
        <span className="agent-turn-name">Aurora</span>
        {message.model && <span className="agent-turn-model">{message.model}</span>}
        <span className="agent-turn-time">{message.at}</span>
      </div>
      <div className="agent-turn-body">
        {message.parts.map((part: Part, index) =>
          part.kind === "text" ? (
            part.text ? (
              <RichText key={index} text={part.text} />
            ) : (
              <div key={index} className="agent-thinking">
                <Spinner size="sm" />
                <span>Thinking</span>
              </div>
            )
          ) : (
            <ToolCard key={index} part={part} />
          ),
        )}
        {message.streaming && <span className="agent-caret" aria-hidden />}
      </div>
    </div>
  );
}

const MessageRow = memo(MessageRowView);

function ThreadView({
  thread,
  running,
  progress,
  name,
  areaRef,
  onQuick,
  onRename,
  onDelete,
  onSay,
  children,
}: {
  thread: Thread;
  running: boolean;
  progress: number;
  name: string;
  areaRef: React.RefObject<HTMLTextAreaElement | null>;
  onQuick: (text: string) => void;
  onRename: (thread: Thread) => void;
  onDelete: (thread: Thread) => void;
  onSay: (message: string) => void;
  children: ReactNode;
}) {
  const view = useRef<HTMLDivElement>(null);
  const last = thread.messages.at(-1);
  const tail = last?.parts.at(-1);
  // It follows its tail while it streams, until the reader scrolls away from it.
  const follow = useRef(false);
  const count = useRef(thread.messages.length);
  // Where the scroll it set itself landed: a scroll of its own isn't the
  // reader's. A time window can't tell them apart while words keep arriving,
  // because every chunk would push the window out again.
  const aimed = useRef(-1);
  const toEnd = useCallback((el: HTMLDivElement) => {
    const bottom = el.scrollHeight - el.clientHeight;
    aimed.current = bottom;
    el.scrollTop = bottom;
  }, []);

  useEffect(() => {
    follow.current = false;
    count.current = thread.messages.length;
    if (view.current) view.current.scrollTop = 0;
  }, [thread.id]);

  useEffect(() => {
    const el = view.current;
    if (!el) return;
    // A new turn is one the reader asked for: go to it.
    if (thread.messages.length !== count.current) {
      count.current = thread.messages.length;
      follow.current = true;
    }
    if (follow.current) toEnd(el);
  }, [thread.messages.length, tail?.kind === "text" ? tail.text.length : progress, running, toEnd]);

  return (
    <div className="agent-thread">
      <ContextMenu
        aria-label="Conversation"
        className="agent-thread-context"
        items={[
          { label: "Copy conversation", icon: <Icon name="copy" />, onSelect: () => onSay("Conversation copied.") },
          { label: "Copy as Markdown", icon: <Icon name="code" />, onSelect: () => onSay("Copied as Markdown.") },
          { label: "Share…", icon: <Icon name="share" />, onSelect: () => onSay("Share sheet is not in this demo.") },
          "separator",
          { label: "Rename thread…", icon: <Icon name="pencil" />, onSelect: () => onRename(thread) },
          { label: "Delete thread…", icon: <Icon name="trash" />, destructive: true, onSelect: () => onDelete(thread) },
        ]}
      >
        <ScrollArea
          ref={view}
          className="agent-thread-scroll"
          bar={12}
          onScroll={(event) => {
            const el = event.currentTarget;
            const left = el.scrollHeight - el.scrollTop - el.clientHeight;
            // At the end it follows, whether its own scroll or the reader's
            // put it there.
            if (left < 24) {
              follow.current = true;
              return;
            }
            // Away from the end it's the reader: its own scroll stops where
            // it aimed, so anything else is a hand on the wheel or the bar.
            if (Math.abs(el.scrollTop - aimed.current) > 1) follow.current = false;
          }}
        >
          {thread.messages.length === 0 ? (
            <div className="agent-hero">
              <div className="agent-hero-glow" aria-hidden />
              <AuroraMark size={58} />
              <h1>Good to see you, {name.split(" ")[0]}.</h1>
              <p>What should we build in {thread.repo} today?</p>
              <div className="agent-suggestions">
                {SUGGESTIONS.map((suggestion) => (
                  <Glass
                    key={suggestion.title}
                    interactive
                    className="agent-suggestion"
                    role="button"
                    tabIndex={0}
                    onClick={() => onQuick(suggestion.title)}
                    onKeyDown={(event) => {
                      if (event.key === "Enter" || event.key === " ") {
                        event.preventDefault();
                        onQuick(suggestion.title);
                      }
                    }}
                  >
                    <span className="agent-suggestion-title">{suggestion.title}</span>
                    <span className="agent-suggestion-detail">{suggestion.detail}</span>
                  </Glass>
                ))}
              </div>
            </div>
          ) : (
            <div className="agent-thread-inner">
              <header className="agent-thread-head">
                <div className="agent-repo-line">
                  <Icon name="package" />
                  <span>{thread.repo}</span>
                  <span className="agent-repo-slash">/</span>
                  <span>{thread.branch}</span>
                  <span className="agent-branch-chip">
                    <Icon name="branch" />
                    {thread.branch.split("/")[1] ?? "main"}
                  </span>
                </div>
                <div className="agent-thread-title-row">
                  <h1>{thread.title}</h1>
                  <Menu
                    aria-label="Thread actions"
                    icon={<Icon name="ellipsis" />}
                    items={[
                      { label: "Rename…", icon: <Icon name="pencil" />, onSelect: () => onRename(thread) },
                      { label: "Copy link", icon: <Icon name="share" />, onSelect: () => onSay("Link copied.") },
                      { label: "Export as Markdown", icon: <Icon name="download" />, onSelect: () => onSay("Exported the thread.") },
                      "separator",
                      { label: "Delete…", icon: <Icon name="trash" />, destructive: true, onSelect: () => onDelete(thread) },
                    ]}
                  />
                </div>
                <p className="agent-thread-summary">{thread.summary}</p>
                <div className="agent-facts">
                  <span>
                    <Icon name="clock" />
                    {thread.updated}
                  </span>
                  <span>{thread.messages.length} messages</span>
                  <span>{thread.changes.length} files</span>
                  <span className="agent-status" data-status={thread.status}>
                    <Icon name={STATUS[thread.status].icon} />
                    {STATUS[thread.status].label}
                  </span>
                </div>
              </header>

              <div className="agent-turns">
                {thread.messages.map((message, index) => (
                  <MessageRow key={message.id} message={message} />
                ))}
                {!running && (
                  <div className="agent-quick">
                    {SUGGESTIONS.slice(0, 2).map((suggestion) => (
                      <Button key={suggestion.title} size="sm" icon={<Icon name="sparkle" />} onClick={() => onQuick(suggestion.detail)}>
                        {suggestion.title}
                      </Button>
                    ))}
                  </div>
                )}
              </div>
            </div>
          )}
        </ScrollArea>
      </ContextMenu>
      {children}
    </div>
  );
}

function ComposerView({
  text,
  onText,
  areaRef,
  running,
  progress,
  model,
  onModel,
  mode,
  onMode,
  planFirst,
  onPlanFirst,
  attachments,
  onAttachments,
  onSend,
  onStop,
  onEnvironment,
  onSay,
}: {
  text: string;
  onText: (text: string) => void;
  areaRef: React.RefObject<HTMLTextAreaElement | null>;
  running: boolean;
  progress: number;
  model: string;
  onModel: (model: string) => void;
  mode: string;
  onMode: (mode: string) => void;
  planFirst: boolean;
  onPlanFirst: (plan: boolean) => void;
  attachments: string[];
  onAttachments: (attachments: string[]) => void;
  onSend: () => void;
  onStop: () => void;
  onEnvironment: () => void;
  onSay: (message: string) => void;
}) {
  useLayoutEffect(() => {
    const area = areaRef.current;
    if (!area) return;
    // Empty, it is one line: measuring it then can hold the last wrapped height.
    if (!text.trim()) {
      area.style.height = "40px";
      return;
    }
    area.style.height = "0px";
    area.style.height = `${Math.min(184, Math.max(40, area.scrollHeight))}px`;
  }, [text, areaRef]);

  const add = (file: string) => {
    if (!attachments.includes(file)) onAttachments([...attachments, file]);
    onSay(`${file} attached.`);
  };

  return (
    <div className="agent-composer-wrap">
      <Glass className="agent-composer" variant="regular" data-lg-own-backdrop data-lg-surface data-running={running || undefined}>
        {attachments.length > 0 && (
          <div className="agent-attachments">
            {attachments.map((file) => (
              <span key={file} className="agent-attachment">
                <Icon name={file.endsWith(".webp") || file.endsWith(".png") ? "image" : "file"} />
                {file}
                <button type="button" aria-label={`Remove ${file}`} onClick={() => onAttachments(attachments.filter((each) => each !== file))}>
                  <Icon name="x" />
                </button>
              </span>
            ))}
          </div>
        )}

        {running && (
          <div className="agent-run" aria-live="polite">
            <Spinner size="sm" />
            <span>Aurora is working</span>
            <Progress aria-label="Run progress" value={progress} className="agent-run-progress" />
            <output>{Math.round(progress * 100)}%</output>
          </div>
        )}

        <div className="agent-composer-top">
          <span className="agent-context-chip">
            <Icon name="folder" />
            glisse
            <span>/</span>
            agent
          </span>
          <SegmentedControl
            aria-label="Mode"
            size="sm"
            value={mode}
            onValueChange={onMode}
            items={[
              { value: "chat", label: "Chat" },
              { value: "plan", label: "Plan" },
              { value: "review", label: "Review" },
            ]}
          />
        </div>

        <textarea
          ref={areaRef}
          className="agent-field"
          rows={1}
          value={text}
          placeholder="Ask Aurora to build, debug, or explain…"
          aria-label="Message Aurora"
          onChange={(event) => onText(event.currentTarget.value)}
          onKeyDown={(event: ReactKeyboardEvent<HTMLTextAreaElement>) => {
            if (event.key === "Enter" && !event.shiftKey && !event.nativeEvent.isComposing && !running) {
              event.preventDefault();
              onSend();
            }
          }}
        />

        <div className="agent-composer-bottom">
          <Menu
            aria-label="Add to message"
            icon={<Icon name="plus" />}
            align="start"
            items={[
              { label: "Add file…", icon: <Icon name="paperclip" />, onSelect: () => add("composer.tsx") },
              { label: "Add image…", icon: <Icon name="image" />, onSelect: () => add("wallpaper.webp") },
              { label: "Add environment…", icon: <Icon name="globe" />, onSelect: onEnvironment },
              "separator",
              { label: "Mention a file…", icon: <Icon name="code" />, onSelect: () => onSay("Type @ to mention a file.") },
              { label: "Create a plan", icon: <Icon name="list" />, onSelect: () => onMode("plan") },
            ]}
          />
          <Select
            aria-label="Model"
            size="sm"
            className="agent-model"
            value={model}
            onValueChange={onModel}
            items={MODELS.map((item) => ({ value: item.value, label: item.label }))}
          />
          <label className="agent-plan-switch">
            <span>Plan first</span>
            <Switch aria-label="Plan first" checked={planFirst} onCheckedChange={onPlanFirst} />
          </label>
          <span className="agent-composer-spacer" />
          <span className="agent-tokens" title="Context used">
            <Progress aria-label="Context used" value={0.38} className="agent-context" />
            38%
          </span>
          {running ? (
            <Button
              variant="filled"
              className="agent-send"
              aria-label="Stop"
              icon={<Icon name="stop" />}
              onClick={onStop}
            />
          ) : (
            <Button
              variant="filled"
              className="agent-send"
              aria-label="Send"
              icon={<Icon name="arrow-up" />}
              disabled={!text.trim()}
              onClick={onSend}
            />
          )}
        </div>
      </Glass>
      <p className="agent-disclaimer">Aurora can make mistakes. Review generated code before you ship it.</p>
    </div>
  );
}

const Composer = memo(
  ComposerView,
  (a, b) =>
    a.text === b.text &&
    a.running === b.running &&
    progressStep(a.progress) === progressStep(b.progress) &&
    a.model === b.model &&
    a.mode === b.mode &&
    a.planFirst === b.planFirst &&
    a.attachments === b.attachments &&
    a.areaRef === b.areaRef &&
    a.onText === b.onText &&
    a.onModel === b.onModel &&
    a.onMode === b.onMode &&
    a.onPlanFirst === b.onPlanFirst &&
    a.onAttachments === b.onAttachments &&
    a.onSend === b.onSend &&
    a.onStop === b.onStop &&
    a.onEnvironment === b.onEnvironment &&
    a.onSay === b.onSay,
);

const PLAN_STEPS = [
  { id: "read", label: "Inspect the failing surface" },
  { id: "fold", label: "Apply the smallest fix" },
  { id: "test", label: "Run the agent tests" },
  { id: "visual", label: "Capture the result" },
];

function InspectorView({
  thread,
  running,
  progress,
  settings,
  onChange,
  onStress,
  onEnvironment,
  onSay,
  onClose,
  stress,
  hud,
}: {
  thread: Thread;
  running: boolean;
  progress: number;
  settings: SettingsValues;
  onChange: (patch: Partial<SettingsValues>) => void;
  stress: boolean;
  onStress: (stress: boolean) => void;
  hud: boolean;
  onEnvironment: () => void;
  onSay: (message: string) => void;
  onClose: () => void;
}) {
  const [tab, setTab] = useState("activity");
  const [done, setDone] = useState<Record<string, boolean>>({ read: true, fold: true, test: true, visual: false });
  const [file, setFile] = useState<string | null>(null);
  const [view, setView] = useState("unified");
  const [reviewed, setReviewed] = useState(2);
  const [filter, setFilter] = useState("");
  const [level, setLevel] = useState("all");
  const [follow, setFollow] = useState(true);
  const [command, setCommand] = useState("");
  const live = running || thread.status === "running";
  const runPercent = running ? progress : thread.status === "done" ? 1 : thread.status === "review" ? 0.74 : thread.status === "running" ? 0.42 : 0.08;
  const runCopy = running
    ? "Streaming the answer"
    : thread.status === "running"
      ? "Browser check in progress"
      : thread.status === "review"
        ? "Ready for review"
        : thread.status === "done"
          ? "Finished"
          : "Waiting for you";
  const changes = thread.changes.length ? thread.changes : CHANGES;
  const shown = file ? changes.filter((change) => change.file === file) : changes;
  const filterText = filter.trim().toLowerCase();
  const logs = LOG_LINES.filter((line) => {
    const levelFits = level === "all" || line.level === level;
    return levelFits && line.text.toLowerCase().includes(filterText);
  });

  return (
    <aside className="agent-inspector" aria-label="Inspector">
      <div className="agent-inspector-bar">
        <TabBar
          aria-label="Inspector"
          value={tab}
          onValueChange={setTab}
          items={[
            { value: "activity", label: "Run", icon: <Icon name="gauge" /> },
            { value: "changes", label: "Changes", icon: <Icon name="diff" /> },
            { value: "console", label: "Console", icon: <Icon name="terminal" /> },
          ]}
        />
        <Button className="agent-inspector-close" size="sm" icon={<Icon name="x" />} aria-label="Close inspector" onClick={onClose} />
      </div>

      <ScrollArea className="agent-inspector-scroll" bar={8}>
        {tab === "activity" && (
          <div className="agent-inspector-inner">
            <section className="agent-inspector-heading">
              <h2>This run</h2>
              <span className="agent-inspector-state" data-running={live || undefined}>
                {live ? <Spinner size="sm" /> : <i aria-hidden />}
                {live ? "Live" : "Idle"}
              </span>
            </section>

            <Glass className="agent-run-card" data-running={live || undefined}>
              <div className="agent-run-top">
                <AuroraMark size={30} />
                <span>
                  <strong>{thread.title}</strong>
                  <small>{runCopy}</small>
                </span>
                <output>{Math.round(runPercent * 100)}%</output>
              </div>
              <Progress aria-label="Run" className="agent-run-bar" value={runPercent} />
              <div className="agent-run-meta">
                <span>
                  <Icon name="terminal" />
                  pnpm test
                </span>
                <span>
                  <Icon name="clock" />
                  4m 12s
                </span>
                <span>
                  <Icon name="sparkle" />
                  {settings.maxTurns} turns
                </span>
              </div>
            </Glass>

            <div className="agent-inspector-section">
              <h3>Plan</h3>
              {PLAN_STEPS.map((step) => (
                <label key={step.id} className="agent-check-row" data-done={done[step.id] || undefined}>
                  <Checkbox
                    checked={done[step.id]}
                    onCheckedChange={(checked) => setDone((now) => ({ ...now, [step.id]: checked }))}
                  />
                  <span>{step.label}</span>
                </label>
              ))}
            </div>

            <div className="agent-inspector-section">
              <h3>Performance</h3>
              <label className="agent-control">
                <span>
                  Window blur <output>{settings.glassBlur}px</output>
                </span>
                <Slider aria-label="Window blur" min={0} max={48} step={1} value={settings.glassBlur} onValueChange={(glassBlur) => onChange({ glassBlur })} />
              </label>
              <label className="agent-toggle">
                <span>Move the wallpaper</span>
                <Switch aria-label="Move the wallpaper" checked={settings.motion} onCheckedChange={(motion) => onChange({ motion })} />
              </label>
              <div className="agent-stepper-row">
                <span>Max turns</span>
                <span className="agent-stepper">
                  <Stepper
                    aria-label="Max turns"
                    size="sm"
                    min={1}
                    max={24}
                    value={settings.maxTurns}
                    onValueChange={(maxTurns) => onChange({ maxTurns })}
                  />
                  <output>{settings.maxTurns}</output>
                </span>
              </div>
            </div>

            <div className="agent-inspector-section">
              <h3>Environment</h3>
              <Button className="agent-wide-button" icon={<Icon name="globe" />} onClick={onEnvironment}>
                glisse · Node 24
              </Button>
            </div>
          </div>
        )}

        {tab === "changes" && (
          <div className="agent-inspector-inner">
            <section className="agent-inspector-heading">
              <h2>Changes</h2>
              <span className="agent-inspector-count">{changes.length} files</span>
            </section>
            <div className="agent-change-tools">
              <Combobox
                aria-label="Find a changed file"
                size="sm"
                icon={<Icon name="search" />}
                placeholder="Find a file"
                items={changes.map((change) => ({ value: change.file, label: change.file }))}
                value={file}
                onValueChange={setFile}
              />
              <Select
                aria-label="Diff view"
                size="sm"
                value={view}
                onValueChange={setView}
                items={[
                  { value: "unified", label: "Unified" },
                  { value: "split", label: "Split" },
                ]}
              />
            </div>
            {file && (
              <Button size="sm" className="agent-clear-filter" icon={<Icon name="x" />} onClick={() => setFile(null)}>
                {file}
              </Button>
            )}
            <div className="agent-file-list">
              {shown.map((change) => {
                const total = Math.max(1, change.added + change.removed);
                return (
                  <div key={change.file} className="agent-file">
                    <span className="agent-file-icon" data-state={change.state}>
                      {change.state}
                    </span>
                    <span className="agent-file-name">
                      {change.file.split("/").at(-1)}
                      <small>{change.file.split("/").slice(0, -1).join("/")}</small>
                    </span>
                    <span className="agent-file-count">
                      <b>+{change.added}</b>
                      <i>−{change.removed}</i>
                    </span>
                    <span className="agent-file-bar" aria-hidden>
                      <i style={{ flex: change.added / total }} />
                      <b style={{ flex: change.removed / total }} />
                    </span>
                  </div>
                );
              })}
            </div>
            <div className="agent-review">
              <span>
                <strong>Review</strong>
                <small>
                  {reviewed} of {changes.length} files read
                </small>
              </span>
              <Progress aria-label="Reviewed" value={reviewed / Math.max(1, changes.length)} />
              <div className="agent-review-actions">
                <Button size="sm" onClick={() => setReviewed((now) => Math.min(changes.length, now + 1))}>
                  Mark read
                </Button>
                <Button size="sm" variant="filled" icon={<Icon name="check" />} onClick={() => onSay("Review requested from your team.")}>
                  Request review
                </Button>
              </div>
            </div>
          </div>
        )}

        {tab === "console" && (
          <div className="agent-inspector-inner agent-console">
            <section className="agent-inspector-heading">
              <h2>Console</h2>
              <span className="agent-inspector-count">{logs.length} lines</span>
            </section>
            <div className="agent-console-tools">
              <SearchField aria-label="Filter output" placeholder="Filter" value={filter} onValueChange={setFilter} />
              <Select
                aria-label="Log level"
                size="sm"
                value={level}
                onValueChange={setLevel}
                items={[
                  { value: "all", label: "All" },
                  { value: "info", label: "Info" },
                  { value: "debug", label: "Debug" },
                  { value: "warn", label: "Warnings" },
                ]}
              />
            </div>
            <label className="agent-toggle">
              <span>Follow output</span>
              <Switch aria-label="Follow output" checked={follow} onCheckedChange={setFollow} />
            </label>
            <ScrollArea className="agent-console-scroll">
              <div className="agent-log">
                {logs.map((line, index) => (
                  <div key={index} className="agent-log-line" data-level={line.level}>
                    <time>{line.at}</time>
                    <span>{line.text}</span>
                  </div>
                ))}
                {!logs.length && <p className="agent-log-empty">Nothing at this level.</p>}
              </div>
            </ScrollArea>
            <Input
              aria-label="Run a command"
              size="sm"
              className="agent-command-line"
              placeholder="Run a command…"
              icon={<span className="agent-prompt">›</span>}
              trailing={<kbd>↵</kbd>}
              value={command}
              onValueChange={setCommand}
              onKeyDown={(event) => {
                if (event.key === "Enter" && command.trim()) {
                  onSay(`Ran ${command.trim()}`);
                  setCommand("");
                }
              }}
            />
          </div>
        )}
      </ScrollArea>
      <div className="agent-inspector-hud">
        <PerformanceHUD open={hud} stress={stress} onStressChange={onStress} onClose={() => onChange({ hud: false })} />
      </div>
    </aside>
  );
}

const Inspector = memo(
  InspectorView,
  (a, b) =>
    a.thread.id === b.thread.id &&
    a.thread.title === b.thread.title &&
    a.thread.status === b.thread.status &&
    a.thread.changes === b.thread.changes &&
    a.running === b.running &&
    progressStep(a.progress) === progressStep(b.progress) &&
    a.settings === b.settings &&
    a.stress === b.stress &&
    a.hud === b.hud &&
    a.onChange === b.onChange &&
    a.onStress === b.onStress &&
    a.onEnvironment === b.onEnvironment &&
    a.onSay === b.onSay &&
    a.onClose === b.onClose,
);

const THEME_ORDER: ThemeChoice[] = ["system", "light", "dark"];

export function AgentApp() {
  const [settings, setSettings] = useState<SettingsValues>(loadSettings);
  const [threads, setThreads] = useState<Thread[]>(INITIAL_THREADS);
  const [activeId, setActiveId] = useState(INITIAL_THREADS[0]!.id);
  const [query, setQuery] = useState("");
  const [text, setText] = useState("");
  const [model, setModel] = useState("aurora-pro");
  const [mode, setMode] = useState(settings.mode);
  const [planFirst, setPlanFirst] = useState(false);
  const [attachments, setAttachments] = useState<string[]>([]);
  // Where there's room for it beside the thread, it opens with the app.
  const [inspector, setInspector] = useState(() => typeof innerWidth !== "number" || innerWidth > 1100);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [environment, setEnvironment] = useState(false);
  const [renameTarget, setRenameTarget] = useState<Thread | null>(null);
  const [deleteTarget, setDeleteTarget] = useState<Thread | null>(null);
  const [stress, setStress] = useState(false);
  const [toast, setToast] = useState<string | null>(null);
  const areaRef = useRef<HTMLTextAreaElement>(null);
  const systemTheme = useSystemTheme();
  const chosenTheme = settings.theme === "system" ? systemTheme : settings.theme;
  const active = threads.find((thread) => thread.id === activeId) ?? threads[0]!;
  const say = useCallback((message: string) => setToast(message), []);
  const { running, progress, send, stop } = useRun(activeId, setThreads);
  const accent = ACCENTS.find((each) => each.value === settings.accent)?.color ?? "#0a84ff";

  // The library and the app share one appearance, written where both read it.
  useEffect(() => {
    document.documentElement.dataset.theme = chosenTheme;
    document.documentElement.style.setProperty("--ag-accent", accent);
    document.documentElement.style.setProperty("--lg-fill", accent);
  }, [chosenTheme, accent]);

  useEffect(() => {
    document.documentElement.style.setProperty("--ag-window-blur", `${settings.glassBlur}px`);
  }, [settings.glassBlur]);

  useEffect(() => {
    try {
      localStorage.setItem(STORE, JSON.stringify(settings));
    } catch {
      // Private browsing: this visit keeps its settings and no more.
    }
  }, [settings]);

  useEffect(() => {
    document.title = `${active.title} — Aurora`;
  }, [active.title]);

  useEffect(() => {
    if (!toast) return;
    const timer = setTimeout(() => setToast(null), 2600);
    return () => clearTimeout(timer);
  }, [toast]);

  useEffect(() => {
    const pressed = (event: KeyboardEvent) => {
      if ((event.metaKey || event.ctrlKey) && event.key === ",") {
        event.preventDefault();
        setSettingsOpen(true);
      }
      if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "k") {
        event.preventDefault();
        areaRef.current?.focus();
      }
      if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "i") {
        event.preventDefault();
        setInspector((now) => !now);
      }
    };
    document.addEventListener("keydown", pressed);
    return () => document.removeEventListener("keydown", pressed);
  }, []);

  const change = useCallback((patch: Partial<SettingsValues>) => {
    setSettings((now) => ({ ...now, ...patch }));
    if (patch.mode) setMode(patch.mode);
  }, []);

  const selectThread = useCallback((id: string) => {
    setActiveId(id);
    setThreads((now) => now.map((thread) => (thread.id === id ? { ...thread, unread: 0 } : thread)));
  }, []);

  const newThread = useCallback(() => {
    const thread: Thread = {
      id: uid("thread"),
      title: "New agent",
      repo: "glisse",
      branch: "main",
      group: "Today",
      updated: "now",
      status: "waiting",
      summary: "A fresh thread in the glisse workspace.",
      changes: [],
      messages: [],
    };
    setThreads((now) => [thread, ...now]);
    setActiveId(thread.id);
    requestAnimationFrame(() => areaRef.current?.focus());
    say("Started a new agent.");
  }, [say]);

  const pin = useCallback((id: string) => {
    setThreads((now) => now.map((thread) => (thread.id === id ? { ...thread, pinned: !thread.pinned } : thread)));
  }, []);

  const rename = useCallback(
    (title: string) => {
      if (!renameTarget) return;
      setThreads((now) => now.map((thread) => (thread.id === renameTarget.id ? { ...thread, title } : thread)));
      say("Thread renamed.");
    },
    [renameTarget, say],
  );

  const remove = useCallback(() => {
    if (!deleteTarget) return;
    const left = threads.filter((thread) => thread.id !== deleteTarget.id);
    if (!left.length) return;
    setThreads(left);
    if (deleteTarget.id === activeId) setActiveId(left[0]!.id);
    setDeleteTarget(null);
    say("Thread deleted.");
  }, [activeId, deleteTarget, say, threads]);

  const quick = useCallback((prompt: string) => {
    setText(prompt);
    requestAnimationFrame(() => {
      areaRef.current?.focus();
      const length = areaRef.current?.value.length ?? 0;
      areaRef.current?.setSelectionRange(length, length);
    });
  }, []);

  const switchTheme = useCallback(() => {
    const next = THEME_ORDER[(THEME_ORDER.indexOf(settings.theme === "system" ? "system" : settings.theme) + 1) % THEME_ORDER.length]!;
    change({ theme: next });
  }, [change, settings.theme]);

  const reset = useCallback(() => {
    setSettings(DEFAULTS);
    setModel("aurora-pro");
    setMode(DEFAULTS.mode);
    say("Settings reset.");
  }, [say]);

  const openSettings = useCallback(() => setSettingsOpen(true), []);
  const openEnvironment = useCallback(() => setEnvironment(true), []);
  const toggleInspector = useCallback(() => setInspector((now) => !now), []);
  const closeInspector = useCallback(() => setInspector(false), []);
  const openHud = useCallback(() => {
    setInspector(true);
    if (!settings.hud) change({ hud: true });
  }, [change, settings.hud]);
  const openSkill = useCallback(
    (skill: string) => {
      setInspector(true);
      say(`${skill} added to the next run.`);
    },
    [say],
  );
  const closeRename = useCallback((open: boolean) => {
    if (!open) setRenameTarget(null);
  }, []);
  const closeDelete = useCallback((open: boolean) => {
    if (!open) setDeleteTarget(null);
  }, []);
  const sendText = useCallback(() => {
    if (!text.trim()) return;
    send(text, model);
    setText("");
    setAttachments([]);
  }, [model, send, text]);

  return (
    <div
      className="agent-desk"
      data-motion={settings.motion ? undefined : "off"}
      data-stress={stress || undefined}
      data-contrast={settings.contrast ? "more" : undefined}
    >
      <Wallpaper name={settings.wallpaper} className="agent-wallpaper" />
      <div className="agent-aurora" aria-hidden>
        <i />
        <i />
        <i />
      </div>

      <div
        className="agent-window"
        data-lg-surface
        data-inspector={inspector ? "open" : "closed"}
        data-running={running || undefined}
        style={{ "--ag-window-blur": `${settings.glassBlur}px` } as CSSProperties}
      >
        <SidebarProvider className="agent-shell" breakpoint={900} shortcut="/">
          <ThreadNav
            threads={threads}
            activeId={active.id}
            query={query}
            name={settings.name}
            onQuery={setQuery}
            onSelect={selectThread}
            onNew={newThread}
            onPin={pin}
            onRename={setRenameTarget}
            onDelete={setDeleteTarget}
            onSkill={openSkill}
            onSettings={openSettings}
            onSay={say}
          />
          <SidebarInset className="agent-inset">
            <AppBar
              thread={active}
              running={running}
              inspector={inspector}
              hud={settings.hud}
              onInspector={toggleInspector}
              onHud={openHud}
              onEnvironment={openEnvironment}
              onSettings={openSettings}
              onTheme={switchTheme}
              theme={chosenTheme}
            />
            <div className="agent-content" data-inspector={inspector ? "open" : "closed"}>
              <ThreadView
                thread={active}
                running={running}
                progress={progress}
                name={settings.name}
                areaRef={areaRef}
                onQuick={quick}
                onRename={setRenameTarget}
                onDelete={setDeleteTarget}
                onSay={say}
              >
                <Composer
                  text={text}
                  onText={setText}
                  areaRef={areaRef}
                  running={running}
                  progress={progress}
                  model={model}
                  onModel={setModel}
                  mode={mode}
                  onMode={setMode}
                  planFirst={planFirst}
                  onPlanFirst={setPlanFirst}
                  attachments={attachments}
                  onAttachments={setAttachments}
                  onSend={sendText}
                  onStop={stop}
                  onEnvironment={openEnvironment}
                  onSay={say}
                />
              </ThreadView>
              {inspector && (
                <Inspector
                  thread={active}
                  running={running}
                  progress={progress}
                  settings={settings}
                  onChange={change}
                  stress={stress}
                  onStress={setStress}
                  hud={settings.hud}
                  onEnvironment={openEnvironment}
                  onSay={say}
                  onClose={closeInspector}
                />
              )}
            </div>
          </SidebarInset>
        </SidebarProvider>

        {toast && (
          <Glass className="agent-toast" role="status">
            <span className="agent-toast-check">
              <Icon name="check" />
            </span>
            {toast}
          </Glass>
        )}
      </div>

      <SettingsModal open={settingsOpen} onOpenChange={setSettingsOpen} values={settings} onChange={change} onReset={reset} />
      <EnvironmentSheet open={environment} onOpenChange={setEnvironment} />
      <RenameDialog thread={renameTarget} onOpenChange={closeRename} onRename={rename} />
      <DeleteDialog thread={deleteTarget} onOpenChange={closeDelete} onDelete={remove} />
    </div>
  );
}

export default AgentApp;
