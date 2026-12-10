export type ToolState = "running" | "done" | "failed";

export interface DiffLine {
  type: "add" | "del" | "ctx";
  text: string;
}

export interface Diff {
  file: string;
  added: number;
  removed: number;
  lines: DiffLine[];
}

export interface ToolPart {
  kind: "tool";
  title: string;
  detail?: string;
  state: ToolState;
  command?: string;
  output?: string;
  progress?: boolean;
  diff?: Diff;
}

export type Part = { kind: "text"; text: string } | ToolPart;

export interface Message {
  id: string;
  role: "user" | "assistant";
  at: string;
  model?: string;
  parts: Part[];
  streaming?: boolean;
}

export interface Change {
  file: string;
  added: number;
  removed: number;
  state: "M" | "A" | "D";
}

export interface Thread {
  id: string;
  title: string;
  repo: string;
  branch: string;
  group: string;
  updated: string;
  pinned?: boolean;
  unread?: number;
  status: "running" | "review" | "done" | "waiting";
  summary: string;
  changes: Change[];
  messages: Message[];
}

export const MODELS = [
  { value: "aurora-pro", label: "Aurora Pro" },
  { value: "aurora-fast", label: "Aurora Fast" },
  { value: "aurora-mini", label: "Aurora Mini" },
  { value: "aurora-local", label: "Aurora Local" },
] as const;

export const MODEL_LABEL: Record<string, string> = {
  "aurora-pro": "Aurora Pro",
  "aurora-fast": "Aurora Fast",
  "aurora-mini": "Aurora Mini",
  "aurora-local": "Aurora Local",
};

export const EFFORTS = ["Low", "Medium", "High"];

export const SKILLS = [
  {
    id: "liquid-glass",
    title: "Liquid Glass",
    rows: ["Refraction solver", "Corner shapes", "Backdrop sampling"],
  },
  {
    id: "swiftui",
    title: "SwiftUI for web",
    rows: ["Springs", "Materials", "Motion"],
  },
];

export const CHANGES: Change[] = [
  { file: "src/agent/composer.tsx", added: 38, removed: 12, state: "M" },
  { file: "src/agent/message-row.tsx", added: 22, removed: 6, state: "M" },
  { file: "src/agent/inspector.tsx", added: 64, removed: 18, state: "M" },
  { file: "src/agent/performance.tsx", added: 96, removed: 0, state: "A" },
  { file: "src/agent/agent.css", added: 41, removed: 9, state: "M" },
  { file: "src/agent/legacy-composer.tsx", added: 0, removed: 188, state: "D" },
];

export const LOG_LINES = [
  { at: "10:42:01", level: "info", text: "agent ready · 4 tools · aurora-pro" },
  { at: "10:42:02", level: "info", text: "workspace mounted at /Users/k/glisse" },
  { at: "10:42:03", level: "debug", text: "read src/agent/composer.tsx (412 lines)" },
  { at: "10:42:05", level: "warn", text: "backdrop-filter: 2 layers on .composer — folded into one" },
  { at: "10:42:06", level: "info", text: "pnpm test --filter agent" },
  { at: "10:42:08", level: "pass", text: "24 tests passed in 1.84s" },
  { at: "10:42:09", level: "debug", text: "write src/agent/composer.tsx (+38 −12)" },
  { at: "10:42:11", level: "info", text: "browser-check http://localhost:5199" },
  { at: "10:42:13", level: "warn", text: "frame budget 16.7ms — longest 24.1ms at mount" },
  { at: "10:42:14", level: "pass", text: "no long tasks after idle" },
  { at: "10:42:15", level: "info", text: "waiting for approval: run visual regression" },
];

const diff: Diff = {
  file: "src/agent/composer.tsx",
  added: 38,
  removed: 12,
  lines: [
    { type: "ctx", text: "export function Composer({ thread, onSend }: Props) {" },
    { type: "del", text: "  const sheet = useMemo(() => renderSheet(thread), [text]);" },
    { type: "del", text: "  const height = ref.current?.offsetHeight ?? 0;" },
    { type: "add", text: "  // The sheet is the thread's, not the keystroke's: typing only paints the field." },
    { type: "add", text: "  const sheet = useMemo(() => renderSheet(thread), [thread.parts]);" },
    { type: "add", text: "  // One surface, read once: the spring measures from what it last held." },
    { type: "add", text: "  const width = useRef<number | null>(null);" },
    { type: "ctx", text: "  return (" },
    { type: "add", text: "    <Glass variant=\"regular\" className=\"composer\" data-surface=\"single\">" },
    { type: "ctx", text: "      <ComposerField value={text} onChange={setText} />" },
    { type: "del", text: "      <div className=\"composer-scrim\" />" },
    { type: "ctx", text: "      <SendButton busy={busy} />" },
    { type: "ctx", text: "    </Glass>" },
  ],
};

