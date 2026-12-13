<script lang="ts">
  import { getVersion } from "@tauri-apps/api/app";
  import { onMount } from "svelte";
  import { ACCENTS } from "../lib/accents";
  import { APP_NAME, call, inTauri } from "../lib/api";
  import { clearChats } from "../lib/chat.svelte";
  import { bytes } from "../lib/format";
  import Code from "../lib/Code.svelte";
  import Icon, { type IconName } from "../lib/Icon.svelte";
  import { errText, t, type Key } from "../lib/i18n";
  import { app, changeLanguage, loadModel, saveSettings, toast } from "../lib/state.svelte";
  import { checkUpdate, upd } from "../lib/update.svelte";

  // "all" is the first item: it carries the page title and shows every section.
  const TABS: { id: string; icon: IconName; label: Key }[] = [
    { id: "all", icon: "settings", label: "settings_title" },
    { id: "look", icon: "eye", label: "s_tab_look" },
    { id: "assistant", icon: "chat", label: "s_tab_assistant" },
    { id: "server", icon: "server", label: "s_tab_server" },
    { id: "engine", icon: "cpu", label: "s_tab_engine" },
    { id: "storage", icon: "folder", label: "s_tab_storage" },
    { id: "pc", icon: "monitor", label: "s_tab_pc" },
    { id: "updates", icon: "refresh", label: "s_tab_updates" },
  ];
  let tab = $state("all");

  function onTabKey(e: KeyboardEvent) {
    const step = e.key === "ArrowRight" ? 1 : e.key === "ArrowLeft" ? -1 : 0;
    if (!step) return;
    e.preventDefault();
    const i = (TABS.findIndex((x) => x.id === tab) + step + TABS.length) % TABS.length;
    tab = TABS[i].id;
    (e.currentTarget as HTMLElement).querySelectorAll<HTMLElement>('[role="tab"]')[i]?.focus();
  }

  let version = $state("");
  let logs = $state<string | null>(null);
  let copied = $state("");
  let confirmClear = $state(false);
  /** [folder in use, default folder] */
  let dirs = $state<[string, string]>(["", ""]);

  async function loadConfigPath() {
    configPath = await call<string>("config_path");
  }

  async function loadDirs() {
    dirs = await call<[string, string]>("models_dirs");
  }

  let dirTimer: ReturnType<typeof setTimeout>;
  function setModelsDir() {
    saveSettings();
    // The backend resolves the folder once the setting is stored.
    clearTimeout(dirTimer);
    dirTimer = setTimeout(loadDirs, 500);
  }

  const s = $derived(app.settings);
  const engine = $derived(app.engine);
  const base = $derived(`http://localhost:${s.port}/v1`);
  const curl = $derived(
    `curl ${base}/chat/completions -H "Content-Type: application/json"` +
      (s.api_key.trim() ? ` -H "Authorization: Bearer ${s.api_key.trim()}"` : "") +
      ` -d "{\\"messages\\":[{\\"role\\":\\"user\\",\\"content\\":\\"Hello\\"}]}"`,
  );
  const key = $derived(s.api_key.trim());
  const SNIPS = [
    { id: "bash", label: "cURL" },
    { id: "js", label: "JavaScript" },
    { id: "python", label: "Python" },
  ] as const;
  let snip = $state<(typeof SNIPS)[number]["id"]>("bash");
  const snippets = $derived({
    bash: curl,
    js:
      `const res = await fetch("${base}/chat/completions", {
` +
      `  method: "POST",
` +
      `  headers: {
` +
      `    "Content-Type": "application/json",
` +
      (key ? `    "Authorization": "Bearer ${key}",
` : "") +
      `  },
` +
      `  body: JSON.stringify({
` +
      `    messages: [{ role: "user", content: "Hello" }],
` +
      `  }),
` +
      `});
` +
      `const data = await res.json();
` +
      `console.log(data.choices[0].message.content);`,
    python:
      `import requests

` +
      `res = requests.post(
` +
      `    "${base}/chat/completions",
` +
      (key ? `    headers={"Authorization": "Bearer ${key}"},
` : "") +
      `    json={"messages": [{"role": "user", "content": "Hello"}]},
` +
      `)
` +
      `print(res.json()["choices"][0]["message"]["content"])`,
  });
  let configPath = $state("");
  const installing = $derived(engine.state === "installing");

  onMount(async () => {
    void loadDirs();
    void loadConfigPath();
    version = inTauri ? await getVersion() : "dev";
  });

  function copy(text: string) {
    void navigator.clipboard.writeText(text);
    copied = text;
    setTimeout(() => (copied = ""), 1200);
  }

  /** The API never runs without a key: an emptied field gets a fresh random one. */
  function newKeyIfEmpty() {
    if (app.settings.api_key.trim()) return;
    const bytes = crypto.getRandomValues(new Uint8Array(24));
    app.settings.api_key = Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join("");
    saveSettings();
  }

  function setPort(value: string) {
    const n = Math.round(+value);
    app.settings.port = n >= 1024 && n <= 65535 ? n : 8080;
    saveSettings();
  }

  function setNumber(key: "ctx_size" | "gpu_layers", value: string, min: number) {
    app.settings[key] = Math.max(min, Math.round(+value || 0));
    saveSettings();
  }

  async function installEngine() {
    try {
      await call("engine_install");
    } catch (e) {
      toast(errText(e));
    }
  }

  async function toggleLogs() {
    logs = logs === null ? await call<string>("engine_logs") : null;
  }

  function clearHistory() {
    if (!confirmClear) {
      confirmClear = true;
      setTimeout(() => (confirmClear = false), 3500);
      return;
    }
    confirmClear = false;
    void clearChats();
  }
