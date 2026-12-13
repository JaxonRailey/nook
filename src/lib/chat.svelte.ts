import { call } from "./api";
import { errText, t } from "./i18n";
import { app, toast } from "./state.svelte";
import { runTool, toolDefs } from "./tools";
import type { Chat, ChatMeta, Msg, Stats, ToolCall } from "./types";

function blank(): Chat {
  return { id: crypto.randomUUID(), title: "", created: Date.now(), updated: 0, messages: [] };
}

export const session = $state({ chat: blank(), busy: false });

/** Most request rounds one answer may take (each round can call tools). */
const MAX_ROUNDS = 6;

let controller: AbortController | null = null;

export function stop() {
  controller?.abort();
}

export function newChat() {
  stop();
  session.chat = blank();
  app.view = "chat";
}

export async function openChat(id: string) {
  app.view = "chat";
  if (id === session.chat.id) return;
  stop();
  try {
    session.chat = await call<Chat>("chat_load", { id });
  } catch (e) {
    toast(errText(e));
  }
}

export async function deleteChat(id: string) {
  if (id === session.chat.id) {
    stop();
    session.chat = blank();
  }
  await call("chat_delete", { id }).catch((e) => toast(errText(e)));
  app.chats = app.chats.filter((c) => c.id !== id);
}

export async function renameChat(id: string, title: string) {
  title = title.trim();
  if (!title) return;
  try {
    await call("chat_rename", { id, title });
    const meta = app.chats.find((c) => c.id === id);
    if (meta) meta.title = title;
    if (session.chat.id === id) session.chat.title = title;
  } catch (e) {
    toast(errText(e));
  }
}

export async function clearChats() {
  stop();
  session.chat = blank();
  await call("chats_clear").catch((e) => toast(errText(e)));
  app.chats = [];
}

/** Chat as Markdown: questions and answers in order; reasoning, tools and attachments are summarised. */
export function chatMarkdown(chat: Chat): string {
  const out = [`# ${chat.title || t("export_untitled")}`, "", new Date(chat.created || chat.updated).toLocaleString(), ""];
  for (const m of chat.messages) {
    out.push(`## ${m.role === "user" ? t("export_you") : t("export_assistant")}`, "");
    for (const f of m.files ?? []) out.push(`> ${t("export_file", { n: f.name })}`, "");
    if (m.images?.length) out.push(`> ${t("export_images", { n: m.images.length })}`, "");
    if (m.reasoning?.trim()) out.push("<details>", `<summary>${t("export_reasoning")}</summary>`, "", m.reasoning.trim(), "", "</details>", "");
    for (const c of m.tools ?? []) out.push(`> ${t("export_tool", { n: c.name })} \`${c.args}\``, "");
    if (m.content) out.push(m.content, "");
    if (m.error) out.push(`> ${m.error}`, "");
  }
  return out.join("\n");
}

