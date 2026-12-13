<script lang="ts">
  import { regenerate, send, session, stop } from "../lib/chat.svelte";
  import Avatar from "../lib/Avatar.svelte";
  import { bytes, dateTime, int } from "../lib/format";
  import Icon from "../lib/Icon.svelte";
  import Ring from "../lib/Ring.svelte";
  import { t, type Key } from "../lib/i18n";
  import { makerOf } from "../lib/maker";
  import { app, DEFAULT_PARAMS, loadModel, saveSettings, showModels, toast } from "../lib/state.svelte";
  import type { Msg, Params } from "../lib/types";
  import { toggleDictation, voice } from "../lib/voice.svelte";
  import Message from "./Message.svelte";
  import Starters from "./Starters.svelte";

  type NumericParam = "temperature" | "top_p" | "top_k" | "min_p" | "repeat_penalty";
  const SLIDERS: { key: NumericParam; label: Key; min: number; max: number; step: number }[] = [
    { key: "temperature", label: "p_temperature", min: 0, max: 2, step: 0.05 },
    { key: "top_p", label: "p_top_p", min: 0, max: 1, step: 0.01 },
    { key: "top_k", label: "p_top_k", min: 0, max: 200, step: 1 },
    { key: "min_p", label: "p_min_p", min: 0, max: 0.5, step: 0.01 },
    { key: "repeat_penalty", label: "p_repeat_penalty", min: 0.8, max: 1.5, step: 0.01 },
  ];
  const MAX_TEXT_FILE = 512 * 1024;

  let input = $state("");
  let images = $state<string[]>([]);
  let files = $state<NonNullable<Msg["files"]>>([]);
  let showParams = $state(false);
  let showEffort = $state(false);
  let effortRoot = $state<HTMLElement>();
  let scroller = $state<HTMLElement>();
  // Follow the answer while it streams, unless the user scrolled up to read.
  let follow = true;

  const chat = $derived(session.chat);
  const params = $derived(app.settings.params);
  const engine = $derived(app.engine);
  const caps = $derived(engine.caps);
  const EFFORTS: Params["effort"][] = ["low", "medium", "high"];
  const canTools = $derived(engine.state === "ready" && !!caps?.tools);
  const toolsOn = $derived(canTools && params.tools);
  const webOn = $derived(canTools && params.web);
  const reasoningSupported = $derived(!!(caps?.toggle || caps?.effort));
  const canToggle = $derived(engine.state === "ready" && !!caps?.toggle);
  const reasoningOn = $derived(reasoningSupported && (caps?.toggle ? params.reasoning : true));
  const ready = $derived(engine.state === "ready");
  const last = $derived(chat.messages.at(-1));
  const hasInput = $derived(!!input.trim() || images.length > 0 || files.length > 0);
  const contextUsed = $derived.by(() => {
    for (let i = chat.messages.length - 1; i >= 0; i--) {
      const s = chat.messages[i].stats;
      if (s?.prompt != null) return s.prompt + (s.completion ?? 0);
    }
    return 0;
  });
  const contextPct = $derived(caps?.n_ctx ? Math.min(100, Math.round((contextUsed / caps.n_ctx) * 100)) : 0);

  $effect(() => {
    void [chat.id, chat.messages.length, last?.content, last?.reasoning];
    if (follow && scroller) scroller.scrollTop = scroller.scrollHeight;
  });

  function onScroll() {
    if (scroller) follow = scroller.scrollHeight - scroller.scrollTop - scroller.clientHeight < 60;
  }

  function submit() {
    if (!ready || session.busy || !hasInput) return;
    follow = true;
    send(input, images, files);
    input = "";
    images = [];
    files = [];
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === "Enter" && !e.shiftKey && !e.isComposing) {
      e.preventDefault();
      submit();
    }
  }

  // Images go to vision models as pictures; anything else must be readable as text.
  async function attach(e: Event) {
    const el = e.currentTarget as HTMLInputElement;
    for (const file of el.files ?? []) {
      if (file.type.startsWith("image/")) {
        if (!caps?.vision) {
          toast(t("image_unsupported"));
          continue;
        }
        const reader = new FileReader();
        reader.onload = () => images.push(reader.result as string);
        reader.readAsDataURL(file);
      } else if (file.size > MAX_TEXT_FILE) {
        toast(t("file_too_big", { n: file.name }));
      } else {
        const text = await file.text();
        if (text.includes("\u0000")) toast(t("file_unsupported", { n: file.name }));
        else files.push({ name: file.name, text });
      }
    }
    el.value = "";
  }

  // Clicks inside rendered markdown: copy buttons of code blocks, and links (which must not navigate the app away).
  function onMessagesClick(e: MouseEvent) {
    const el = e.target as HTMLElement;
    const copy = el.closest<HTMLElement>("[data-copy]");
    if (copy) {
      void navigator.clipboard.writeText(copy.closest(".codeblock")?.querySelector("code")?.textContent ?? "");
      copy.textContent = t("copied");
      setTimeout(() => (copy.textContent = t("copy")), 1200);
      return;
    }
    const link = el.closest("a");
    if (link) {
      e.preventDefault();
      void navigator.clipboard.writeText(link.href);
      toast(t("link_copied"));
    }
  }

  function dictate() {
    void toggleDictation((text) => (input = input.trim() ? `${input.trimEnd()} ${text}` : text));
  }

  function setParam<K extends keyof Params>(key: K, value: Params[K]) {
    app.settings.params[key] = value;
    saveSettings();
  }

  function resetParams() {
    Object.assign(app.settings.params, DEFAULT_PARAMS, { reasoning: params.reasoning, effort: params.effort });
    saveSettings();
  }