const THREADS: Thread[] = [
  {
    id: "composer",
    title: "Polish the glass composer",
    repo: "glisse",
    branch: "agent/composer",
    group: "Today",
    updated: "2m",
    pinned: true,
    status: "running",
    summary: "Fold the composer to one glass surface and keep 60fps while the wallpaper drifts.",
    changes: CHANGES.slice(0, 3),
    messages: [
      {
        id: "c1",
        role: "user",
        at: "10:38",
        parts: [
          {
            kind: "text",
            text: "The composer feels heavy while the wallpaper drifts. Make it sit on glass without dropping frames, and polish the send → stop morph. Keep the inspector cheaper too.",
          },
        ],
      },
      {
        id: "c2",
        role: "assistant",
        at: "10:39",
        model: "Aurora Pro",
        parts: [
          {
            kind: "text",
            text: "The glass isn't the cost. The composer is recollected on every keystroke, and its backdrop is sampled twice — once by the shell and once by the sheet. I moved it to a single surface, memoized the sheet, and stopped reading `offsetHeight` inside the spring.\n\n- One `backdrop-filter` for the composer, not two\n- The send/stop morph measures from what it last held, with no forced reflow\n- The inspector repaints its own column only\n\n`pnpm test --filter agent` passes 24 of 24. The wallpaper still drifts behind it; the glass no longer re-lays out the thread.",
          },
          {
            kind: "tool",
            title: "Read",
            detail: "src/agent/composer.tsx",
            state: "done",
            output: "412 lines · 3 components · 8ms",
          },
          {
            kind: "tool",
            title: "Ran",
            detail: "pnpm test --filter agent",
            state: "done",
            command: "pnpm test --filter agent",
            output: "✓ 24 passed (1.84s)\n  composer.test.tsx  12\n  inspector.test.tsx  8\n  morph.test.tsx  4",
          },
          {
            kind: "tool",
            title: "Wrote",
            detail: "src/agent/composer.tsx",
            state: "done",
            diff,
          },
          {
            kind: "text",
            text: "The remaining cost is the wallpaper's drift under the window's **50px** backdrop. That's intentional, and it stays on the compositor. If you want the absolute floor, turn on *Reduce transparency* in Settings — the window goes opaque and the glass stops sampling.",
          },
        ],
      },
      {
        id: "c3",
        role: "user",
        at: "10:41",
        parts: [
          {
            kind: "text",
            text: "Good. Do the same for the inspector, and keep the tab bar's lens. Then run the visual check.",
          },
        ],
      },
      {
        id: "c4",
        role: "assistant",
        at: "10:41",
        model: "Aurora Pro",
        streaming: false,
        parts: [
          {
            kind: "text",
            text: "Inspector is now its own paint root: the tab bar keeps its lifted lens, the activity list scrolls under a single edge, and none of it touches the thread. The visual check is queued behind your approval — say **run it** and I'll take the screenshots.",
          },
          {
            kind: "tool",
            title: "Running",
            detail: "browser-check · visual regression",
            state: "running",
            progress: true,
            output: "3 of 5 scenes · 42%",
          },
        ],
      },
    ],
  },
  {
    id: "safari-seam",
    title: "Safari 27: seam on the segmented lens",
    repo: "glisse",
    branch: "fix/lens-seam",
    group: "Today",
    updated: "18m",
    unread: 2,
    status: "review",
    summary: "A bright seam appears along the lens on Safari only, over Ventura.",
    changes: CHANGES.slice(1, 3),
    messages: [
      {
        id: "s1",
        role: "user",
        at: "10:12",
        parts: [
          {
            kind: "text",
            text: "Safari 27 shows a bright seam on the segmented control when the window is over the Ventura wallpaper. Chrome is fine. It only appears while the thumb is lifted.",
          },
        ],
      },
      {
        id: "s2",
        role: "assistant",
        at: "10:15",
        model: "Aurora Pro",
        parts: [
          {
            kind: "text",
            text: "That's the lens sampling outside the card's rounded corner. Safari clamps the sample rect to the thumb's box but not to its radius, so the bright wallpaper leaks through the last two pixels.\n\nI clamp the sample to the rounded box and nudge the dispersion pass half a pixel inward. The edge stays lit, but no longer picks up the wallpaper.",
          },
          {
            kind: "tool",
            title: "Patched",
            detail: "src/internal/segments.tsx",
            state: "done",
            diff: {
              file: "src/internal/segments.tsx",
              added: 9,
              removed: 4,
              lines: [
                { type: "ctx", text: "function sampleBox(thumb: HTMLElement) {" },
                { type: "del", text: "  return thumb.getBoundingClientRect();" },
                { type: "add", text: "  const box = thumb.getBoundingClientRect();" },
                { type: "add", text: "  const radius = parseFloat(getComputedStyle(thumb).borderTopLeftRadius) || 0;" },
                { type: "add", text: "  return insetRounded(box, radius, 0.5);" },
                { type: "ctx", text: "}" },
              ],
            },
          },
          {
            kind: "text",
            text: "Want me to attach the before/after swatches to the review?",
          },
        ],
      },
    ],
  },
  {
    id: "tab-snap",
    title: "Tab bar snap points while dragging",
    repo: "glisse",
    branch: "feat/tab-snap",
    group: "Today",
    updated: "46m",
    status: "waiting",
    summary: "The tab bar's lens should rest on a half-step while dragged slowly.",
    changes: CHANGES.slice(2, 5),
    messages: [
      {
        id: "t1",
        role: "user",
        at: "09:54",
        parts: [
          {
            kind: "text",
            text: "The tab bar's lens follows a drag nicely, but it snaps back to the nearest tab the moment I slow down. Can it rest on a half-step while I hold it, then settle on release?",
          },
        ],
      },
      {
        id: "t2",
        role: "assistant",
        at: "09:57",
        model: "Aurora Fast",
        parts: [
          {
            kind: "text",
            text: "The spring is being re-targeted on every pointermove; below a threshold speed it reads each move as a new rest. I'll hold the lens at the drag's own position and only spring when the finger lifts, with a half-step of hysteresis.\n\nThat keeps the iOS feel without the fighting. I've left the change uncommitted for you to try.",
          },
        ],
      },
    ],
  },
  {
    id: "link-check",
    title: "Docs: cross-page link check",
    repo: "glisse",
    branch: "docs/links",
    group: "Today",
    updated: "1h",
    pinned: true,
    status: "done",
    summary: "Every docs link resolves, including the moved backdrop page.",
    changes: [{ file: "site/src/pages/pages.tsx", added: 4, removed: 4, state: "M" }],
    messages: [
      {
        id: "l1",
        role: "user",
        at: "09:32",
        parts: [{ kind: "text", text: "Check the docs for broken links after the backdrop page moved. Leave the redirect in place." }],
      },
      {
        id: "l2",
        role: "assistant",
        at: "09:36",
        model: "Aurora Mini",
        parts: [
          {
            kind: "text",
            text: "All 41 internal links resolve. Four pointed at `/docs/backdrops`; I updated them to the new anchor and kept the redirect so old links still land. No broken external links either.",
          },
          { kind: "tool", title: "Checked", detail: "41 links · 0 broken", state: "done", output: "4 redirects followed · 0 timeouts" },
        ],
      },
    ],
  },
  {
    id: "sidebar-repaint",
    title: "Sidebar repaints during the slide",
    repo: "glisse",
    branch: "perf/sidebar",
    group: "Yesterday",
    updated: "Yesterday",
    status: "review",
    summary: "The sidebar's glass is re-rasterized each frame while it opens.",
    changes: [
      { file: "src/sidebar.tsx", added: 18, removed: 7, state: "M" },
      { file: "src/styles.css", added: 12, removed: 2, state: "M" },
    ],
    messages: [
      {
        id: "r1",
        role: "user",
        at: "Yesterday",
        parts: [{ kind: "text", text: "The sidebar glass looks like it's re-rasterizing on every frame of the slide. Can we keep the blur layer still and move the panel?" }],
      },
      {
        id: "r2",
        role: "assistant",
        at: "Yesterday",
        model: "Aurora Pro",
        parts: [
          {
            kind: "text",
            text: "Yes — the blur was on the element that animates its width. I moved it to a fixed layer behind the panel, so the spring only translates the content. The measured cost went from 6.4ms to 1.1ms per frame on the M1 Air.",
          },
          { kind: "tool", title: "Profiled", detail: "sidebar open · 60 samples", state: "done", output: "before 6.4ms/frame · after 1.1ms/frame" },
        ],
      },
    ],
  },
  {
    id: "sheet-keyboard",
    title: "Sheet keyboard inset on iPad",
    repo: "glisse",
    branch: "fix/sheet-keyboard",
    group: "Yesterday",
    updated: "Yesterday",
    status: "done",
    summary: "The sheet sits under the keyboard after a snap-point change.",
    changes: [{ file: "src/sheet.tsx", added: 7, removed: 3, state: "M" }],
    messages: [
      {
        id: "k1",
        role: "user",
        at: "Yesterday",
        parts: [{ kind: "text", text: "On iPad the sheet hides its field behind the keyboard if you drag it to the tall snap point first." }],
      },
      {
        id: "k2",
        role: "assistant",
        at: "Yesterday",
        model: "Aurora Fast",
        parts: [{ kind: "text", text: "Fixed: the panel is measured after the snap settles, not before, so the visual viewport's inset is in the height. The keyboard no longer overlaps the field." }],
      },
    ],
  },
  {
    id: "combobox-scroll",
    title: "Combobox list inside a modal",
    repo: "glisse",
    branch: "fix/combobox-modal",
    group: "Yesterday",
    updated: "Yesterday",
    status: "done",
    summary: "The list is clipped by the modal's scroll container.",
    changes: [{ file: "src/combobox.tsx", added: 11, removed: 2, state: "M" }],
    messages: [
      {
        id: "b1",
        role: "user",
        at: "Yesterday",
        parts: [{ kind: "text", text: "The combobox list is clipped inside a modal when the list is taller than the body." }],
      },
      {
        id: "b2",
        role: "assistant",
        at: "Yesterday",
        model: "Aurora Pro",
        parts: [{ kind: "text", text: "The list is portaled to the dialog now, with its own popover, so it can leave the scrolling body without leaving the modal's focus trap." }],
      },
    ],
  },
  {
    id: "spring-tuning",
    title: "Tune the press spring",
    repo: "glisse",
    branch: "feat/press",
    group: "Previous 7 Days",
    updated: "Mon",
    status: "done",
    summary: "A softer press on the glass buttons, with a hint of overshoot.",
    changes: [
      { file: "src/internal/press.ts", added: 6, removed: 6, state: "M" },
      { file: "src/internal/spring.ts", added: 3, removed: 1, state: "M" },
    ],
    messages: [
      {
        id: "p1",
        role: "user",
        at: "Mon",
        parts: [{ kind: "text", text: "The press on glass buttons feels a little stiff next to the menu's drop. Can it give a touch more?" }],
      },
      {
        id: "p2",
        role: "assistant",
        at: "Mon",
        model: "Aurora Fast",
        parts: [{ kind: "text", text: "Softened the press by 6% and let it overshoot 2% on release. It now shares the menu's timing curve, so everything on glass breathes together." }],
      },
    ],
  },
  {
    id: "squircle",
    title: "Corner-shape follow-ups",
    repo: "glisse",
    branch: "feat/squircle",
    group: "Previous 7 Days",
    updated: "Sun",
    status: "done",
    summary: "The rim, light and bend follow a squircle corner.",
    changes: [{ file: "src/internal/lens.ts", added: 34, removed: 19, state: "M" }],
    messages: [
      {
        id: "q1",
        role: "user",
        at: "Sun",
        parts: [{ kind: "text", text: "The rim follows the squircle now, but the light and the bend still assume a round corner." }],
      },
      {
        id: "q2",
        role: "assistant",
        at: "Sun",
        model: "Aurora Pro",
        parts: [{ kind: "text", text: "Both follow `corner-shape` now. The gradient's angle is sampled along the superellipse, and the bend's normals are taken from its own derivative, so a squircle is lit and bent along its edge." }],
      },
    ],
  },
  {
    id: "release-notes",
    title: "Write the 1.0.2 notes",
    repo: "glisse",
    branch: "docs/notes",
    group: "Previous 7 Days",
    updated: "Fri",
    status: "done",
    summary: "The release notes for the corner-shape and switch-tint change.",
    changes: [{ file: "CHANGELOG.md", added: 21, removed: 0, state: "M" }],
    messages: [
      {
        id: "n1",
        role: "user",
        at: "Fri",
        parts: [{ kind: "text", text: "Write the notes for 1.0.2. Keep them short; lead with corner-shape following and the switch tint." }],
      },
      {
        id: "n2",
        role: "assistant",
        at: "Fri",
        model: "Aurora Mini",
        parts: [{ kind: "text", text: "Drafted. Corner-shape following is the lede, the switch's off tint and the combobox scrollbar are under fixes, and the skill's install line is updated." }],
      },
    ],
  },
];

export const INITIAL_THREADS = THREADS;

export const SUGGESTIONS = [
  { title: "Profile the inspector", detail: "Find long frames while it is open" },
  { title: "Review the lens diff", detail: "11 files · 248 lines" },
  { title: "Tune the glass", detail: "Blur, bend and dispersion" },
];
