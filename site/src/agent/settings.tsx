import {
  Button,
  Checkbox,
  Combobox,
  Dialog,
  Input,
  Modal,
  ModalAction,
  ModalBody,
  ModalClose,
  ModalFooter,
  ModalHeader,
  ModalTitle,
  Progress,
  RadioGroup,
  SegmentedControl,
  Select,
  Sheet,
  Slider,
  Stepper,
  Switch,
} from "glisse";
import { memo, useEffect, useState } from "react";

import { WALLPAPERS, type WallpaperName } from "../backdrops/wallpaper";
import type { Thread } from "./data";
import { Icon } from "./icons";

export type ThemeChoice = "system" | "light" | "dark";

export interface SettingsValues {
  theme: ThemeChoice;
  accent: string;
  wallpaper: WallpaperName;
  motion: boolean;
  glassBlur: number;
  hud: boolean;
  contrast: boolean;
  name: string;
  maxTurns: number;
  mode: string;
}

export const ACCENTS = [
  { value: "blue", label: "Blue", color: "#0a84ff" },
  { value: "purple", label: "Purple", color: "#bf5af2" },
  { value: "pink", label: "Pink", color: "#ff375f" },
  { value: "graphite", label: "Graphite", color: "#8e8e93" },
];

function SettingsModalView({
  open,
  onOpenChange,
  values,
  onChange,
  onReset,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  values: SettingsValues;
  onChange: (patch: Partial<SettingsValues>) => void;
  onReset: () => void;
}) {
  return (
    <Modal open={open} onOpenChange={onOpenChange} aria-label="Settings" size="sm">
      <ModalHeader>
        <ModalTitle>Settings</ModalTitle>
        <ModalClose />
        <ModalAction>
          <Button size="sm" onClick={onReset}>
            Reset
          </Button>
        </ModalAction>
      </ModalHeader>
      <ModalBody>
        <section className="agent-settings-section">
          <h3>Appearance</h3>
          <RadioGroup
            aria-label="Appearance"
            orientation="horizontal"
            value={values.theme}
            onValueChange={(value) => onChange({ theme: value as ThemeChoice })}
            items={[
              { value: "system", label: "System" },
              { value: "light", label: "Light" },
              { value: "dark", label: "Dark" },
            ]}
          />
          <label className="agent-setting">
            <span>Accent</span>
            <Select
              aria-label="Accent"
              size="sm"
              value={values.accent}
              onValueChange={(accent) => onChange({ accent })}
              items={ACCENTS.map((accent) => ({ value: accent.value, label: accent.label }))}
            />
          </label>
          <label className="agent-setting">
            <span>Wallpaper</span>
            <Select
              aria-label="Wallpaper"
              size="sm"
              value={values.wallpaper}
              onValueChange={(wallpaper) => onChange({ wallpaper: wallpaper as WallpaperName })}
              items={(Object.keys(WALLPAPERS) as WallpaperName[]).map((name) => ({ value: name, label: WALLPAPERS[name].title }))}
            />
          </label>
        </section>

        <section className="agent-settings-section">
          <h3>Glass &amp; motion</h3>
          <label className="agent-setting agent-setting-wide">
            <span>
              Window blur <output>{values.glassBlur}px</output>
            </span>
            <Slider aria-label="Window blur" min={0} max={48} step={1} value={values.glassBlur} onValueChange={(glassBlur) => onChange({ glassBlur })} />
          </label>
          <label className="agent-setting">
            <span>Animate the wallpaper</span>
            <Switch aria-label="Animate the wallpaper" checked={values.motion} onCheckedChange={(motion) => onChange({ motion })} />
          </label>
          <label className="agent-setting">
            <span>Performance overlay</span>
            <Switch aria-label="Performance overlay" checked={values.hud} onCheckedChange={(hud) => onChange({ hud })} />
          </label>
          <label className="agent-setting">
            <span>
              Reduce transparency
              <small>Makes the window opaque</small>
            </span>
            <Switch aria-label="Reduce transparency" checked={values.contrast} onCheckedChange={(contrast) => onChange({ contrast })} />
          </label>
        </section>

        <section className="agent-settings-section">
          <h3>Agent</h3>
          <label className="agent-setting">
            <span>Your name</span>
            <Input aria-label="Your name" size="sm" value={values.name} onValueChange={(name) => onChange({ name })} />
          </label>
          <label className="agent-setting">
            <span>Max turns per run</span>
            <span className="agent-stepper">
              <Stepper aria-label="Max turns" size="sm" min={1} max={24} value={values.maxTurns} onValueChange={(maxTurns) => onChange({ maxTurns })} />
              <output>{values.maxTurns}</output>
            </span>
          </label>
          <div className="agent-setting agent-setting-wide">
            <span>Default mode</span>
            <SegmentedControl
              aria-label="Default mode"
              size="sm"
              value={values.mode}
              onValueChange={(mode) => onChange({ mode })}
              items={[
                { value: "chat", label: "Chat" },
                { value: "plan", label: "Plan" },
                { value: "review", label: "Review" },
              ]}
            />
          </div>
          <label className="agent-setting">
            <span>
              Show token counts
              <small>Under the composer, as you type</small>
            </span>
            <Checkbox aria-label="Show token counts" defaultChecked />
          </label>
        </section>
      </ModalBody>
      <ModalFooter>
        <Button onClick={() => onOpenChange(false)}>Cancel</Button>
        <Button variant="filled" onClick={() => onOpenChange(false)}>
          Done
        </Button>
      </ModalFooter>
    </Modal>
  );
}