</script>

<svelte:window
  onkeydown={(e) => e.key === "Escape" && ((showParams = false), (showEffort = false))}
  onclick={(e) => showEffort && effortRoot && !effortRoot.contains(e.target as Node) && (showEffort = false)}
/>

<div class="chat">
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="scroll" bind:this={scroller} onscroll={onScroll} onclick={onMessagesClick}>
    {#if chat.messages.length}
      <div class="thread">
        <div class="created">{t("created_at", { n: dateTime(chat.created || chat.updated) })}</div>
        {#each chat.messages as msg, i (i)}
          {@const isLast = i === chat.messages.length - 1}
          <Message
            {msg}
            streaming={session.busy && isLast && msg.role === "assistant"}
            onregenerate={isLast && msg.role === "assistant" && ready ? regenerate : undefined}
          />
        {/each}
      </div>
    {:else if !app.library.length}
      <Starters />
    {:else if ready}
      <div class="hero fade-in">
        <span class="glyph"><Icon name="spark" size={26} /></span>
        <h1>{t("chat_empty_title")}</h1>
        <p class="muted">{t("chat_empty_sub")}</p>
      </div>
    {:else if engine.state === "loading" || engine.state === "installing"}
      <div class="hero fade-in">
        {#if engine.progress?.[1]}
          <Ring value={(engine.progress[0] / engine.progress[1]) * 100} size={76} stroke={6} label />
        {:else}
          <span class="spinner big"></span>
        {/if}
        <h2>{t(engine.state === "loading" ? "eng_loading" : "eng_installing")}</h2>
        {#if engine.progress?.[1]}
          <p class="muted small">
            {bytes(engine.progress[0])} / {bytes(engine.progress[1])}
          </p>
        {/if}
      </div>
    {:else}
      <div class="hero fade-in">
        <span class="glyph"><Icon name="layers" size={26} /></span>
        <h1>{t("pick_title")}</h1>
        <p class="muted">{t("pick_sub")}</p>
        <div class="choices">
          {#each app.library.slice(0, 4) as m (m.path)}
            {@const maker = app.settings.logos ? makerOf(m.repo) : undefined}
            <button class="card choice" onclick={() => loadModel(m.path)}>
              <Avatar name={maker ?? (m.repo || m.name)} pending={!maker} />
              <span class="grow">
                <span class="name ellipsis">{m.name.replace(/\.gguf$/i, "")}</span>
                <span class="small muted">{bytes(m.size)}{m.quant ? ` · ${m.quant}` : ""}</span>
              </span>
              <span class="go"><Icon name="play" size={13} /></span>
            </button>
          {/each}
        </div>
        <button class="btn browse" onclick={() => showModels("discover")}>
          <Icon name="search" size={15} />{t("chat_browse")}
        </button>
        {#if engine.state === "error" && engine.error}
          <p class="failure small selectable">{engine.error.split("\n").pop()}</p>
        {/if}
      </div>
    {/if}
  </div>

  <div class="dock">
    <div class="composer" class:off={!ready}>
      {#if images.length || files.length}
        <div class="attachments">
          {#each images as src, i}
            <div class="thumb">
              <img {src} alt="" />
              <button aria-label={t("delete")} onclick={() => images.splice(i, 1)}><Icon name="x" size={11} /></button>
            </div>
          {/each}
          {#each files as file, i}
            <div class="filechip">
              <Icon name="file" size={14} />
              <span class="ellipsis">{file.name}</span>
              <button aria-label={t("delete")} onclick={() => files.splice(i, 1)}><Icon name="x" size={12} /></button>
            </div>
          {/each}
        </div>
      {/if}
      <textarea
        bind:value={input}
        rows="1"
        placeholder={t(ready ? "chat_placeholder" : "chat_placeholder_off")}
        disabled={!ready}
        onkeydown={onKey}
      ></textarea>
      <div class="row tools">
        <label class="icon-btn" class:disabled={!ready} title={t("attach_file")}>
          <Icon name="clip" size={17} />
          <input type="file" multiple hidden disabled={!ready} onchange={attach} />
        </label>
        <button
          class="icon-btn tog"
          class:on={reasoningOn}
          aria-pressed={reasoningOn}
          aria-label={t("reasoning")}
          disabled={!canToggle}
          title={t(!reasoningSupported ? "reasoning_unsupported" : !caps?.toggle ? "reasoning_always" : params.reasoning ? "reasoning_on" : "reasoning_off")}
          onclick={() => setParam("reasoning", !params.reasoning)}
        >
          <Icon name="bulb" size={17} />
        </button>
        <button
          class="icon-btn tog"
          class:on={toolsOn}
          aria-pressed={toolsOn}
          aria-label={t("f_tools")}
          disabled={!canTools}
          title={t(!canTools ? "tools_unsupported" : params.tools ? "tools_on" : "tools_off")}
          onclick={() => setParam("tools", !params.tools)}
        >
          <Icon name="wrench" size={17} />
        </button>
        <button
          class="icon-btn tog"
          class:on={webOn}
          aria-pressed={webOn}
          aria-label={t("web_search")}
          disabled={!canTools}
          title={t(!canTools ? "tools_unsupported" : params.web ? "web_on" : "web_off")}
          onclick={() => setParam("web", !params.web)}
        >
          <Icon name="globe" size={17} />
        </button>
        <span class="grow voice-status small muted ellipsis" role="status">
          {#if voice.state === "installing"}
            {t("voice_installing")} {Math.round(voice.progress * 100)}%
          {:else if voice.state === "recording"}
            <span class="live"></span>{t("voice_recording")}
            {Math.floor(voice.seconds / 60)}:{String(voice.seconds % 60).padStart(2, "0")}
          {:else if voice.state === "transcribing"}
            {t("voice_transcribing")}
          {/if}
        </span>
        {#if caps?.effort && reasoningOn}
          <div class="effort" bind:this={effortRoot}>
            <button
              class="effort-btn"
              aria-haspopup="dialog"
              aria-expanded={showEffort}
              title={t("effort")}
              onclick={() => (showEffort = !showEffort)}
            >
              {t(`effort_${params.effort}`)}
              <span class="chev" class:open={showEffort}><Icon name="chevron" size={14} /></span>
            </button>
            {#if showEffort}
              <div class="effort-pop card fade-in" role="dialog" aria-label={t("effort")}>
                <div class="ends"><span>{t("effort_faster")}</span><span>{t("effort_smarter")}</span></div>
                <div class="steps">
                  <input
                    class="fill"
                    type="range"
                    min="0"
                    max="2"
                    step="1"
                    aria-label={t("effort")}
                    aria-valuetext={t(`effort_${params.effort}`)}
                    value={EFFORTS.indexOf(params.effort)}
                    style="--p:{(EFFORTS.indexOf(params.effort) / 2) * 100}%"
                    oninput={(e) => setParam("effort", EFFORTS[+e.currentTarget.value])}
                  />
                  <span class="dots" aria-hidden="true"><i></i><i></i><i></i></span>
                </div>
              </div>
            {/if}
          </div>
        {/if}
        <button
          class="icon-btn tog"
          aria-haspopup="dialog"
          aria-label={t("params")}
          title={t("params")}
          onclick={() => (showParams = true)}
        >
          <Icon name="sliders" size={17} />
        </button>
        {#if ready && caps?.n_ctx}
          <span
            class="ring"
            style="--p:{contextPct}"
            title="{t('context_used')}: {int(contextUsed)} / {int(caps.n_ctx)} token ({contextPct}%)"
          ></span>
        {/if}
        <button
          class="icon-btn mic"
          class:rec={voice.state === "recording"}
          title={t(voice.state === "recording" ? "voice_stop" : "voice_start")}
          aria-label={t(voice.state === "recording" ? "voice_stop" : "voice_start")}
          aria-pressed={voice.state === "recording"}
          disabled={!ready || voice.state === "installing" || voice.state === "transcribing"}
          onclick={dictate}
        >
          {#if voice.state === "installing" || voice.state === "transcribing"}
            <span class="spinner"></span>
          {:else if voice.state === "recording"}
            <Icon name="stop" size={15} />
          {:else}
            <Icon name="mic" size={17} />
          {/if}
        </button>
        {#if session.busy}
          <button class="send" title={t("stop")} aria-label={t("stop")} onclick={stop}><Icon name="stop" /></button>
        {:else}
          <button class="send" title={t("send")} aria-label={t("send")} disabled={!ready || !hasInput} onclick={submit}>
            <Icon name="up" size={17} />
          </button>
        {/if}
      </div>
    </div>
  </div>
</div>

{#if showParams}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="backdrop" onclick={() => (showParams = false)}></div>
  <div class="drawer" role="dialog" aria-label={t("params_title")}>
    <div class="drawer-head">
      <h2 class="grow">{t("params_title")}</h2>
      <button class="icon-btn" aria-label={t("close")} onclick={() => (showParams = false)}><Icon name="x" /></button>
    </div>
    <div class="drawer-body params">
      {#each SLIDERS as s (s.key)}
        <label class="param">
          <span class="row">
            <span class="pname grow">{t(s.label)}</span>
            <output>{params[s.key]}</output>
          </span>
          <input
            class="fill"
            type="range"
            min={s.min}
            max={s.max}
            step={s.step}
            value={params[s.key]}
            style="--p:{((params[s.key] - s.min) / (s.max - s.min)) * 100}%"
            oninput={(e) => setParam(s.key, +e.currentTarget.value)}
          />
          <span class="small muted">{t(`p_${s.key}_sub` as Key)}</span>
        </label>
      {/each}
      <div class="pair">
        <label class="param">
          <span class="pname">{t("max_tokens")}</span>
          <input
            class="input"
            type="number"
            min="0"
            step="64"
            value={params.max_tokens}
            onchange={(e) => setParam("max_tokens", Math.max(0, Math.round(+e.currentTarget.value || 0)))}
          />
          <span class="small muted">{t("max_tokens_sub")}</span>
        </label>
        <label class="param">
          <span class="pname">{t("seed")}</span>
          <input
            class="input"
            type="number"
            min="-1"
            value={params.seed}
            onchange={(e) => setParam("seed", Math.max(-1, Math.round(+e.currentTarget.value || 0)))}
          />
          <span class="small muted">{t("seed_sub")}</span>
        </label>
      </div>
      <button class="btn" onclick={resetParams}><Icon name="refresh" size={14} />{t("restore_defaults")}</button>
    </div>
  </div>
{/if}

<style>
  .tog:disabled {
    opacity: 0.25;
    cursor: not-allowed;
  }

  .tog.on {
    color: var(--accent);
    background: color-mix(in srgb, var(--accent) 13%, transparent);
  }

  .effort {
    position: relative;
  }

  .effort-btn {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    height: 30px;
    padding: 0 8px;
    border-radius: 8px;
    font-size: 13px;
    color: var(--text-2);
  }

  .effort-btn:hover,
  .effort-btn[aria-expanded="true"] {
    color: var(--text);
    background: var(--surface-2);
  }

  .effort-btn .chev {
    display: inline-flex;
    transition: transform 0.15s;
  }

  .effort-btn .chev.open {
    transform: rotate(180deg);
  }

  .effort-pop {
    position: absolute;
    bottom: calc(100% + 8px);
    right: 0;
    z-index: 20;
    width: 260px;
    padding: 12px 14px 14px;
  }

  .ends {
    display: flex;
    justify-content: space-between;
    margin-bottom: 8px;
    font-size: 12.5px;
    color: var(--text-2);
  }

  .steps {
    position: relative;
    height: 28px;
  }

  .steps input {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 28px;
    margin: 0;
    border-radius: 8px;
    background: linear-gradient(to right, var(--accent) var(--p), var(--surface-3) var(--p));
  }

  .steps input::-webkit-slider-thumb {
    width: 22px;
    height: 22px;
    border-radius: 50%;
    border: 0;
    background: #fff;
    box-shadow: 0 1px 3px rgb(0 0 0 / 0.3);
  }

  .dots {
    position: absolute;
    inset: 0 11px;
    display: flex;
    justify-content: space-between;
    align-items: center;
    pointer-events: none;
  }

  .dots i {
    width: 4px;
    height: 4px;
    border-radius: 50%;
    background: rgb(255 255 255 / 0.55);
  }

  .chat {
    display: flex;
    flex-direction: column;
    height: 100%;
  }

  .scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 20px 24px 12px;
  }

  .thread {
    display: flex;
    flex-direction: column;
    gap: 22px;
    max-width: 760px;
    margin: 0 auto;
  }

  .created {
    align-self: center;
    font-size: 11.5px;
    color: var(--text-3);
    font-variant-numeric: tabular-nums;
  }

  .hero {
    display: grid;
    justify-items: center;
    align-content: center;
    gap: 10px;
    min-height: 100%;
    padding: 24px;
    text-align: center;
  }

  .hero .glyph {
    display: grid;
    place-items: center;
    width: 56px;
    height: 56px;
    border-radius: 18px;
    margin-bottom: 6px;
    color: var(--accent);
    background: color-mix(in srgb, var(--accent) 12%, transparent);
  }

  .spinner.big {
    width: 28px;
    height: 28px;
    border-width: 3px;
    color: var(--accent);
    margin-bottom: 8px;
  }

  .browse {
    margin-top: 14px;
  }

  .choices {
    display: grid;
    gap: 8px;
    width: min(420px, 100%);
    margin-top: 16px;
    text-align: left;
  }

  .choice {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 11px 12px;
    text-align: left;
    transition: border-color 0.12s, box-shadow 0.12s;
  }

  .choice:hover {
    border-color: var(--accent);
    box-shadow: var(--shadow);
  }

  .choice .grow {
    display: grid;
    min-width: 0;
  }

  .choice .name {
    font-weight: 600;
  }

  .go {
    display: grid;
    place-items: center;
    width: 30px;
    height: 30px;
    border-radius: 50%;
    color: var(--on-accent);
    background: var(--accent);
  }

  .failure {
    max-width: 520px;
    margin-top: 8px;
    padding: 8px 12px;
    border-radius: 10px;
    color: var(--no);
    background: color-mix(in srgb, var(--no) 10%, transparent);
    overflow-wrap: anywhere;
  }

  .dock {
    max-width: 808px;
    width: 100%;
    margin: 0 auto;
    padding: 0 24px 20px;
  }

  .composer {
    border: 1px solid var(--border-strong);
    border-radius: 20px;
    background: var(--surface);
    box-shadow: var(--shadow);
    padding: 6px 8px 8px;
    transition: border-color 0.12s, box-shadow 0.12s;
  }

  .composer:focus-within {
    border-color: var(--accent);
    box-shadow: var(--shadow), 0 0 0 3px color-mix(in srgb, var(--accent) 16%, transparent);
  }

  .composer.off {
    background: var(--surface-2);
    box-shadow: none;
  }

  textarea {
    display: block;
    width: 100%;
    max-height: 200px;
    padding: 8px 8px 10px;
    border: 0;
    outline: 0;
    resize: none;
    background: none;
    line-height: 1.5;
    field-sizing: content;
    user-select: text;
  }

  textarea::placeholder {
    color: var(--text-3);
  }

  .tools {
    gap: 6px;
  }

  label.icon-btn {
    cursor: pointer;
  }

  label.disabled {
    opacity: 0.45;
    cursor: default;
  }

  .voice-status {
    text-align: right;
    padding: 0 4px;
  }

  .live {
    display: inline-block;
    width: 7px;
    height: 7px;
    margin-right: 6px;
    border-radius: 50%;
    background: var(--no);
    animation: pulse 1s ease-in-out infinite;
  }

  .mic {
    width: 34px;
    height: 34px;
    border-radius: 50%;
  }

  .mic.rec {
    color: #fff;
    background: var(--no);
  }

  .mic.rec:hover {
    background: var(--no) !important;
    color: #fff !important;
  }

  .ring {
    width: 20px;
    height: 20px;
    margin-right: 6px;
    border-radius: 50%;
    background: conic-gradient(var(--accent) calc(var(--p) * 1%), var(--surface-3) 0);
    mask: radial-gradient(circle, transparent 6px, #000 6.5px);
  }

  .send {
    display: grid;
    place-items: center;
    width: 34px;
    height: 34px;
    border-radius: 50%;
    background: var(--accent);
    color: var(--on-accent);
    transition: background 0.12s, transform 0.06s;
  }

  .send:hover:not(:disabled) {
    background: var(--accent-hover);
  }

  .send:active:not(:disabled) {
    transform: scale(0.94);
  }

  .send:disabled {
    background: var(--surface-3);
    color: var(--text-3);
    opacity: 1;
  }

  .attachments {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    padding: 6px 6px 0;
  }

  .thumb {
    position: relative;
  }

  .thumb img {
    display: block;
    width: 56px;
    height: 56px;
    object-fit: cover;
    border-radius: 10px;
    border: 1px solid var(--border);
  }

  .thumb button {
    position: absolute;
    top: -5px;
    right: -5px;
    display: grid;
    place-items: center;
    width: 18px;
    height: 18px;
    border-radius: 50%;
    background: var(--text);
    color: var(--surface);
  }

  .filechip {
    display: flex;
    align-items: center;
    gap: 7px;
    max-width: 240px;
    height: 32px;
    padding: 0 6px 0 10px;
    border-radius: 9px;
    font-size: 12.5px;
    font-weight: 500;
    background: var(--surface-2);
    border: 1px solid var(--border);
  }

  .filechip button {
    display: grid;
    place-items: center;
    width: 20px;
    height: 20px;
    border-radius: 6px;
    color: var(--text-3);
  }

  .filechip button:hover {
    background: var(--surface-3);
    color: var(--text);
  }

  /* ---- parameters off-canvas ---- */
  .params {
    display: grid;
    align-content: start;
    gap: 22px;
  }

  .param {
    display: grid;
    gap: 8px;
  }

  .pname {
    font-weight: 600;
  }

  .param output {
    min-width: 44px;
    padding: 1px 8px;
    border-radius: 6px;
    text-align: center;
    font-size: 12.5px;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    color: var(--accent);
    background: color-mix(in srgb, var(--accent) 11%, transparent);
  }

  .pair {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 14px;
  }

  .params .btn {
    justify-self: start;
  }
</style>
