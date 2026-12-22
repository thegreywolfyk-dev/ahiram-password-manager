import { request, type Filter } from "./dialogState";

export async function confirm(message: string, options: { okLabel?: string; danger?: boolean } = {}): Promise<boolean> {
  return (await request({ kind: "ask", message, ...options })) === true;
}

export async function open(options: { directory?: boolean; multiple?: false; title?: string; filters?: Filter[] }): Promise<string | null> {
  const extensions = options.filters?.flatMap((filter) => filter.extensions) ?? [];
  const chosen = await request({
    kind: options.directory ? "folder" : "open",
    title: options.title ?? (options.directory ? "Choose a folder" : "Choose a file"),
    extensions,
  });
  return typeof chosen === "string" ? chosen : null;
}

export async function save(options: { defaultPath: string; title?: string; filters?: Filter[] }): Promise<string | null> {
  const extensions = options.filters?.flatMap((filter) => filter.extensions) ?? [];
  const chosen = await request({ kind: "save", title: options.title ?? "Choose where to save", extensions, name: options.defaultPath });
  return typeof chosen === "string" ? chosen : null;
}