export const SettingsModal = memo(SettingsModalView);

/** What the agent runs in: a sheet of glass over the window, as on iPadOS. */
function EnvironmentSheetView({ open, onOpenChange }: { open: boolean; onOpenChange: (open: boolean) => void }) {
  const [runtime, setRuntime] = useState("node");
  const [branch, setBranch] = useState("agent/composer");
  const [network, setNetwork] = useState(true);
  const [install, setInstall] = useState(true);
  const [image, setImage] = useState("macos-26");
  const [path, setPath] = useState("~/projects/glisse");
  return (
    <Sheet
      open={open}
      onOpenChange={onOpenChange}
      title="Environment"
      action={
        <Button size="sm" variant="filled" onClick={() => onOpenChange(false)}>
          Done
        </Button>
      }
      snapPoints={[0.56, 0.9]}
      fadeFromIndex={1}
      handle
    >
      <div className="agent-sheet-body">
        <div className="agent-sheet-intro">
          <span className="agent-sheet-icon">
            <Icon name="terminal" />
          </span>
          <div>
            <strong>glisse</strong>
            <p>A disposable sandbox on this Mac. Changes are mirrored to your branch.</p>
          </div>
        </div>
        <label className="agent-setting">
          <span>Working directory</span>
          <Input aria-label="Working directory" size="sm" value={path} onValueChange={setPath} icon={<Icon name="folder" />} />
        </label>
        <label className="agent-setting">
          <span>Branch</span>
          <Combobox
            aria-label="Branch"
            size="sm"
            icon={<Icon name="branch" />}
            items={[
              { value: "agent/composer", label: "agent/composer" },
              { value: "main", label: "main" },
              { value: "fix/lens-seam", label: "fix/lens-seam" },
              { value: "perf/sidebar", label: "perf/sidebar" },
            ]}
            value={branch}
            onValueChange={(value) => setBranch(value ?? branch)}
          />
        </label>
        <div className="agent-sheet-grid">
          <label className="agent-setting">
            <span>Runtime</span>
            <Select
              aria-label="Runtime"
              size="sm"
              value={runtime}
              onValueChange={setRuntime}
              items={[
                { value: "node", label: "Node 24" },
                { value: "bun", label: "Bun 1.3" },
                { value: "deno", label: "Deno 2.5" },
              ]}
            />
          </label>
          <label className="agent-setting">
            <span>Base image</span>
            <Select
              aria-label="Base image"
              size="sm"
              value={image}
              onValueChange={setImage}
              items={[
                { value: "macos-26", label: "macOS 26" },
                { value: "ubuntu", label: "Ubuntu 24" },
                { value: "debian", label: "Debian 13" },
              ]}
            />
          </label>
        </div>
        <label className="agent-setting">
          <span>
            Network access
            <small>Allow fetching packages and docs</small>
          </span>
          <Switch aria-label="Network access" checked={network} onCheckedChange={setNetwork} />
        </label>
        <label className="agent-setting">
          <span>
            Auto-install dependencies
            <small>Run the package manager on first boot</small>
          </span>
          <Switch aria-label="Auto-install dependencies" checked={install} onCheckedChange={setInstall} />
        </label>
        <div className="agent-sheet-progress">
          <span>
            <strong>Building the sandbox</strong>
            <small>Pulling layers · 7 of 10</small>
          </span>
          <output>72%</output>
          <Progress aria-label="Building the sandbox" value={0.72} />
        </div>
      </div>
    </Sheet>
  );
}

export const EnvironmentSheet = memo(EnvironmentSheetView);

function RenameDialogView({
  thread,
  onOpenChange,
  onRename,
}: {
  thread: Thread | null;
  onOpenChange: (open: boolean) => void;
  onRename: (title: string) => void;
}) {
  const [name, setName] = useState(thread?.title ?? "");
  useEffect(() => {
    if (thread) setName(thread.title);
  }, [thread]);
  return (
    <Dialog
      open={thread !== null}
      onOpenChange={onOpenChange}
      title="Rename thread"
      description="A shorter name is easier to find in the sidebar."
      actions={
        <>
          <Button onClick={() => onOpenChange(false)}>Cancel</Button>
          <Button
            variant="filled"
            disabled={!name.trim()}
            onClick={() => {
              onRename(name.trim());
              onOpenChange(false);
            }}
          >
            Rename
          </Button>
        </>
      }
    >
      <Input aria-label="Thread name" value={name} onValueChange={setName} autoFocus onKeyDown={(event) => {
        if (event.key === "Enter" && name.trim()) {
          onRename(name.trim());
          onOpenChange(false);
        }
      }} />
    </Dialog>
  );
}

export const RenameDialog = memo(RenameDialogView);

export function DeleteDialog({
  thread,
  onOpenChange,
  onDelete,
}: {
  thread: Thread | null;
  onOpenChange: (open: boolean) => void;
  onDelete: () => void;
}) {
  return (
    <Dialog
      open={thread !== null}
      onOpenChange={onOpenChange}
      title="Delete this thread?"
      description={thread ? `“${thread.title}” and its run history will be removed from this Mac.` : undefined}
      actions={
        <>
          <Button onClick={() => onOpenChange(false)}>Cancel</Button>
          <Button
            destructive
            onClick={() => {
              onDelete();
              onOpenChange(false);
            }}
          >
            Delete
          </Button>
        </>
      }
    />
  );
}
