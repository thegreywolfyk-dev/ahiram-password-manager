import { useEffect, useId, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { IconCheck, IconChevron, IconClose, IconMaximize, IconMinimize } from "./icons";
import { isTauri } from "./api";

/** Strongbox's own top bar. Drag it to move the window; double-click to maximize. */
export function TitleBar({ children }: { children?: ReactNode }) {
  return (
    <header className="titlebar" data-tauri-drag-region>
      {children}
      {isTauri() && (
        <div className="window-controls">
          <button aria-label="Minimize" onClick={() => getCurrentWindow().minimize()}><IconMinimize /></button>
          <button aria-label="Maximize or restore" onClick={() => getCurrentWindow().toggleMaximize()}><IconMaximize /></button>
          <button aria-label="Lock and close" className="close" onClick={() => getCurrentWindow().close()}><IconClose /></button>
        </div>
      )}
    </header>
  );
}

/** Password box with a Show button that stays. The one built into WebView2 goes away when the box loses focus. */
export function PasswordField({ label, value, onChange, show, onShow, ...input }: {
  label: string; value: string; onChange: (value: string) => void; show: boolean; onShow: (show: boolean) => void;
  autoFocus?: boolean; onKeyDown?: (e: KeyboardEvent<HTMLInputElement>) => void;
}) {
  return (
    <div className="password-field">
      <label>{label}
        <input {...input} type={show ? "text" : "password"} value={value} onChange={(e) => onChange(e.target.value)} />
      </label>
      <button className="inset" type="button" aria-label={`${show ? "Hide" : "Show"} ${label}`} onClick={() => onShow(!show)}>{show ? "Hide" : "Show"}</button>
    </div>
  );
}

export function Check({ label, checked, onChange }: { label: string; checked: boolean; onChange: (checked: boolean) => void }) {
  return (
    <label className="check">
      <input type="checkbox" checked={checked} onChange={(e) => onChange(e.target.checked)} />
      {label}
    </label>
  );
}

export function NumberField({ label, value, min, max, onChange }: { label: string; value: number; min: number; max?: number; onChange: (value: number) => void }) {
  const id = useId();
  const clamp = (n: number) => Math.max(min, Math.min(max ?? Number.MAX_SAFE_INTEGER, n));
  return (
    <div className="labelled">
      <label htmlFor={id}>{label}</label>
      <div className="stepper">
        <button type="button" aria-label={`Lower: ${label}`} disabled={value <= min} onClick={() => onChange(clamp(value - 1))}>−</button>
        <input id={id} type="number" min={min} max={max} value={value} onChange={(e) => onChange(Number(e.target.value))} onBlur={() => onChange(clamp(value || min))} />
        <button type="button" aria-label={`Raise: ${label}`} disabled={max !== undefined && value >= max} onClick={() => onChange(clamp(value + 1))}>+</button>
      </div>
    </div>
  );
}

export function Select<T extends string>({ label, value, options, onChange }: { label: string; value: T; options: [T, string][]; onChange: (value: T) => void }) {
  const id = useId();
  const root = useRef<HTMLDivElement>(null);
  const [open, setOpen] = useState(false);
  const [active, setActive] = useState(0);
  const at = options.findIndex(([key]) => key === value);

  useEffect(() => {
    if (!open) return;
    setActive(Math.max(0, at));
    const away = (event: MouseEvent) => { if (!root.current?.contains(event.target as Node)) setOpen(false); };
    document.addEventListener("mousedown", away);
    return () => document.removeEventListener("mousedown", away);
  }, [open, at]);

  function onKey(event: KeyboardEvent) {
    const step = event.key === "ArrowDown" ? 1 : event.key === "ArrowUp" ? -1 : 0;
    if (step) {
      event.preventDefault();
      if (open) setActive((n) => Math.max(0, Math.min(options.length - 1, n + step)));
      else setOpen(true);
    } else if (open && (event.key === "Enter" || event.key === " ")) {
      event.preventDefault();
      onChange(options[active][0]);
      setOpen(false);
    } else if (open && (event.key === "Escape" || event.key === "Tab")) {
      if (event.key === "Escape") event.preventDefault();
      setOpen(false);
    }
  }

  return (
    <div className="labelled select" ref={root}>
      <span id={`${id}-label`} className="label-text">{label}</span>
      <button
        type="button" role="combobox" className="select-button" aria-labelledby={`${id}-label ${id}-value`} aria-expanded={open} aria-controls={`${id}-list`}
        aria-activedescendant={open ? `${id}-${active}` : undefined} onClick={() => setOpen(!open)} onKeyDown={onKey}
      >
        <span id={`${id}-value`}>{options[at]?.[1]}</span><IconChevron />
      </button>
      {open && (
        <ul id={`${id}-list`} role="listbox" aria-labelledby={`${id}-label`}>
          {options.map(([key, text], index) => (
            <li
              key={key} id={`${id}-${index}`} role="option" ref={index === active ? (el) => el?.scrollIntoView?.({ block: "nearest" }) : undefined} aria-selected={key === value} className={index === active ? "active" : ""}
              onMouseEnter={() => setActive(index)} onMouseDown={(e) => e.preventDefault()} onClick={() => { onChange(key); setOpen(false); }}
            >
              {text}{key === value && <IconCheck />}
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
