import type { ReactNode } from "react";
import type { Category } from "./types";

type IconProps = { size?: number; className?: string };

function Svg({ size = 16, className, children }: IconProps & { children: ReactNode }) {
  return (
    <svg
      className={className}
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.8"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      {children}
    </svg>
  );
}

export function IconLogin(props: IconProps) {
  return (
    <Svg {...props}>
      <circle cx="12" cy="8" r="3.2" />
      <path d="M5.5 19.2c.8-3.2 3.3-5 6.5-5s5.7 1.8 6.5 5" />
    </Svg>
  );
}

export function IconCard(props: IconProps) {
  return (
    <Svg {...props}>
      <rect x="3.5" y="6" width="17" height="12" rx="2.2" />
      <path d="M3.5 10h17" />
      <path d="M7 14.5h4" />
    </Svg>
  );
}

export function IconKey(props: IconProps) {
  return (
    <Svg {...props}>
      <circle cx="8.2" cy="12" r="3.2" />
      <path d="M11.2 12H20l-1.6 1.8L20 16" />
    </Svg>
  );
}

export function IconNote(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="M7 4.5h7.2L19.5 10v9.5H7z" />
      <path d="M14.2 4.5V10h5.3" />
      <path d="M9.5 13.5h5" />
      <path d="M9.5 16.5h3.5" />
    </Svg>
  );
}

export function IconCodes(props: IconProps) {
  return <Svg {...props}><path d="M5 7h7M5 12h7M5 17h7M15.5 7l1.5 1.5 3-3M15.5 12.5l1.5 1.5 3-3" /></Svg>;
}

export function IconStar(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="M12 4.4 14.2 9l5 .7-3.6 3.5.9 5-4.5-2.4L7.5 18.2l.9-5L4.8 9.7l5-.7z" />
    </Svg>
  );
}

export function IconShield(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="M12 3.8 19 6.5v5.3c0 4.2-2.8 7.2-7 8.4-4.2-1.2-7-4.2-7-8.4V6.5z" />
      <path d="m9.2 12 1.9 1.9 3.8-3.8" />
    </Svg>
  );
}

export function IconAssistant(props: IconProps) {
  return <Svg {...props}><path d="M5 6.5A1.5 1.5 0 0 1 6.5 5h11A1.5 1.5 0 0 1 19 6.5v8a1.5 1.5 0 0 1-1.5 1.5H12l-4 3.5V16H6.5A1.5 1.5 0 0 1 5 14.5z" /><path d="m9.3 10.5 1.8 1.8 3.6-3.6" /></Svg>;
}

export function IconSearch(props: IconProps) {
  return (
    <Svg {...props}>
      <circle cx="11" cy="11" r="6" />
      <path d="m16 16 4 4" />
    </Svg>
  );
}

export function IconLock(props: IconProps) {
  return (
    <Svg {...props}>
      <rect x="5.5" y="11" width="13" height="9" rx="2" />
      <path d="M8.2 11V8.4a3.8 3.8 0 0 1 7.6 0V11" />
    </Svg>
  );
}

export function IconPlus(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="M12 5v14M5 12h14" />
    </Svg>
  );
}

export function IconImport(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="M12 4v10" />
      <path d="m8.5 10.5 3.5 3.5 3.5-3.5" />
      <path d="M5 18.5h14" />
    </Svg>
  );
}

export function IconSettings(props: IconProps) {
  return (
    <Svg {...props}>
      <circle cx="12" cy="12" r="3" />
      <path d="M12 4.5v1.8M12 17.7v1.8M4.5 12h1.8M17.7 12h1.8M6.4 6.4l1.3 1.3M16.3 16.3l1.3 1.3M17.6 6.4l-1.3 1.3M7.7 16.3l-1.3 1.3" />
    </Svg>
  );
}

export function IconMoon(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="M16.5 13.2A6.4 6.4 0 0 1 10.8 5 6.6 6.6 0 1 0 19 14.4a6.3 6.3 0 0 1-2.5-1.2z" />
    </Svg>
  );
}

export function IconSun(props: IconProps) {
  return (
    <Svg {...props}>
      <circle cx="12" cy="12" r="3.4" />
      <path d="M12 3.8v1.7M12 18.5v1.7M3.8 12h1.7M18.5 12h1.7M6.1 6.1l1.2 1.2M16.7 16.7l1.2 1.2M17.9 6.1l-1.2 1.2M7.3 16.7l-1.2 1.2" />
    </Svg>
  );
}

export function IconCopy(props: IconProps) {
  return (
    <Svg {...props}>
      <rect x="8.5" y="8.5" width="10" height="10" rx="1.8" />
      <path d="M6.5 15.5H5.8A1.8 1.8 0 0 1 4 13.7V5.8A1.8 1.8 0 0 1 5.8 4h7.9A1.8 1.8 0 0 1 15.5 5.8v.7" />
    </Svg>
  );
}

