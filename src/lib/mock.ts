// Sample data so the interface can be opened in a plain browser with `pnpm dev`.
// Loaded only in development builds outside Tauri; it is not part of the shipped app.

import type { Chat, Compat, EngineStatus, Hardware, LocalModel, Model, ModelFile, Progress } from "./types";

const GB = 2 ** 30;
const hw: Hardware = {
  cpu: "12th Gen Intel(R) Core(TM) i7-12700H",
  cores: 20,
  ram_total: 16 * GB,
  ram_free: 6 * GB,
  gpus: [{ name: "Intel(R) Iris(R) Xe Graphics", vram: 128 * 2 ** 20, dedicated: false, vendor: "intel" }],
  vram: 0,
  backend: "cpu",
};

function file(base: string, quant: string, gb: number): ModelFile {
  const size = gb * GB;
  const need = size * 1.1 + GB;
  const compat: Compat = need <= 9.6 * GB ? "good" : need <= 13.6 * GB ? "tight" : "no";
  const name = `${base}-${quant}.gguf`;
  return { name, quant, size, parts: [{ path: name, size }], compat, need };
}

function model(id: string, o: Partial<Model> & { sizes: [string, number][] }): Model {
  const [author, name] = id.split("/");
  const base = name.replace(/-GGUF$/i, "");
  const files = o.sizes.map(([q, gb]) => file(base, q, gb));
  const recommended = files.findIndex((f) => f.quant === "Q4_K_M" && f.compat === "good");
  return {
    id,
    author,
    maker: author,
    name,
    downloads: 100_000,
    likes: 500,
    updated: new Date(Date.now() - 20 * 86_400_000).toISOString(),
    license: "apache-2.0",
    gated: false,
    pipeline: "text-generation",
    params: 4e9,
    context: 32768,
    arch: "qwen3",
    reasoning: true,
    tools: true,
    vision: false,
    uncensored: false,
    quants: files.map((f) => f.quant!),
    files,
    mmproj: null,
    recommended: recommended >= 0 ? recommended : null,
    compat: files[0].compat,
    est_quant: (files[recommended] ?? files[0]).quant,
    est_size: (files[recommended] ?? files[0]).size,
    min_size: files[0].size,
    ...o,
  };
}

const models: Model[] = [
  model("unsloth/Qwen3-4B-GGUF", {
    maker: "Qwen",
    downloads: 1_240_000,
    likes: 2130,
    params: 4.02e9,
    context: 40960,
    sizes: [["Q3_K_M", 2.1], ["Q4_K_M", 2.5], ["Q6_K", 3.3], ["Q8_0", 4.3], ["F16", 8.1]],
  }),
  model("bartowski/gemma-3-12b-it-GGUF", {
    downloads: 860_000,
    likes: 1410,
    params: 12.2e9,
    context: 131072,
    arch: "gemma3",
    license: "gemma",
    reasoning: false,
    vision: true,
    mmproj: { path: "mmproj-gemma-3-12b-it-f16.gguf", size: 0.85 * GB },
    sizes: [["Q4_K_M", 7.3], ["Q5_K_M", 8.6], ["Q8_0", 13.0]],
  }),
  model("lmstudio-community/DeepSeek-R1-Distill-Qwen-32B-GGUF", {
    downloads: 412_000,
    likes: 980,
    params: 32.8e9,
    context: 131072,
    license: "mit",
    tools: false,
    sizes: [["Q4_K_M", 19.9], ["Q6_K", 26.9]],
  }),
  model("HuggingFaceTB/SmolLM2-1.7B-Instruct-GGUF", {
    downloads: 95_000,
    likes: 310,
    params: 1.71e9,
    context: 8192,
    arch: "llama",
    reasoning: false,
    updated: new Date(Date.now() - 300 * 86_400_000).toISOString(),
    sizes: [["Q4_K_M", 1.06], ["Q8_0", 1.82]],
  }),
  model("microsoft/Phi-4-mini-instruct-gguf", {
    downloads: 233_000,
    likes: 640,
    params: 3.84e9,
    context: 131072,
    arch: "phi3",
    license: "mit",
    reasoning: null,
    tools: null,
    sizes: [["Q4_K_M", 2.5], ["Q8_0", 4.1]],
  }),
  model("mradermacher/Llama-3.2-3B-Instruct-abliterated-GGUF", {
    downloads: 61_000,
    params: 3.2e9,
    arch: "llama",
    uncensored: true,
    reasoning: false,
    sizes: [["Q2_K", 1.4], ["IQ3_M", 1.6], ["Q4_K_M", 2.0], ["BF16", 6.4]],
  }),
  model("ggml-org/ultravox-v0_5-llama-3_2-1b-GGUF", {
    downloads: 22_000,
    params: 1.3e9,
    pipeline: "audio-text-to-text",
    arch: "llama",
    reasoning: false,
    tools: false,
    sizes: [["Q4_K_M", 0.8], ["F16", 2.6]],
  }),
  model("city96/Wan2.1-T2V-1.3B-gguf", {
    downloads: 40_000,
    params: 1.4e9,
    pipeline: "text-to-video",
    arch: "wan",
    reasoning: null,
    tools: null,
    sizes: [["Q4_K_M", 0.9], ["Q8_0", 1.5]],
  }),
];