/** Saves a chat to a file chosen by the user (Markdown or JSON). */
export async function exportChat(id: string) {
  try {
    const chat = id === session.chat.id ? $state.snapshot(session.chat) : await call<Chat>("chat_load", { id });
    const name = (chat.title || "chat").replace(/[\\/:*?"<>|\r\n]+/g, " ").trim().slice(0, 80) || "chat";
    const done = await call<boolean>("chat_export", {
      name: `${name}.md`,
      markdown: chatMarkdown(chat),
      json: JSON.stringify(chat, null, 2),
    });
    if (done) toast(t("export_done"));
  } catch (e) {
    toast(errText(e));
  }
}

async function persist(chat: Chat) {
  chat.updated = Date.now();
  try {
    await call("chat_save", { chat: $state.snapshot(chat) });
    app.chats = await call<ChatMeta[]>("chats_list");
  } catch (e) {
    toast(errText(e));
  }
}

export function send(text: string, images: string[], files: NonNullable<Msg["files"]>) {
  const chat = session.chat;
  text = text.trim();
  if (session.busy || (!text && !images.length && !files.length)) return;
  chat.messages.push({
    role: "user",
    content: text,
    images: images.length ? images : undefined,
    files: files.length ? files : undefined,
  });
  if (!chat.title) chat.title = text.slice(0, 60) || files[0]?.name || "…";
  void generate(chat);
}

/** Replaces the last answer with a new one. */
export function regenerate() {
  const chat = session.chat;
  if (session.busy || chat.messages.at(-1)?.role !== "assistant") return;
  chat.messages.pop();
  void generate(chat);
}

function toApi(m: Msg): unknown[] {
  // Attached files travel as text in front of the user's words.
  const attached = (m.files ?? []).map((f) => `[File: ${f.name}]
${f.text}
[End of file]

`).join("");
  const text = attached + m.content;
  if (m.role === "user" && m.images?.length) {
    return [
      {
        role: "user",
        content: [
          { type: "text", text },
          ...m.images.map((url) => ({ type: "image_url", image_url: { url } })),
        ],
      },
    ];
  }
  if (m.role === "assistant" && m.tools?.length) {
    // An answer that used tools is replayed as: the calls, their results, then the final text.
    return [
      {
        role: "assistant",
        content: "",
        tool_calls: m.tools.map((c) => ({ id: c.id, type: "function", function: { name: c.name, arguments: c.args } })),
      },
      ...m.tools.map((c) => ({ role: "tool", tool_call_id: c.id, content: c.result ?? "" })),
      { role: "assistant", content: m.content },
    ];
  }
  return [{ role: m.role, content: text }];
}

async function generate(chat: Chat) {
  const { settings, engine } = app;
  const p = settings.params;
  const caps = engine.caps;

  const messages: unknown[] = [];
  if (settings.system_prompt.trim()) messages.push({ role: "system", content: settings.system_prompt });
  for (const m of chat.messages) if (m.content || m.images?.length || m.files?.length) messages.push(...toApi(m));

  chat.messages.push({ role: "assistant", content: "", reasoning: "" });
  const msg = chat.messages[chat.messages.length - 1];

  const body: Record<string, unknown> = {
    messages,
    stream: true,
    stream_options: { include_usage: true },
    temperature: p.temperature,
    top_p: p.top_p,
    top_k: p.top_k,
    min_p: p.min_p,
    repeat_penalty: p.repeat_penalty,
  };
  if (p.max_tokens > 0) body.max_tokens = p.max_tokens;
  if (p.seed >= 0) body.seed = p.seed;
  const kwargs: Record<string, unknown> = {};
  if (caps?.toggle) kwargs.enable_thinking = p.reasoning;
  if (caps?.effort && (!caps.toggle || p.reasoning)) {
    kwargs.reasoning_effort = p.effort;
    body.reasoning_effort = p.effort;
  }
  if (Object.keys(kwargs).length) body.chat_template_kwargs = kwargs;
  const defs = caps?.tools ? toolDefs(p.tools, p.web) : [];
  if (defs.length) body.tools = defs;

  const mine = new AbortController();
  controller = mine;
  session.busy = true;

  // Deltas are applied once per frame so long answers do not re-render on every token.
  let content = "";
  let reasoning = "";
  let frame = 0;
  const flush = () => {
    frame = 0;
    if (content) msg.content += content;
    if (reasoning) msg.reasoning = (msg.reasoning ?? "") + reasoning;
    content = reasoning = "";
  };

  const started = performance.now();
  let firstToken = 0;
  let prompt: number | undefined;
  let completion = 0;
  let tps: number | undefined;

  try {
    const headers: Record<string, string> = { "Content-Type": "application/json" };
    if (engine.key) headers.Authorization = `Bearer ${engine.key}`;
    // One round = one request. When the model asks for tools, they run and the next round continues the answer.
    for (let round = 0; round < MAX_ROUNDS; round++) {
      const res = await fetch(`http://127.0.0.1:${engine.port}/v1/chat/completions`, {
        method: "POST",
        headers,
        body: JSON.stringify(body),
        signal: mine.signal,
      });
      if (!res.ok || !res.body) {
        const err = await res.json().catch(() => null);
        throw new Error(err?.error?.message ?? `HTTP ${res.status}`);
      }
      const reader = res.body.pipeThrough(new TextDecoderStream()).getReader();
      let buffer = "";
      let roundText = "";
      const calls: { id: string; name: string; args: string }[] = [];
      for (;;) {
        const { value, done } = await reader.read();
        if (done) break;
        buffer += value;
        let nl: number;
        while ((nl = buffer.indexOf("\n")) >= 0) {
          const line = buffer.slice(0, nl).trim();
          buffer = buffer.slice(nl + 1);
          if (!line.startsWith("data:")) continue;
          const data = line.slice(5).trim();
          if (data === "[DONE]") continue;
          const json = JSON.parse(data);
          if (json.error) throw new Error(json.error.message ?? "error");
          const delta = json.choices?.[0]?.delta;
          if (delta?.reasoning_content) reasoning += delta.reasoning_content;
          if (delta?.content) {
            content += delta.content;
            roundText += delta.content;
          }
          for (const tc of delta?.tool_calls ?? []) {
            const c = (calls[tc.index ?? 0] ??= { id: "", name: "", args: "" });
            if (tc.id) c.id = tc.id;
            if (tc.function?.name) c.name += tc.function.name;
            if (tc.function?.arguments) c.args += tc.function.arguments;
          }
          if ((delta?.content || delta?.reasoning_content) && !firstToken) firstToken = performance.now();
          if (json.usage) {
            prompt = json.usage.prompt_tokens ?? prompt;
            completion += json.usage.completion_tokens ?? 0;
          } else if (json.timings) {
            prompt = json.timings.prompt_n ?? prompt;
          }
          if (json.timings?.predicted_per_second) tps = json.timings.predicted_per_second;
          if (!frame) frame = requestAnimationFrame(flush);
        }
      }
      const pending = calls.filter((c) => c?.name);
      if (!pending.length) break;

      cancelAnimationFrame(frame);
      flush();
      const made: ToolCall[] = pending.map((c, i) => ({ id: c.id || `call_${round}_${i}`, name: c.name, args: c.args || "{}" }));
      msg.tools = [...(msg.tools ?? []), ...made];
      const live = msg.tools.slice(-made.length);
      messages.push({
        role: "assistant",
        content: roundText,
        tool_calls: made.map((c) => ({ id: c.id, type: "function", function: { name: c.name, arguments: c.args } })),
      });
      for (const [i, call] of made.entries()) {
        let args: Record<string, unknown> = {};
        try {
          args = JSON.parse(call.args);
        } catch {
          /* the tool answers with an error the model can read */
        }
        live[i].result = await runTool(call.name, args);
        messages.push({ role: "tool", tool_call_id: call.id, content: live[i].result });
        if (mine.signal.aborted) throw new DOMException("aborted", "AbortError");
      }
      if (msg.content) msg.content += "\n\n";
    }
  } catch (e) {
    if (!mine.signal.aborted) msg.error = e instanceof Error ? e.message : String(e);
  } finally {
    cancelAnimationFrame(frame);
    flush();
    msg.content = msg.content.trimEnd();
    const ms = performance.now() - started;
    const stats: Stats = { ms, prompt, completion: completion || undefined };
    if (tps) stats.tps = tps;
    else if (completion && firstToken) stats.tps = completion / Math.max(0.001, (started + ms - firstToken) / 1000);
    msg.stats = stats;
    if (controller === mine) {
      controller = null;
      session.busy = false;
    }
    if (!msg.content && !msg.reasoning && !msg.tools?.length && !msg.error) chat.messages.pop();
    void persist(chat);
  }
}
