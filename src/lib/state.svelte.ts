import { call, on } from "./api";
import { errText } from "./i18n";
import type {
  ChatMeta,
  EngineStatus,
  Filters,
  Hardware,
  LocalModel,
  Model,
  ModelFile,
  Params,
  Progress,
  Settings,
} from "./types";

export type View = "chat" | "models" | "settings";

export const DEFAULT_PARAMS: Params = {
  temperature: 0.7,
  top_p: 0.95,
  top_k: 40,
  min_p: 0.05,
  repeat_penalty: 1,
  max_tokens: 0,
  seed: -1,
  reasoning: true,
  effort: "medium",
  tools: false,
  web: false,
};

export const DEFAULT_FILTERS: Filters = {
  compat: "",
  maxParams: 0,
  maxGb: 0,
  reasoning: false,
  vision: false,
  tools: false,
  trusted: false,
  uncensored: false,
  types: [],
  kind: "",
  language: "",
  ctx: 0,
  quant: [],
  updated: 0,
};

export const app = $state({
  ready: false,
  view: "chat" as View,
  modelsTab: "library" as "library" | "discover",
  // Filled by init() before anything renders.
  settings: null! as Settings,
  hw: null! as Hardware,
  engine: {
    state: "stopped",
    model: null,
    port: 0,
    api: false,
    key: "",
    error: null,
    caps: null,
    installed: null,
    progress: null,
  } as EngineStatus,
  library: [] as LocalModel[],
  downloads: [] as Progress[],
  chats: [] as ChatMeta[],
  toast: "",
  /** Free physical memory in bytes, refreshed every few seconds. */
  ramFree: 0,
  /** How far the running Hugging Face request is, as last reported by the backend. */
  searchProgress: { request: 0, percent: 0 },
});

export async function init() {
  const [settings, hw, engine, library, downloads, chats] = await Promise.all([
    call<Settings>("get_settings"),
    call<Hardware>("get_hardware"),
    call<EngineStatus>("engine_status"),
    call<LocalModel[]>("library_list"),
    call<Progress[]>("downloads_list"),
    call<ChatMeta[]>("chats_list"),
  ]);
  settings.params = { ...DEFAULT_PARAMS, ...(settings.params ?? {}) };
  settings.filters = { ...DEFAULT_FILTERS, ...(settings.filters ?? {}) };
  settings.language ||= "auto";
  // The quantization filter used to hold a single value.
  const quant: unknown = settings.filters.quant;
  if (!Array.isArray(quant)) settings.filters.quant = typeof quant === "string" && quant ? [quant] : [];
  Object.assign(app, { settings, hw, engine, library, downloads, chats });

  on<typeof app.searchProgress>("search", (p) => (app.searchProgress = p));
  on<EngineStatus>("engine", (status) => (app.engine = status));
  on<Progress>("download", (p) => {
    const i = app.downloads.findIndex((d) => d.id === p.id);
    if (i >= 0) app.downloads[i] = p;
    else app.downloads.push(p);
    if (p.state === "done") void refreshLibrary();
  });
  const poll = () => void call<number>("ram_free").then((n) => (app.ramFree = n)).catch(() => {});
  poll();
  setInterval(() => !document.hidden && poll(), 2500);
  app.ready = true;
}

let saveTimer: ReturnType<typeof setTimeout>;
/** Persists settings shortly after the last change. */
export function saveSettings() {
  clearTimeout(saveTimer);
  saveTimer = setTimeout(() => {
    call("save_settings", { settings: $state.snapshot(app.settings) }).catch((e) => toast(errText(e)));
  }, 300);
}

/** Saves the interface language and reloads the window, so every text and date format follows it. */
export async function changeLanguage() {
  clearTimeout(saveTimer);
  try {
    await call("save_settings", { settings: $state.snapshot(app.settings) });
    location.reload();
  } catch (e) {
    toast(errText(e));
  }
}

export function showModels(tab: "library" | "discover") {
  app.modelsTab = tab;
  app.view = "models";
}

/** Starts (or resumes) the download of one file of a Hugging Face repo, plus its vision projector if any. */
export async function startDownload(model: Model, file: ModelFile) {
  try {
    await call("download_start", {
      repo: model.id,
      name: file.name,
      parts: model.mmproj ? [...file.parts, model.mmproj] : file.parts,
    });
  } catch (e) {
    toast(errText(e));
  }
}

/** The running download of a repo file, "local" if it is already on disk, otherwise null. */
export function fileState(repo: string, name: string): Progress | "local" | null {
  const job = app.downloads.find((d) => d.id === `${repo}/${name}`);
  if (job && job.state !== "done") return job;
  if (job || app.library.some((l) => l.repo === repo && l.name === name)) return "local";
  return null;
}

export async function refreshLibrary() {
  app.library = await call<LocalModel[]>("library_list");
}

export async function loadModel(path: string) {
  try {
    app.settings.last_model = path;
    await call("engine_start", { path });
  } catch (e) {
    toast(errText(e));
  }
}

export async function unloadModel() {
  await call("engine_stop").catch((e) => toast(errText(e)));
}

/** "…/Qwen3-0.6B-Q4_K_M.gguf" -> "Qwen3-0.6B-Q4_K_M" */
export function modelLabel(path: string | null): string {
  if (!path) return "";
  const local = app.library.find((m) => m.path === path);
  const name = local?.name ?? path.split(/[\\/]/).pop() ?? path;
  return name.replace(/\.gguf$/i, "");
}

let toastTimer: ReturnType<typeof setTimeout>;
export function toast(message: string) {
  app.toast = message;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => (app.toast = ""), 4000);
}