const library: LocalModel[] = [
  {
    path: "C:\\models\\unsloth\\Qwen3-4B-GGUF\\Qwen3-4B-Q4_K_M.gguf",
    repo: "unsloth/Qwen3-4B-GGUF",
    name: "Qwen3-4B-Q4_K_M.gguf",
    quant: "Q4_K_M",
    size: 2.5 * GB,
    vision: false,
  },
  {
    path: "C:\\models\\HuggingFaceTB\\SmolLM2-1.7B-Instruct-GGUF\\SmolLM2-1.7B-Instruct-Q4_K_M.gguf",
    repo: "HuggingFaceTB/SmolLM2-1.7B-Instruct-GGUF",
    name: "SmolLM2-1.7B-Instruct-Q4_K_M.gguf",
    quant: "Q4_K_M",
    size: 1.06 * GB,
    vision: false,
  },
];

const downloads: Progress[] = [
  {
    id: "bartowski/gemma-3-12b-it-GGUF/gemma-3-12b-it-Q4_K_M.gguf",
    repo: "bartowski/gemma-3-12b-it-GGUF",
    name: "gemma-3-12b-it-Q4_K_M.gguf",
    done: 3.1 * GB,
    total: 8.15 * GB,
    speed: 14.2 * 2 ** 20,
    state: "running",
    error: null,
  },
];

const engine: EngineStatus = {
  state: "ready",
  model: library[0].path,
  port: 8080,
  api: true,
  key: "",
  error: null,
  caps: { reasoning: true, toggle: true, effort: true, vision: true, tools: true, n_ctx: 8192 },
  installed: { tag: "b12405", variant: "cpu" },
  progress: null,
};

const chat: Chat = {
  id: "demo",
  title: "Funzione per i numeri primi",
  created: Date.now() - 40 * 60_000,
  updated: Date.now(),
  messages: [
    { role: "user", content: "Scrivi una funzione Rust che dice se un numero è primo e spiegala in breve." },
    { role: "user", content: "Riassumi questo file.", files: [{ name: "appunti.md", text: "..." }] },
    {
      role: "assistant",
      reasoning:
        "L'utente vuole una funzione semplice. Uso la divisione per tentativi fino alla radice quadrata, saltando i pari. Devo gestire i casi n < 2 e n = 2.",
      content:
        "Ecco una versione compatta:\n\n```rust\nfn is_prime(n: u64) -> bool {\n    if n < 2 { return false; }\n    if n % 2 == 0 { return n == 2; }\n    let mut d = 3;\n    while d * d <= n {\n        if n % d == 0 { return false; }\n        d += 2;\n    }\n    true\n}\n```\n\n**Come funziona**\n\n- I numeri minori di `2` non sono primi.\n- I pari sono primi solo se valgono `2`.\n- Per gli altri basta provare i divisori dispari fino a √n.\n\n| Input | Risultato |\n|---|---|\n| 7 | `true` |\n| 9 | `false` |",
      stats: { prompt: 41, completion: 212, ms: 6840, tps: 34.6 },
    },
  ],
};

// ?empty = fresh install with no models, ?pick = models downloaded but none loaded
const mode = new URLSearchParams(location.search).has("empty") ? "empty" : new URLSearchParams(location.search).has("pick") ? "pick" : "";

function mockLanguage(): string {
  try {
    return localStorage.getItem("mock.language") ?? "auto";
  } catch {
    return "auto";
  }
}

