import type { Accent } from "./accents";
// Shapes shared with the Rust backend (serde uses snake_case field names).

export type Compat = "great" | "good" | "tight" | "no";

export interface Gpu {
  name: string;
  vram: number;
  dedicated: boolean;
  vendor: string;
}

export interface Hardware {
  cpu: string;
  cores: number;
  ram_total: number;
  ram_free: number;
  gpus: Gpu[];
  vram: number;
  backend: "cuda" | "vulkan" | "cpu";
}

export interface Params {
  temperature: number;
  top_p: number;
  top_k: number;
  min_p: number;
  repeat_penalty: number;
  /** 0 = no limit */
  max_tokens: number;
  /** -1 = random */
  seed: number;
  reasoning: boolean;
  effort: "low" | "medium" | "high";
  /** Offer the built-in tools (date and time, calculator) to the model. */
  tools: boolean;
  /** Offer web search and page reading to the model. */
  web: boolean;
}

export type Modality = "text" | "image" | "audio" | "video";

export interface Filters {
  compat: "" | "usable" | "great";
  /** Largest model size in billions of parameters, 0 = any */
  maxParams: number;
  /** Largest file in GB, 0 = any */
  maxGb: number;
  reasoning: boolean;
  vision: boolean;
  tools: boolean;
  trusted: boolean;
  uncensored: boolean;
  /** Any of these, empty = all */
  types: Modality[];
  kind: "" | "chat" | "code" | "embedding";
  language: string;
  /** Minimum context length in tokens, 0 = any */
  ctx: number;
  /** Quantization families, any of these, empty = all */
  quant: string[];
  /** Updated within this many days, 0 = any */
  updated: number;
}

export interface Settings {
  system_prompt: string;
  api_enabled: boolean;
  port: number;
  lan: boolean;
  api_key: string;
  /** true: context size chosen from the model and the free memory */
  ctx_auto: boolean;
  ctx_size: number;
  gpu_layers: number;
  models_dir: string;
  engine_variant: "auto" | "cpu" | "vulkan" | "cuda";
  last_model: string;
  accent: Accent;
  /** Interface language: "auto" follows the operating system */
  language: "auto" | "it" | "en";
  /** Show model makers' logos */
  logos: boolean;
  params: Params;
  filters: Filters;
}

export interface Part {
  path: string;
  size: number;
}

export interface ModelFile {
  name: string;
  quant: string | null;
  size: number;
  parts: Part[];
  compat: Compat;
  need: number;
}

export interface Model {
  id: string;
  author: string;
  /** Who made the original model, for the logo */
  maker: string;
  name: string;
  downloads: number;
  likes: number;
  updated: string | null;
  license: string | null;
  gated: boolean;
  pipeline: string | null;
  params: number | null;
  context: number | null;
  arch: string | null;
  reasoning: boolean | null;
  tools: boolean | null;
  vision: boolean;
  uncensored: boolean;
  quants: string[];
  files: ModelFile[] | null;
  mmproj: Part | null;
  recommended: number | null;
  /** Estimated from parameters and quantizations: fit on this PC, suggested quantization and sizes. */
  compat: Compat | null;
  est_quant: string | null;
  est_size: number | null;
  min_size: number | null;
}

export interface SearchPage {
  items: Model[];
  next: string | null;
  total: number | null;
}

export interface Progress {
  id: string;
  repo: string;
  name: string;
  done: number;
  total: number;
  speed: number;
  state: "running" | "paused" | "done" | "error";
  error: string | null;
}

export interface LocalModel {
  path: string;
  repo: string;
  name: string;
  quant: string | null;
  size: number;
  vision: boolean;
}

export interface Caps {
  reasoning: boolean;
  toggle: boolean;
  effort: boolean;
  vision: boolean;
  tools: boolean;
  n_ctx: number;
}

export interface EngineStatus {
  state: "stopped" | "installing" | "loading" | "ready" | "error";
  model: string | null;
  port: number;
  /** true when the public API is the one being served */
  api: boolean;
  /** key the app sends to the running server */
  key: string;
  error: string | null;
  caps: Caps | null;
  installed: { tag: string; variant: string } | null;
  progress: [number, number] | null;
}

export interface Stats {
  prompt?: number;
  completion?: number;
  /** wall-clock time of the whole response */
  ms: number;
  /** tokens per second while generating */
  tps?: number;
}

export interface ToolCall {
  id: string;
  name: string;
  /** arguments as the JSON text the model wrote */
  args: string;
  result?: string;
}

export interface Msg {
  role: "user" | "assistant";
  content: string;
  reasoning?: string;
  /** Tools the model called while writing this answer. */
  tools?: ToolCall[];
  images?: string[];
  /** Attached text files, sent to the model together with the message. */
  files?: { name: string; text: string }[];
  stats?: Stats;
  error?: string;
}

export interface Chat {
  id: string;
  title: string;
  created: number;
  updated: number;
  messages: Msg[];
}

export interface ChatMeta {
  id: string;
  title: string;
  created: number;
  updated: number;
}