</script>

{#snippet head(icon: IconName, title: string, sub: string)}
  <div class="head">
    <span class="ico"><Icon name={icon} size={17} /></span>
    <div>
      <h2>{title}</h2>
      {#if sub}<p class="muted small">{sub}</p>{/if}
    </div>
  </div>
{/snippet}

<div class="settings">
  <div class="tabs" role="tablist" tabindex="-1" onkeydown={onTabKey}>
    {#each TABS as x (x.id)}
      <button
        role="tab"
        class:on={tab === x.id}
        class:all={x.id === "all"}
        aria-selected={tab === x.id}
        tabindex={tab === x.id ? 0 : -1}
        title={t(x.label)}
        aria-label={t(x.label)}
        onclick={() => (tab = x.id)}
      >
        <Icon name={x.icon} size={18} />
        <span class="label">{t(x.label)}</span>
      </button>
    {/each}
  </div>

  <div class="page">
  <div class="page-inner">
    {#if tab === "all" || tab === "look"}
    <section>
      {@render head("eye", t("s_tab_look"), "")}
      <div class="group">
        <label class="line">
          <span class="grow">
            <span class="strong">{t("s_language")}</span>
            <span class="small muted">{t("s_language_sub")}</span>
          </span>
          <select class="select mid" bind:value={app.settings.language} onchange={changeLanguage}>
            <option value="auto">{t("lang_auto")}</option>
            <option value="it">Italiano</option>
            <option value="en">English</option>
          </select>
        </label>
        <div class="accent-block">
          <span class="strong">{t("s_accent")}</span>
          <div class="swatches" role="radiogroup" aria-label={t("s_accent")}>
            {#each ACCENTS as name (name)}
              <button
                role="radio"
                data-accent={name}
                aria-checked={s.accent === name}
                onclick={() => ((app.settings.accent = name), saveSettings())}
              >
                <span class="dot">{#if s.accent === name}<Icon name="check" size={16} />{/if}</span>
                <span class="label">{t(`accent_${name}`)}</span>
              </button>
            {/each}
          </div>
        </div>
        <label class="line">
          <span class="grow">
            <span class="strong">{t("s_logos")}</span>
            <span class="small muted">{t("s_logos_sub")}</span>
          </span>
          <input class="switch" type="checkbox" bind:checked={app.settings.logos} onchange={saveSettings} />
        </label>
      </div>
    </section>

    {/if}

    {#if tab === "all" || tab === "assistant"}
    <section>
      {@render head("chat", t("s_prompt"), t("s_prompt_sub"))}
      <textarea
        class="textarea"
        rows="12"
        placeholder={t("s_prompt_ph")}
        bind:value={app.settings.system_prompt}
        oninput={saveSettings}
      ></textarea>
    </section>

    {/if}

    {#if tab === "all" || tab === "server"}
    <section>
      {@render head("server", t("s_server"), t("s_server_sub"))}
      <div class="group">
        <label class="line">
          <span class="grow">
            <span class="strong">{t("s_api")}</span>
            <span class="small muted">{t("s_api_sub")}</span>
          </span>
          <input class="switch" type="checkbox" bind:checked={app.settings.api_enabled} onchange={saveSettings} />
        </label>
        <label class="line" class:off={!s.api_enabled}>
          <span class="grow">
            <span class="strong">{t("s_lan")}</span>
            <span class="small muted">{t("s_lan_sub")}</span>
          </span>
          <input class="switch" type="checkbox" disabled={!s.api_enabled} bind:checked={app.settings.lan} onchange={saveSettings} />
        </label>
        <div class="line" class:off={!s.api_enabled}>
          <span class="grow"><span class="strong">{t("s_port")}</span></span>
          <input
            class="input narrow"
            type="number"
            min="1024"
            max="65535"
            disabled={!s.api_enabled}
            value={s.port}
            onchange={(e) => setPort(e.currentTarget.value)}
          />
        </div>
        <div class="line" class:off={!s.api_enabled}>
          <span class="grow"><span class="strong">{t("s_key")}</span></span>
          <input
            class="input mid"
            type="text"
            spellcheck="false"
            autocomplete="off"
            disabled={!s.api_enabled}
            placeholder={t("s_key_ph")}
            bind:value={app.settings.api_key}
            oninput={saveSettings}
            onchange={newKeyIfEmpty}
          />
        </div>
        <div class="line code" class:off={!s.api_enabled}>
          <span class="faint small label">{t("s_endpoint")}</span>
          <code class="grow selectable">{base}</code>
          <button class="icon-btn" title={t("copy")} aria-label={t("copy")} onclick={() => copy(base)}>
            <Icon name={copied === base ? "check" : "copy"} size={14} />
          </button>
        </div>
      </div>

      <div class="snip" class:off={!s.api_enabled}>
        <div class="snip-bar">
          <span class="label-caps">{t("s_snippets")}</span>
          <div class="seg" role="tablist">
            {#each SNIPS as x (x.id)}
              <button role="tab" aria-selected={snip === x.id} class:on={snip === x.id} onclick={() => (snip = x.id)}>
                {x.label}
              </button>
            {/each}
          </div>
          <button class="icon-btn" title={t("copy")} aria-label={t("copy")} onclick={() => copy(snippets[snip])}>
            <Icon name={copied === snippets[snip] ? "check" : "copy"} size={14} />
          </button>
        </div>
        <Code code={snippets[snip]} lang={snip} />
      </div>
      <div class="row hint small muted">
        <span class="dot {engine.state}"></span>
        <span class="grow">{engine.state === "ready" ? t("s_restart_hint") : t("s_server_off")}</span>
        {#if engine.state === "ready" && engine.model}
          <button class="btn sm" onclick={() => loadModel(engine.model!)}>
            <Icon name="refresh" size={13} />{t("s_restart")}
          </button>
        {/if}
      </div>
    </section>

    {/if}

    {#if tab === "all" || tab === "engine"}
    <section>
      {@render head("cpu", t("s_engine"), t("s_engine_sub"))}
      <div class="group">
        <div class="line">
          <span class="grow">
            <span class="strong">llama.cpp</span>
            <span class="small muted">
              {#if installing}
                {t("eng_installing")}
                {#if engine.progress?.[1]}{bytes(engine.progress[0])} / {bytes(engine.progress[1])}{/if}
              {:else if engine.installed}
                {t("s_installed")}: {engine.installed.tag} · {engine.installed.variant.toUpperCase()}
              {:else}
                {t("s_not_installed")}
              {/if}
            </span>
            {#if installing && engine.progress?.[1]}
              <span class="bar"><i style="width:{(engine.progress[0] / engine.progress[1]) * 100}%"></i></span>
            {/if}
          </span>
          <button class="btn sm" onclick={toggleLogs}>{t("s_logs")}</button>
          <button class="btn sm" disabled={installing} onclick={installEngine}>
            {#if installing}<span class="spinner"></span>{:else}<Icon name="download" size={13} />{/if}
            {engine.installed ? t("s_update_engine") : t("s_install")}
          </button>
        </div>
        {#if logs !== null}
          <pre class="log selectable">{logs || t("s_logs_empty")}</pre>
        {/if}
        <div class="line">
          <span class="grow"><span class="strong">{t("s_variant")}</span></span>
          <select class="select mid" bind:value={app.settings.engine_variant} onchange={saveSettings}>
            <option value="auto">{t("s_variant_auto", { n: app.hw.backend.toUpperCase() })}</option>
            <option value="cpu">CPU</option>
            <option value="vulkan">Vulkan (GPU)</option>
            <option value="cuda">CUDA (NVIDIA)</option>
          </select>
        </div>
        <div class="line">
          <span class="grow">
            <span class="strong">{t("s_ctx_auto")}</span>
            <span class="small muted">{t("s_ctx_auto_sub")}</span>
          </span>
          <input class="switch" type="checkbox" bind:checked={app.settings.ctx_auto} onchange={saveSettings} />
        </div>
        <div class="line">
          <span class="grow"><span class="strong">{t("s_ctx")}</span></span>
          <input
            class="input narrow"
            disabled={s.ctx_auto}
            type="number"
            min="512"
            step="1024"
            value={s.ctx_size}
            onchange={(e) => setNumber("ctx_size", e.currentTarget.value, 512)}
          />
        </div>
        <div class="line">
          <span class="grow">
            <span class="strong">{t("s_gpu_layers")}</span>
            <span class="small muted">{t("s_gpu_layers_sub")}</span>
          </span>
          <input
            class="input narrow"
            type="number"
            min="-1"
            value={s.gpu_layers}
            onchange={(e) => setNumber("gpu_layers", e.currentTarget.value, -1)}
          />
        </div>
      </div>
    </section>

    {/if}

    {#if tab === "all" || tab === "storage"}
    <section>
      {@render head("folder", t("s_tab_storage"), "")}
      <div class="group">
        <div class="line stack">
          <span class="grow">
            <span class="strong">{t("s_models_dir")}</span>
            <span class="small muted">{t("s_models_dir_sub")}</span>
          </span>
          <input
            class="input"
            type="text"
            spellcheck="false"
            placeholder={dirs[1] || t("s_models_dir_ph")}
            bind:value={app.settings.models_dir}
            oninput={setModelsDir}
          />
          <div class="row path small">
            <button class="btn sm" onclick={() => call("open_models_dir").catch((e) => toast(errText(e)))}>
              <Icon name="folder" size={13} />{t("open_folder")}
            </button>
          </div>
        </div>
        <div class="line">
          <span class="grow">
            <span class="strong">{t("s_history")}</span>
            <span class="small muted">{t("s_history_sub", { n: app.chats.length })}</span>
          </span>
          <button class="btn sm danger" class:confirm={confirmClear} disabled={!app.chats.length} onclick={clearHistory}>
            <Icon name="trash" size={13} />{confirmClear ? t("s_clear_confirm") : t("s_clear_chats")}
          </button>
        </div>
        <div class="line stack">
          <span class="grow">
            <span class="strong">{t("s_config")}</span>
            <span class="small muted">{t("s_config_sub")}</span>
          </span>
          <div class="line code inset">
            <code class="grow selectable" title={configPath}>{configPath}</code>
            <button class="icon-btn" title={t("copy")} aria-label={t("copy")} onclick={() => copy(configPath)}>
              <Icon name={copied === configPath ? "check" : "copy"} size={14} />
            </button>
          </div>
          <div class="row path small">
            <button class="btn sm" onclick={() => call("reveal_config").catch((e) => toast(errText(e)))}>
              <Icon name="folder" size={13} />{t("s_reveal")}
            </button>
          </div>
        </div>
      </div>
    </section>

    {/if}

    {#if tab === "all" || tab === "pc"}
      <section>
        {@render head("monitor", t("s_hardware"), "")}
        <div class="group">
          <div class="line">
            <span class="grow">
              <span class="strong">{app.hw.cpu}</span>
              <span class="small muted">{t("s_cpu")} · {t("s_cores", { n: app.hw.cores })}</span>
            </span>
          </div>
          <div class="line">
            <span class="grow">
              <span class="strong">{bytes(app.hw.ram_total)}</span>
              <span class="small muted">{t("s_ram")}</span>
            </span>
          </div>
          {#each app.hw.gpus as gpu}
            <div class="line">
              <span class="grow">
                <span class="strong">{gpu.name}</span>
                <span class="small muted">{t("s_gpu")} · {gpu.dedicated ? bytes(gpu.vram) : t("s_gpu_shared")}</span>
              </span>
            </div>
          {/each}
        </div>
      </section>

    {/if}

    {#if tab === "all" || tab === "updates"}
      <section>
        {@render head("refresh", t("s_updates"), "")}
        <div class="group">
          <div class="line">
            <span class="grow">
              <span class="strong">{APP_NAME}</span>
              <span class="small muted">{t("s_version", { n: version })}</span>
            </span>
          </div>
          <div class="line">
            <span class="grow small" class:alert={upd.status === "error"}>
              {#if upd.status === "available"}
                <span class="strong">{t("u_title")}: {upd.version}</span>
              {:else if upd.status === "none"}
                {t("s_uptodate")}
              {:else if upd.status === "error"}
                {t("s_check_failed")}
              {:else if upd.status === "checking"}
                {t("s_checking")}
              {/if}
            </span>
            {#if upd.status === "available"}
              <button class="btn sm primary" onclick={() => (upd.dialog = true)}>{t("u_now")}</button>
            {:else}
              <button class="btn sm" disabled={upd.status === "checking"} onclick={() => checkUpdate(true)}>
                {#if upd.status === "checking"}<span class="spinner"></span>{:else}<Icon name="refresh" size={13} />{/if}
                {t("s_check")}
              </button>
            {/if}
          </div>
        </div>
      </section>
    {/if}
  </div>
  </div>
</div>

<style>
  .page-inner {
    max-width: 720px;
  }

  .page-inner > :global(section:first-child) {
    margin-top: 4px;
  }

  .settings {
    display: flex;
    flex-direction: column;
    height: 100%;
  }

  .settings .page {
    flex: 1;
    min-height: 0;
    height: auto;
  }

  /* Tab bar right under the header, spanning the whole container. The first item is the title and shows everything. */
  .tabs {
    display: flex;
    flex: none;
    width: 100%;
    border-bottom: 1px solid var(--border);
    background: var(--surface);
    overflow-x: auto;
    scrollbar-width: none;
  }

  .tabs button {
    position: relative;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 9px;
    flex: 1 1 0;
    height: 48px;
    min-width: 44px;
    color: var(--text-3);
    transition: background 0.12s, color 0.12s;
  }

  .tabs button.all {
    flex: 0 0 auto;
    padding: 0 24px 0 20px;
    font: 600 14.5px var(--font-display);
    color: var(--text-2);
    border-right: 1px solid var(--border);
  }

  /* Narrow (mobile) layout: icons only. The title tab keeps its text. */
  .tabs button:not(.all) .label {
    display: none;
  }

  /* Desktop: the name under each icon, within the same bar height. */
  @media (min-width: 768px) {
    .tabs button:not(.all) {
      flex-direction: column;
      gap: 3px;
      padding: 0 4px;
      min-width: 0;
    }

    .tabs button:not(.all) .label {
      display: block;
      max-width: 100%;
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
      font-size: 11px;
      line-height: 13px;
    }
  }

  .tabs button:hover {
    color: var(--text);
    background: var(--surface-2);
  }

  .tabs button.on {
    color: var(--accent);
  }

  .tabs button::after {
    content: "";
    position: absolute;
    left: 10px;
    right: 10px;
    bottom: -1px;
    height: 2px;
    border-radius: 2px;
    background: var(--accent);
    transform: scaleX(0);
    transition: transform 0.15s;
  }

  .tabs button.on::after {
    transform: scaleX(1);
  }

  section {
    margin-top: 28px;
    min-width: 0;
    animation: fade 0.18s ease-out;
  }

  .head {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-bottom: 20px;
  }

  .head h2 {
    font: 600 15.5px/1.3 var(--font-display);
  }

  .ico {
    display: grid;
    place-items: center;
    width: 34px;
    height: 34px;
    border-radius: 10px;
    flex: none;
    color: var(--accent);
    background: color-mix(in srgb, var(--accent) 11%, transparent);
  }

  /* A group is a bordered list of setting rows: label on the left, control on the right. */
  .group {
    border: 1px solid var(--border);
    border-radius: 12px;
    overflow: hidden;
  }

  .line {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 54px;
    padding: 10px 16px;
  }

  .line + .line,
  .log + .line {
    border-top: 1px solid var(--border);
  }

  label.line {
    cursor: pointer;
  }

  .line .grow {
    display: grid;
    gap: 1px;
  }

  .line.stack {
    flex-direction: column;
    align-items: stretch;
    gap: 10px;
    padding-block: 14px;
  }

  .line.code {
    min-height: 40px;
    padding: 2px 8px 2px 16px;
    background: var(--surface-2);
  }

  .code .label {
    width: 66px;
    flex: none;
  }

  code {
    font: 12.5px var(--mono);
    overflow-x: auto;
    white-space: nowrap;
    padding: 4px 0;
  }

  code::-webkit-scrollbar {
    height: 0;
  }

  .accent-block {
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 12px 16px 16px;
    container-type: inline-size;
  }

  /* Eight swatches: the column count is always a divisor of eight, so every row is full. */
  .swatches {
    display: grid;
    grid-template-columns: repeat(2, 1fr);
    gap: 10px;
  }

  @container (min-width: 420px) {
    .swatches {
      grid-template-columns: repeat(4, 1fr);
    }
  }

  @container (min-width: 840px) {
    .swatches {
      grid-template-columns: repeat(8, 1fr);
    }
  }

  .swatches button {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 10px;
    padding: 14px 8px 12px;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--surface-2);
    transition: border-color 0.12s, background 0.12s;
  }

  .swatches button:hover {
    border-color: var(--border-strong);
  }

  .swatches .dot {
    display: grid;
    place-items: center;
    width: 36px;
    height: 36px;
    border-radius: 50%;
    color: var(--on-accent);
    background: var(--accent);
    box-shadow: 0 4px 14px color-mix(in srgb, var(--accent) 40%, transparent);
  }

  .swatches .label {
    font-size: 13px;
    font-weight: 600;
    color: var(--text-2);
  }

  .swatches button[aria-checked="true"] {
    border-color: var(--accent);
    background: color-mix(in srgb, var(--accent) 10%, var(--surface-2));
  }

  .swatches button[aria-checked="true"] .label {
    color: var(--text);
  }

  .strong {
    font-weight: 600;
  }

  .path {
    gap: 10px;
    min-width: 0;
  }

  .narrow {
    width: 110px;
  }

  .mid {
    width: 230px;
  }

  .line .bar {
    margin-top: 8px;
  }

  .snip {
    margin-top: 16px;
    border: 1px solid var(--border);
    border-radius: 12px;
    overflow: hidden;
    background: var(--surface-2);
  }

  .snip-bar {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 8px 8px 8px 16px;
    border-bottom: 1px solid var(--border);
  }

  .snip-bar .label-caps {
    flex: 1;
  }

  .line.code.inset {
    border: 1px solid var(--border);
    border-radius: 9px;
  }

  .line.off,
  .snip.off {
    opacity: 0.5;
  }

  .hint {
    margin-top: 10px;
    min-height: 28px;
    gap: 10px;
    padding: 0 4px;
  }

  .alert {
    color: var(--no);
  }

  .btn.confirm {
    color: var(--no);
    border-color: color-mix(in srgb, var(--no) 45%, transparent);
    background: color-mix(in srgb, var(--no) 10%, transparent);
  }

  .log {
    margin: 0;
    padding: 12px 16px;
    max-height: 240px;
    overflow: auto;
    border-top: 1px solid var(--border);
    background: var(--surface-2);
    font: 11.5px/1.5 var(--mono);
    color: var(--text-2);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

</style>
