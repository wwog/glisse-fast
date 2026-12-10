import type { ReactNode } from "react";

// A small set of line symbols drawn for the agent, in the manner of SF Symbols.
const ICONS = {
  sidebar: (
    <>
      <rect x="2.5" y="3.5" width="13" height="11" rx="2.5" />
      <path d="M6.75 3.5v11M4.25 6.25h.5M4.25 8.25h.5M4.25 10.25h.5" />
    </>
  ),
  "panel-right": (
    <>
      <rect x="2.5" y="3.5" width="13" height="11" rx="2.5" />
      <path d="M11.25 3.5v11M13.25 6.25h.5M13.25 8.25h.5M13.25 10.25h.5" />
    </>
  ),
  gear: (
    <>
      <circle cx="9" cy="9" r="2.25" />
      <path d="M9 2.5v1.6M9 13.9v1.6M2.5 9h1.6M13.9 9h1.6M4.4 4.4l1.15 1.15M12.45 12.45l1.15 1.15M13.6 4.4l-1.15 1.15M5.55 12.45 4.4 13.6" />
    </>
  ),
  plus: <path d="M9 3.5v11M3.5 9h11" />,
  "arrow-up": <path d="M9 14V4M4.5 8.5 9 4l4.5 4.5" />,
  stop: <rect x="5.25" y="5.25" width="7.5" height="7.5" rx="1.6" fill="currentColor" stroke="none" />,
  paperclip: <path d="m12.9 8.4-4.5 4.5a2.55 2.55 0 0 1-3.6-3.6l5.1-5.1a1.8 1.8 0 0 1 2.55 2.55l-5.1 5.1a.95.95 0 0 1-1.35-1.35l4.4-4.4" />,
  image: (
    <>
      <rect x="2.5" y="3.5" width="13" height="11" rx="2" />
      <path d="m2.75 12.25 3.5-3.5 2.75 2.75 2-2 4.25 4" />
      <circle cx="11.5" cy="6.6" r=".95" fill="currentColor" stroke="none" />
    </>
  ),
  folder: <path d="M2.5 5.5a1 1 0 0 1 1-1h3l1.5 1.5h6.5a1 1 0 0 1 1 1v6a1 1 0 0 1-1 1h-11a1 1 0 0 1-1-1z" />,
  terminal: (
    <>
      <rect x="2.5" y="3.5" width="13" height="11" rx="2" />
      <path d="m5.5 7 2 2-2 2M9.5 11h3" />
    </>
  ),
  search: (
    <>
      <circle cx="7.75" cy="7.75" r="4.25" />
      <path d="m11 11 3.5 3.5" />
    </>
  ),
  check: <path d="m3.75 9.5 3.25 3.25 7.25-8" />,
  clock: (
    <>
      <circle cx="9" cy="9" r="6.25" />
      <path d="M9 5.5V9l2.5 1.5" />
    </>
  ),
  ellipsis: (
    <>
      <circle cx="4" cy="9" r="1.15" fill="currentColor" stroke="none" />
      <circle cx="9" cy="9" r="1.15" fill="currentColor" stroke="none" />
      <circle cx="14" cy="9" r="1.15" fill="currentColor" stroke="none" />
    </>
  ),
  star: <path d="m9 2.75 1.9 3.85 4.25.62-3.075 3 0.725 4.23L9 12.45l-3.8 2 0.725-4.23-3.075-3 4.25-.62z" />,
  "star-filled": <path d="m9 2.75 1.9 3.85 4.25.62-3.075 3 0.725 4.23L9 12.45l-3.8 2 0.725-4.23-3.075-3 4.25-.62z" fill="currentColor" />,
  gauge: (
    <>
      <path d="M2.75 13.25a7 7 0 1 1 12.5 0" />
      <path d="m9 10.5 3-3.5" />
      <circle cx="9" cy="10.5" r="1.15" fill="currentColor" stroke="none" />
    </>
  ),
  branch: (
    <>
      <circle cx="5.25" cy="4.5" r="1.6" />
      <circle cx="12.75" cy="13.5" r="1.6" />
      <circle cx="5.25" cy="13.5" r="1.6" />
      <path d="M5.25 6.1v5.8M6.85 4.5h2.65a1.65 1.65 0 0 1 1.65 1.65v5.7" />
    </>
  ),
  globe: (
    <>
      <circle cx="9" cy="9" r="6.25" />
      <path d="M2.9 9h12.2M9 2.75c1.6 1.75 2.4 3.85 2.4 6.25S10.6 13.5 9 15.25C7.4 13.5 6.6 11.4 6.6 9s.8-4.5 2.4-6.25z" />
    </>
  ),
  play: <path d="M6 4.25v9.5L14 9z" fill="currentColor" stroke="none" />,
  trash: (
    <>
      <path d="M3.75 5.25h10.5M7.25 5.25V3.5h3.5v1.75M5 5.25l.65 9.25h6.7L13 5.25M7.5 8v4M10.5 8v4" />
    </>
  ),
  pencil: <path d="m4 14 .85-3.15 7.4-7.4a1.55 1.55 0 0 1 2.2 2.2l-7.4 7.4zM10.75 5.25l2 2" />,
  copy: (
    <>
      <rect x="6.25" y="6.25" width="8.25" height="8.25" rx="1.75" />
      <path d="M11.75 6.25V5.25a1.75 1.75 0 0 0-1.75-1.75H5.25a1.75 1.75 0 0 0-1.75 1.75V10a1.75 1.75 0 0 0 1.75 1.75h1" />
    </>
  ),
  share: (
    <>
      <path d="M9 11.5V2.75M6.25 5.5 9 2.75 11.75 5.5" />
      <path d="M5 7.75H3.75v7.5h10.5v-7.5H13" />
    </>
  ),
  file: (
    <>
      <path d="M4.25 2.75h5.5l4 4v8.5h-9.5z" />
      <path d="M9.75 2.75v4h4" />
    </>
  ),
  code: <path d="m6.5 6-3 3 3 3M11.5 6l3 3-3 3M10.25 3.75l-2.5 10.5" />,
  diff: (
    <>
      <path d="M6 4.25h6M9 13.75H3M4.75 2.75v3M3.25 4.25h3" />
      <path d="M3 10.25h6M6 15.25h6" />
    </>
  ),
  sun: (
    <>
      <circle cx="9" cy="9" r="3" />
      <path d="M9 1.75v1.5M9 14.75v1.5M1.75 9h1.5M14.75 9h1.5M3.9 3.9l1.05 1.05M13.05 13.05l1.05 1.05M14.1 3.9l-1.05 1.05M4.95 13.05 3.9 14.1" />
    </>
  ),
  moon: <path d="M14.5 10.9A6.2 6.2 0 0 1 7.1 3.5a6.25 6.25 0 1 0 7.4 7.4z" />,
  monitor: (
    <>
      <rect x="2.5" y="3" width="13" height="9" rx="1.75" />
      <path d="M9 12v3M6.5 15h5" />
    </>
  ),
  sparkle: (
    <>
      <path d="M9 2.5c.55 3.1 1.9 4.45 5 5-3.1.55-4.45 1.9-5 5-.55-3.1-1.9-4.45-5-5 3.1-.55 4.45-1.9 5-5z" />
      <path d="M14.25 11.25c.25 1.35.85 1.95 2.2 2.2-1.35.25-1.95.85-2.2 2.2-.25-1.35-.85-1.95-2.2-2.2 1.35-.25 1.95-.85 2.2-2.2z" />
    </>
  ),
  leaf: <path d="M14.5 3.5c-6.5 0-10 2.8-10 7 0 1.3.45 2.35 1.3 3.15C7 10.5 9.5 8.6 13 7.75c-2.75 1.5-4.75 3.5-5.75 6.1.5.15 1.05.25 1.6.25 4.15 0 5.65-4.4 5.65-10.6z" />,
  bolt: <path d="M10.25 2.5 4.5 10h3.5l-.75 5.5L13.5 8h-3.5z" />,
  x: <path d="m4.5 4.5 9 9M13.5 4.5l-9 9" />,
  chevron: <path d="m6.75 4.5 4.5 4.5-4.5 4.5" />,
  "chevron-down": <path d="m4.5 6.75 4.5 4.5 4.5-4.5" />,
  download: (
    <>
      <path d="M9 2.75v8M6 8l3 3 3-3" />
      <path d="M3.5 12v2.25h11V12" />
    </>
  ),
  list: (
    <>
      <path d="M6.5 4.75h8M6.5 9h8M6.5 13.25h8" />
      <circle cx="3.6" cy="4.75" r=".85" fill="currentColor" stroke="none" />
      <circle cx="3.6" cy="9" r=".85" fill="currentColor" stroke="none" />
      <circle cx="3.6" cy="13.25" r=".85" fill="currentColor" stroke="none" />
    </>
  ),
  package: (
    <>
      <path d="M9 2.5 15 5.75v6.5L9 15.5 3 12.25v-6.5z" />
      <path d="M3 5.75 9 9l6-3.25M9 9v6.5" />
    </>
  ),
  send: <path d="M2.75 9 15.25 3.5 12.5 15.25 9 10.5zM9 10.5l6.25-7" />,
  command: <path d="M6.5 6.5H4.75a1.75 1.75 0 1 1 1.75-1.75v8.5a1.75 1.75 0 1 1-1.75-1.75h8.5a1.75 1.75 0 1 1-1.75 1.75v-8.5a1.75 1.75 0 1 1 1.75 1.75z" />,
  pin: <path d="M10.75 2.75 15.25 7.25l-1.5 1.5-1.1-.35-2.8 2.8.35 2-1.15 1.15-5.35-5.35 1.15-1.15 2 .35 2.8-2.8-.35-1.1zM5.85 12.15 2.75 15.25" />,
  info: (
    <>
      <circle cx="9" cy="9" r="6.25" />
      <path d="M9 8.25v4M9 5.75h.01" />
    </>
  ),
} satisfies Record<string, ReactNode>;

