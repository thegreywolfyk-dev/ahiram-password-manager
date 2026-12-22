// The one queue behind Strongbox's own dialogs, so no Windows dialog is ever used.
export type Filter = { name: string; extensions: string[] };
export type DialogRequest =
  | { kind: "ask"; message: string; okOnly?: boolean; okLabel?: string; danger?: boolean }
  | { kind: "open" | "save" | "folder"; title: string; extensions: string[]; name?: string };
export type Pending = { request: DialogRequest; done: (value: string | boolean | null) => void };

let pending: Pending | null = null;
const listeners = new Set<() => void>();
const changed = () => listeners.forEach((listener) => listener());

export function request(next: DialogRequest): Promise<string | boolean | null> {
  pending?.done(null);
  return new Promise((resolve) => {
    const mine: Pending = { request: next, done: (value) => { if (pending === mine) pending = null; resolve(value); changed(); } };
    pending = mine;
    changed();
  });
}
export const current = () => pending;
export const subscribe = (listener: () => void) => { listeners.add(listener); return () => { listeners.delete(listener); }; };
/** Locking must not leave a question from the open vault on screen. */
export const closeDialogs = () => pending?.done(null);