export async function mock(cmd: string, args?: Record<string, unknown>): Promise<unknown> {
  await new Promise((r) => setTimeout(r, cmd.startsWith("hf_") ? 400 : 20));
  switch (cmd) {
    case "ram_free":
      return 5.4 * GB;
    case "web_search":
      return [{ title: "Esempio", url: "https://example.com", snippet: "Risultato di prova." }];
    case "web_fetch":
      return "Pagina di prova.";
    case "get_hardware":
      return hw;
    case "save_settings":
      // Only the language survives a reload, so switching it can be tried in the browser.
      localStorage.setItem("mock.language", (args?.settings as { language?: string })?.language ?? "auto");
      return null;
    case "get_settings":
      return { system_prompt: "", api_enabled: true, port: 8080, lan: false, api_key: "demo-key-not-real", ctx_auto: true, ctx_size: 8192, gpu_layers: -1, models_dir: "", engine_variant: "auto", last_model: "", logos: true, accent: "violet", language: mockLanguage(), params: null, filters: null };
    case "engine_status":
      return mode ? { ...engine, state: "stopped", model: null, caps: null } : engine;
    case "engine_logs":
      return "llama-server: model loaded\nserver is listening on http://127.0.0.1:8080";
    case "models_dirs":
      return ["C:\\Users\\you\\AppData\\Local\\app.llmlocal.desktop\\models", "C:\\Users\\you\\AppData\\Local\\app.llmlocal.desktop\\models"];
    case "config_path":
      return "C:\\Users\\you\\AppData\\Local\\app.llmlocal.desktop\\settings.json";
    case "reveal_config":
      return null;
    case "voice_status":
      return true;
    case "library_list":
      return mode === "empty" ? [] : library;
    case "downloads_list":
      return mode === "empty" ? [] : downloads;
    case "chats_list":
      return mode === "empty"
        ? []
        : [
            { id: "demo", title: chat.title, created: chat.created, updated: chat.updated },
            { id: "b", title: "Idee per il nome del progetto", created: Date.now() - 3 * 3_600_000, updated: Date.now() - 3 * 3_600_000 },
            { id: "c", title: "Riassunto del contratto di affitto", created: Date.now() - 26 * 3_600_000, updated: Date.now() - 26 * 3_600_000 },
            { id: "d", title: "Piano di allenamento settimanale", created: Date.now() - 4 * 86_400_000, updated: Date.now() - 4 * 86_400_000 },
            { id: "e", title: "Traduzione email in inglese", created: Date.now() - 12 * 86_400_000, updated: Date.now() - 12 * 86_400_000 },
            { id: "f", title: "Ricetta del ragù", created: Date.now() - 60 * 86_400_000, updated: Date.now() - 60 * 86_400_000 },
          ];
    case "chat_export":
      return true;
    case "chat_load":
      return { ...chat, id: args?.id };
    case "hf_search": {
      for (let percent = 10; percent < 100; percent += 10) {
        await new Promise((r) => setTimeout(r, 250));
        window.dispatchEvent(new CustomEvent("mock:search", { detail: { request: args?.request, percent } }));
      }
      // Three pages of 1000, so the infinite scroll can be tried.
      const page = Number(args?.cursor ?? 0);
      const items = Array.from({ length: 1000 }, (_, i) => {
        const n = page * 1000 + i;
        const base = models[n % models.length];
        if (n < models.length) return base;
        const name = `${base.name.replace(/-GGUF$/i, "")}-v${n}-GGUF`;
        return { ...base, id: `${base.author}/${name}`, name, params: (base.params ?? 1e9) * (1 + (n % 7) / 3) };
      });
      return {
        items: items.map((m) => ({ ...m, files: null, mmproj: null, recommended: null })),
        next: page < 2 ? String(page + 1) : null,
        total: page === 0 ? 125012 : null,
      };
    }
    case "hf_avatar":
      // One made-up logo, so both looks can be seen.
      return args?.name === "Qwen"
        ? "data:image/svg+xml,<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 34 34'><circle cx='17' cy='17' r='12' fill='%23615ced'/></svg>"
        : null;
    case "hf_details":
      return (
        models.find((m) => m.id === args?.id) ??
        model(String(args?.id), {
          sizes: [["Q4_K_M", 1 + (String(args?.id).length % 9) * 1.4], ["Q8_0", 14]],
          vision: String(args?.id).includes("gemma"),
        })
      );
    default:
      return null;
  }
}
