import { useCallback, useEffect, useRef, useState, useSyncExternalStore, type ReactNode } from "react";
import { api } from "./api";
import { current, subscribe, type DialogRequest, type Pending } from "./dialogState";
import { IconArrowUp, IconFile, IconFolder } from "./icons";
import type { FolderView } from "./types";

/** A dialog that keeps the keyboard inside it and closes with Escape. */
export function Dialog({ title, onClose, children, actions, size }: {
  title: string; onClose: () => void; children: ReactNode; actions: ReactNode; size?: "small" | "large";
}) {
  const panel = useRef<HTMLDivElement>(null);
  const close = useRef(onClose);
  close.current = onClose;
  useEffect(() => {
    const before = document.activeElement as HTMLElement | null;
    const box = panel.current;
    if (box && !box.contains(document.activeElement)) (box.querySelector<HTMLElement>("[data-first]") ?? box).focus();
    const onKey = (event: KeyboardEvent) => {
      // Only the dialog on top reacts.
      const all = document.querySelectorAll(".modal");
      if (!box || all[all.length - 1] !== box) return;
      if (box.querySelector("[role='listbox']")) return; // an open drop-down closes first
      if (event.key === "Escape") { event.stopImmediatePropagation(); close.current(); return; }
      if (event.key !== "Tab") return;
      const stops = [...box.querySelectorAll<HTMLElement>("button:not(:disabled), input, textarea, [tabindex='0']")];
      if (!stops.length) return;
      const first = stops[0], last = stops[stops.length - 1];
      if (event.shiftKey && (document.activeElement === first || document.activeElement === box)) { event.preventDefault(); last.focus(); }
      else if (!event.shiftKey && document.activeElement === last) { event.preventDefault(); first.focus(); }
    };
    document.addEventListener("keydown", onKey, true);
    return () => { document.removeEventListener("keydown", onKey, true); before?.focus?.(); };
  }, []);
  return (
    <div className="modal-backdrop">
      <div className={`modal ${size ?? ""}`} role="dialog" aria-modal="true" aria-label={title} ref={panel} tabIndex={-1}>
        <h2 className="modal-title">{title}</h2>
        <div className="modal-body">{children}</div>
        <div className="modal-actions">{actions}</div>
      </div>
    </div>
  );
}

export function DialogHost() {
  const pending = useSyncExternalStore(subscribe, current);
  if (!pending) return null;
  return pending.request.kind === "ask"
    ? <AskDialog request={pending.request} done={pending.done} />
    : <FileDialog key={pending.request.kind + pending.request.title} request={pending.request} done={pending.done} />;
}

function AskDialog({ request, done }: { request: Extract<DialogRequest, { kind: "ask" }>; done: Pending["done"] }) {
  return (
    <Dialog
      size="small"
      title={request.okOnly ? "Please note" : "Are you sure?"}
      onClose={() => done(false)}
      actions={<>
        {!request.okOnly && <button className="ghost" data-first onClick={() => done(false)}>Cancel</button>}
        <button className={request.danger ? "danger" : ""} data-first={request.okOnly || undefined} onClick={() => done(true)}>{request.okLabel ?? (request.okOnly ? "OK" : "Continue")}</button>
      </>}
    >
      <p>{request.message}</p>
    </Dialog>
  );
}

/** Long names keep their end, so two files that start the same can be told apart. */
function FileName({ name }: { name: string }) {
  if (name.length < 34) return <span className="file-name">{name}</span>;
  return <span className="file-name"><span>{name.slice(0, -14)}</span><span>{name.slice(-14)}</span></span>;
}

function FileDialog({ request, done }: { request: Exclude<DialogRequest, { kind: "ask" }>; done: Pending["done"] }) {
  const [view, setView] = useState<FolderView | null>(null);
  const [error, setError] = useState("");
  const [chosen, setChosen] = useState("");
  const [name, setName] = useState(request.name ?? "");
  const [replace, setReplace] = useState(false);

  const go = useCallback(async (path: string | null) => {
    try {
      const next = await api.listFolder(path, request.extensions);
      setView(next); setChosen(""); setReplace(false); setError("");
    } catch (e) {
      setError(String(e));
    }
  }, [request.extensions]);
  useEffect(() => { void go(null); }, [go]);

  async function finish() {
    if (!view) return;
    if (request.kind === "folder") return done(view.path);
    if (request.kind === "open") return chosen ? done(chosen) : undefined;
    const typed = name.trim();
    if (!typed || /[<>:"/\\|?*]/.test(typed)) return setError('Use a file name without any of these: < > : " / \\ | ? *');
    const extension = request.extensions[0];
    const full = extension && !typed.toLowerCase().endsWith(`.${extension}`) ? `${typed}.${extension}` : typed;
    const path = `${view.path.replace(/\\$/, "")}\\${full}`;
    const kind = await api.pathKind(path);
    if (kind === "folder") return setError(`There is already a folder called ${full} here. Choose another name.`);
    if (kind === "file" && !replace) { setReplace(true); return setError(`${full} already exists here. Press Replace to overwrite it, or change the name.`); }
    done(path);
  }

  const action = request.kind === "folder" ? "Use this folder" : request.kind === "open" ? "Open" : replace ? "Replace" : "Save";
  return (
    <Dialog
      size="large"
      title={request.title}
      onClose={() => done(null)}
      actions={<>
        <button className="ghost" onClick={() => done(null)}>Cancel</button>
        <button className={replace ? "danger" : ""} disabled={!view || (request.kind === "open" && !chosen)} onClick={finish}>{action}</button>
      </>}
    >
      <div className="files">
        <div className="file-places">
          {view?.places.map((place) => (
            <button key={place.path} className={`nav-btn ${view.path === place.path ? "active" : ""}`} onClick={() => go(place.path)}>{place.name}</button>
          ))}
        </div>
        <div className="file-main">
          <div className="file-path">
            <button className="icon-btn" aria-label="Up one folder" disabled={!view?.parent} onClick={() => view?.parent && go(view.parent)}><IconArrowUp /></button>
            <span>{view?.path ?? "Opening…"}</span>
          </div>
          <div className="file-list">
            {view?.entries.length === 0 && <div className="empty">{request.kind === "folder" ? "No folders inside this one." : `No folders or ${request.extensions.map((e) => `.${e}`).join(" or ")} files here.`}</div>}
            {view?.entries.map((entry) => (
              <button
                key={entry.path}
                className={`file-row ${chosen === entry.path ? "active" : ""}`}
                onClick={() => {
                  if (entry.is_folder) void go(entry.path);
                  else if (request.kind === "save") { setName(entry.name); setReplace(false); }
                  else setChosen(entry.path);
                }}
                onDoubleClick={() => { if (!entry.is_folder && request.kind === "open") done(entry.path); }}
              >
                {entry.is_folder ? <IconFolder /> : <IconFile />}<FileName name={entry.name} />
              </button>
            ))}
          </div>
        </div>
      </div>
      {request.kind === "save" && (
        <label>File name
          <input value={name} onChange={(e) => { setName(e.target.value); setReplace(false); setError(""); }} />
        </label>
      )}
      {error && <div className="error">{error}</div>}
    </Dialog>
  );
}
