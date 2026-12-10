import { Button, Glass, Switch } from "glisse";
import { useEffect, useRef, useState } from "react";

import { Icon } from "./icons";

interface Stats {
  fps: number;
  ms: number;
  drops: number;
  long: number;
  /** How late the frame callback started: the main thread's load, not the GPU's. */
  late: number;
  history: number[];
}

/** A small, always-on frame monitor: enough to tell a 60fps slide from a 38fps one. */
function useFrames(open: boolean, stress: boolean): { stats: Stats; tick: number } {
  const [stats, setStats] = useState<Stats>({ fps: 60, ms: 16.7, drops: 0, long: 0, late: 0, history: [] });
  const [tick, setTick] = useState(0);

  useEffect(() => {
    if (!open) return;
    const frameTimes: number[] = [];
    let frame = 0;
    let last = performance.now();
    let reported = last;
    let late = 0;
    let counted = 0;
    const loop = (now: number) => {
      const delta = now - last;
      last = now;
      // Measured at the callback's start: a busy main thread starts it later.
      late += Math.max(0, performance.now() - now);
      counted += 1;
      // A callback that shares its predecessor's timestamp isn't a frame.
      if (delta > 2 && delta < 250) frameTimes.push(delta);
      if (frameTimes.length > 120) frameTimes.shift();
      if (stress) setTick((value) => (value + 1) % 1_000_000);
      if (now - reported >= 400 && frameTimes.length) {
        const recent = frameTimes.slice(-40);
        const average = recent.reduce((sum, value) => sum + value, 0) / Math.max(1, recent.length);
        const sorted = [...recent].sort((a, b) => a - b);
        // Judged against the display's own cadence: a 30Hz panel's 33ms frames
        // aren't drops, and a 120Hz panel's 20ms frames would be.
        const cadence = sorted[Math.floor(sorted.length / 2)] ?? average;
        const fps = Math.min(240, Math.round(1000 / Math.max(1, average)));
        setStats((now) => ({
          fps,
          ms: Math.round(average * 10) / 10,
          // What went over the last second or so, not since the page opened:
          // a slow start shouldn't read as jank forever.
          drops: recent.filter((value) => value > Math.max(24, cadence * 1.6)).length,
          long: recent.filter((value) => value > Math.max(50, cadence * 3)).length,
          late: Math.round((late / Math.max(1, counted)) * 10) / 10,
          history: [...now.history, fps].slice(-40),
        }));
        late = 0;
        counted = 0;
        reported = now;
      }
      frame = requestAnimationFrame(loop);
    };
    frame = requestAnimationFrame(loop);
    return () => cancelAnimationFrame(frame);
  }, [open, stress]);

  return { stats, tick };
}

export function PerformanceHUD({
  open,
  stress,
  onStressChange,
  onClose,
}: {
  open: boolean;
  stress: boolean;
  onStressChange: (stress: boolean) => void;
  onClose: () => void;
}) {
  const { stats, tick } = useFrames(open, stress);
  const canvas = useRef<HTMLCanvasElement>(null);
  const tone = stats.fps >= 55 ? "good" : stats.fps >= 42 ? "fair" : "poor";
  // When a screenshot says 30, these say whether it was a Retina display, a
  // large window, or full glass — the three things that change the cost most.
  const where = { dpr: devicePixelRatio || 1, width: innerWidth, height: innerHeight };

  // The samples as they came, as a line: nothing smoothed, nothing invented.
  useEffect(() => {
    const el = canvas.current;
    if (!open || !el) return;
    const context = el.getContext("2d");
    if (!context) return;
    const ratio = devicePixelRatio || 1;
    const width = 132;
    const height = 30;
    el.width = width * ratio;
    el.height = height * ratio;
    context.scale(ratio, ratio);
    context.clearRect(0, 0, width, height);
    const samples = stats.history;
    if (!samples.length) return;
    // One sample is a line across, not a triangle.
    const values = samples.length === 1 ? [samples[0]!, samples[0]!] : samples;
    const accent = getComputedStyle(el).getPropertyValue("--ag-accent").trim() || "#0a84ff";
    const x = (i: number) => (i / (values.length - 1)) * width;
    const y = (fps: number) => height - Math.min(1, Math.max(0, (fps - 20) / 60)) * height;
    context.beginPath();
    values.forEach((value, i) => {
      if (i === 0) context.moveTo(x(i), y(value));
      else context.lineTo(x(i), y(value));
    });
    context.strokeStyle = accent;
    context.lineWidth = 1.5;
    context.lineJoin = "round";
    context.stroke();
    context.lineTo(width, height);
    context.lineTo(0, height);
    context.closePath();
    context.save();
    context.globalAlpha = 0.18;
    context.fillStyle = accent;
    context.fill();
    context.restore();
  }, [open, stats.history]);

  if (!open) return null;

  return (
    <Glass className="agent-hud" aria-label="Frame rate" role="complementary">
      <div className="agent-hud-head">
        <span className="agent-hud-title">
          <i data-tone={tone} aria-hidden />
          Performance
        </span>
        <Button size="sm" icon={<Icon name="x" />} aria-label="Hide performance" onClick={onClose} className="agent-hud-close" />
      </div>
      <div className="agent-hud-main">
        <div className="agent-hud-reading" data-tone={tone}>
          <strong>{stats.fps}</strong>
          <span>fps</span>
        </div>
        <canvas ref={canvas} className="agent-hud-chart" aria-hidden />
      </div>
      <div className="agent-hud-stats">
        <span>{stats.ms.toFixed(1)} ms</span>
        <span>{stats.drops} slow</span>
        <span>{stats.long} long</span>
      </div>
      <div className="agent-hud-where">
        DPR {where.dpr} · {where.width}×{where.height} · main {stats.late.toFixed(1)}ms
      </div>
      <label className="agent-hud-stress">
        <span>
          Stress React
          {stress && <em>· {tick.toLocaleString("en")}</em>}
        </span>
        <Switch aria-label="Stress React" checked={stress} onCheckedChange={onStressChange} />
      </label>
    </Glass>
  );
}