export function IconEye(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="M3.5 12s3.2-6 8.5-6 8.5 6 8.5 6-3.2 6-8.5 6-8.5-6-8.5-6z" />
      <circle cx="12" cy="12" r="2.3" />
    </Svg>
  );
}

export function IconVault(props: IconProps) {
  return (
    <Svg {...props}>
      <rect x="4" y="5" width="16" height="14" rx="2.4" />
      <circle cx="12" cy="12" r="3.1" />
      <path d="M12 12h2.4" />
    </Svg>
  );
}

export function IconTrash(props: IconProps) {
  return <Svg {...props}><path d="M5 7h14M10 4h4M7 7l.8 11.2A2 2 0 0 0 9.8 20h4.4a2 2 0 0 0 2-1.8L17 7M10.5 11v5M13.5 11v5" /></Svg>;
}

export function IconSpark(props: IconProps) {
  return <Svg {...props}><path d="M12 4l1.7 5.3L19 11l-5.3 1.7L12 18l-1.7-5.3L5 11l5.3-1.7zM18.5 16.5v4M16.5 18.5h4" /></Svg>;
}

export function IconTag(props: IconProps) {
  return <Svg {...props}><path d="M4 5.5A1.5 1.5 0 0 1 5.5 4h5.6a2 2 0 0 1 1.4.6l7 7a2 2 0 0 1 0 2.8l-5.1 5.1a2 2 0 0 1-2.8 0l-7-7A2 2 0 0 1 4 11.1z" /><circle cx="8.5" cy="8.5" r="1" /></Svg>;
}

export function IconFolder(props: IconProps) {
  return <Svg {...props}><path d="M3.5 7A1.5 1.5 0 0 1 5 5.5h4l2 2.5h8A1.5 1.5 0 0 1 20.5 9.5V17a1.5 1.5 0 0 1-1.5 1.5H5A1.5 1.5 0 0 1 3.5 17z" /></Svg>;
}

export function IconFile(props: IconProps) {
  return <Svg {...props}><path d="M7 4h7l4.5 4.5V18.5A1.5 1.5 0 0 1 17 20H7a1.5 1.5 0 0 1-1.5-1.5v-13A1.5 1.5 0 0 1 7 4zM14 4v4.5h4.5" /></Svg>;
}

export function IconArrowUp(props: IconProps) {
  return <Svg {...props}><path d="M12 19V5M6 11l6-6 6 6" /></Svg>;
}

export function IconChevron(props: IconProps) {
  return <Svg {...props}><path d="m7 10 5 5 5-5" /></Svg>;
}

export function IconCheck(props: IconProps) {
  return <Svg {...props}><path d="m5.5 12.5 4 4 9-9" /></Svg>;
}

export function IconMinimize(props: IconProps) {
  return <Svg {...props}><path d="M6 12h12" /></Svg>;
}

export function IconMaximize(props: IconProps) {
  return <Svg {...props}><rect x="6.5" y="6.5" width="11" height="11" rx="2" /></Svg>;
}

export function IconClose(props: IconProps) {
  return <Svg {...props}><path d="m7 7 10 10M17 7 7 17" /></Svg>;
}

/** Strongbox's own mark: a round safe door with a keyhole. Same drawing as src-tauri/icons/logo.svg. */
export function Logo({ size = 36 }: { size?: number }) {
  return (
    <svg className="logo" width={size} height={size} viewBox="0 0 64 64" aria-hidden="true">
      <defs>
        <linearGradient id="logo-back" x1="0" y1="0" x2="1" y2="1">
          <stop offset="0" stopColor="#17a08c" />
          <stop offset="1" stopColor="#075e55" />
        </linearGradient>
      </defs>
      <rect width="64" height="64" rx="16" fill="url(#logo-back)" />
      <circle cx="32" cy="32" r="19" fill="none" stroke="#fff" strokeWidth="5" />
      <path d="M32 8v6M32 50v6M8 32h6M50 32h6" stroke="#fff" strokeWidth="5" strokeLinecap="round" />
      <path d="M32 23a6 6 0 0 0-3 11.2L27.5 41h9L35 34.2A6 6 0 0 0 32 23z" fill="#fff" />
    </svg>
  );
}

export function CategoryIcon({ category, size = 16 }: { category: Category; size?: number }) {
  if (category === "card") return <IconCard size={size} />;
  if (category === "api_key") return <IconKey size={size} />;
  if (category === "codes") return <IconCodes size={size} />;
  if (category === "note") return <IconNote size={size} />;
  return <IconLogin size={size} />;
}