export type IconName = keyof typeof ICONS;

export function Icon({ name, size }: { name: IconName; size?: number }) {
  return (
    <svg
      viewBox="0 0 18 18"
      width={size}
      height={size}
      fill="none"
      stroke="currentColor"
      strokeWidth={1.5}
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      {ICONS[name]}
    </svg>
  );
}

/** The agent's own mark: a lit glass bead with a star in it. */
export function AuroraMark({ size = 28 }: { size?: number }) {
  return (
    <span className="agent-mark" style={{ width: size, height: size }} aria-hidden="true">
      <svg viewBox="0 0 28 28" width={size} height={size}>
        <defs>
          <radialGradient id="agent-mark-face" cx="34%" cy="24%" r="90%">
            <stop offset="0" stopColor="#cdf3ff" />
            <stop offset="0.42" stopColor="#57b8ff" />
            <stop offset="0.78" stopColor="#5e5ce6" />
            <stop offset="1" stopColor="#241a5e" />
          </radialGradient>
        </defs>
        <circle cx="14" cy="14" r="12.75" fill="url(#agent-mark-face)" />
        <circle cx="14" cy="14" r="12.25" fill="none" stroke="#fff" strokeOpacity=".45" />
        <path
          d="M14 6.2c.65 3.85 2.35 5.55 6.2 6.2-3.85.65-5.55 2.35-6.2 6.2-.65-3.85-2.35-5.55-6.2-6.2 3.85-.65 5.55-2.35 6.2-6.2z"
          fill="#fff"
          fillOpacity=".92"
        />
      </svg>
    </span>
  );
}
