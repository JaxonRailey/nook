<script lang="ts">
  import { onMount, tick } from "svelte";
  import { APP_NAME } from "./lib/api";
  import { deleteChat, exportChat, newChat, openChat, renameChat, session } from "./lib/chat.svelte";
  import { bytes, clock, dateTime } from "./lib/format";
  import Icon from "./lib/Icon.svelte";
  import { errText, t, type Key } from "./lib/i18n";
  import { app, init, showModels } from "./lib/state.svelte";
  import type { ChatMeta } from "./lib/types";
  import { checkUpdate } from "./lib/update.svelte";
  import Chat from "./views/Chat.svelte";
  import ModelMenu from "./views/ModelMenu.svelte";
  import Models from "./views/Models.svelte";
  import Settings from "./views/Settings.svelte";
  import UpdateDialog from "./views/UpdateDialog.svelte";

  const DAY = 86_400_000;
  const HOLD_MS = 2000;

  function stored(key: string): string | null {
    try {
      return localStorage.getItem(key);
    } catch {
      return null;
    }
  }

  let sidebar = $state(stored("sidebar") !== "hidden");
  function toggleSidebar() {
    sidebar = !sidebar;
    try {
      localStorage.setItem("sidebar", sidebar ? "shown" : "hidden");
    } catch {
      // the preference just won't be remembered
    }
  }

  // Deleting a chat needs the button held down, so a stray click cannot lose a conversation.
  let holding = $state("");
  let holdTimer: ReturnType<typeof setTimeout>;
  function holdStart(id: string) {
    holding = id;
    clearTimeout(holdTimer);
    holdTimer = setTimeout(() => {
      holding = "";
      void deleteChat(id);
    }, HOLD_MS);
  }
  function holdEnd() {
    clearTimeout(holdTimer);
    holding = "";
  }
  function holdKey(e: KeyboardEvent, id: string) {
    if ((e.key === "Enter" || e.key === " ") && !e.repeat) {
      e.preventDefault();
      holdStart(id);
    }
  }

  let copiedUrl = $state(false);
  function copyServerUrl() {
    void navigator.clipboard.writeText(`http://localhost:${app.engine.port}/v1`);
    copiedUrl = true;
    setTimeout(() => (copiedUrl = false), 1200);
  }

  let failed = $state("");
  let query = $state("");
  /** Id of the chat being renamed, and the text typed so far. */
  let editing = $state("");
  let draft = $state("");

  const engine = $derived(app.engine);
  /** The public API is only up while a model is loaded and the API is enabled in the settings. */
  const apiUp = $derived(app.settings.api_enabled && engine.state === "ready");
  const activeDownloads = $derived(app.downloads.filter((d) => d.state === "running").length);

  // History grouped by last activity, newest first.
  const groups = $derived.by(() => {
    const q = query.trim().toLowerCase();
    const midnight = new Date().setHours(0, 0, 0, 0);
    const buckets: { label: Key; recent: boolean; chats: ChatMeta[] }[] = [
      { label: "g_today", recent: true, chats: [] },
      { label: "g_yesterday", recent: true, chats: [] },
      { label: "g_week", recent: false, chats: [] },
      { label: "g_month", recent: false, chats: [] },
      { label: "g_older", recent: false, chats: [] },
    ];
    for (const c of app.chats) {
      if (q && !c.title.toLowerCase().includes(q)) continue;
      const ts = c.updated || c.created;
      const i = ts >= midnight ? 0 : ts >= midnight - DAY ? 1 : ts >= midnight - 7 * DAY ? 2 : ts >= midnight - 30 * DAY ? 3 : 4;
      buckets[i].chats.push(c);
    }
    return buckets.filter((b) => b.chats.length);
  });

  async function startRename(c: ChatMeta) {
    editing = c.id;
    draft = c.title;
    await tick();
    document.querySelector<HTMLInputElement>(".rename")?.select();
  }

  function commitRename() {
    if (!editing) return;
    const id = editing;
    editing = "";
    const current = app.chats.find((c) => c.id === id)?.title;
    if (draft.trim() && draft.trim() !== current) void renameChat(id, draft);
  }

  function renameKey(e: KeyboardEvent) {
    if (e.key === "Enter") commitRename();
    else if (e.key === "Escape") editing = "";
  }

  onMount(() => {
    init()
      .then(() => checkUpdate(false))
      .catch((e) => (failed = errText(e)));
  });

  $effect(() => {
    if (app.ready) document.documentElement.dataset.accent = app.settings.accent;
  });
</script>

{#if app.ready}
  <div class="shell" class:collapsed={!sidebar}>
    <aside inert={!sidebar}>
      <div class="brand">
        <span class="logo"><Icon name="spark" size={15} /></span>
        <span class="grow ellipsis">{APP_NAME}</span>
      </div>

      <button class="new" onclick={newChat}>
        <Icon name="plus" size={16} />{t("new_chat")}
      </button>

      {#if app.chats.length > 4}
        <label class="find">
          <Icon name="search" size={14} />
          <input bind:value={query} placeholder={t("history_search")} spellcheck="false" />
        </label>
      {/if}

      <div class="history">
        {#each groups as group (group.label)}
          <div class="label-caps group">{t(group.label)}</div>
          {#each group.chats as c (c.id)}
            {@const when = c.created || c.updated}
            <div
              class="item"
              class:on={app.view === "chat" && c.id === session.chat.id}
              class:holding={holding === c.id}
              style="--hold:{HOLD_MS}ms"
            >
              {#if editing === c.id}
                <input class="rename" bind:value={draft} onkeydown={renameKey} onblur={commitRename} />
              {:else}
                <button class="open" onclick={() => openChat(c.id)} ondblclick={() => startRename(c)}>
                  <span class="title ellipsis">{c.title}</span>
                  <span class="when" title={t("created_at", { n: dateTime(when) })}>
                    {group.recent ? clock(when) : dateTime(when)}
                  </span>
                </button>
                <div class="actions">
                  <button class="icon-btn" title={t("export_chat")} aria-label={t("export_chat")} onclick={() => exportChat(c.id)}>
                    <Icon name="download" size={13} />
                  </button>
                  <button
                    class="icon-btn del"
                    title={t("hold_delete")}
                    aria-label={t("hold_delete")}
                    onpointerdown={() => holdStart(c.id)}
                    onpointerup={holdEnd}
                    onpointerleave={holdEnd}
                    onpointercancel={holdEnd}
                    onkeydown={(e) => holdKey(e, c.id)}
                    onkeyup={holdEnd}
                    onblur={holdEnd}
                  >
                    <svg class="ring" viewBox="0 0 28 28" aria-hidden="true">
                      <circle cx="14" cy="14" r="12.5" pathLength="100" />
                    </svg>
                    <Icon name="trash" size={13} />
                  </button>
                </div>
              {/if}
            </div>
          {/each}
        {:else}
          <div class="none">
            <span class="glyph"><Icon name="chat" size={18} /></span>
            <p class="small">{t(app.chats.length ? "history_none" : "no_chats")}</p>
          </div>
        {/each}
      </div>

      <div class="server" class:on={apiUp} title={engine.error ?? ""}>
        <span class="led">
          {#if engine.state === "loading" || engine.state === "installing"}
            <span class="spinner"></span>
          {:else}
            <span class="dot {app.settings.api_enabled ? engine.state : 'stopped'}"></span>
          {/if}
        </span>
        <div class="grow info">
          <div class="srv-title">{t("srv_title")}</div>
          <div class="srv-sub {engine.state}">
            {#if !app.settings.api_enabled}{t("srv_disabled")}
            {:else if engine.state === "ready"}
              <span class="addr ellipsis">localhost:{engine.port}{app.settings.lan ? ` · ${t("srv_lan")}` : ""}</span>
            {:else if engine.state === "loading"}{t("srv_starting")}
            {:else if engine.state === "installing"}{t("eng_installing")}
            {:else if engine.state === "error"}{t("eng_error")}
            {:else}{t("srv_off")}{/if}
          </div>
        </div>
        {#if apiUp}
          <button class="icon-btn" title={t("copy")} aria-label={t("copy")} onclick={copyServerUrl}>
            <Icon name={copiedUrl ? "check" : "copy"} size={14} />
          </button>
        {/if}
      </div>
    </aside>

    <div class="main">
      <header>
        <div class="left">
          <button
            class="icon-btn"
            title={t("toggle_sidebar")}
            aria-label={t("toggle_sidebar")}
            aria-pressed={sidebar}
            onclick={toggleSidebar}
          >
            <Icon name="panel" size={17} />
          </button>
          <button class="icon-btn" title={t("new_chat")} aria-label={t("new_chat")} onclick={newChat}>
            <Icon name="plus" size={17} />
          </button>
        </div>
        <div class="center">
          <ModelMenu />
        </div>
        <div class="right">
          {#if app.ramFree}
            <span class="ram small muted" title={t("ram_free")}>
              <Icon name="cpu" size={14} />{t("ram_free")} {bytes(app.ramFree)}
            </span>
          {/if}
          {#if activeDownloads}
            <button class="downloads" title={t("downloads_active")} onclick={() => showModels("library")}>
              <Icon name="download" size={15} /><span class="count">{activeDownloads}</span>
            </button>
          {/if}
          <button
            class="icon-btn gear"
            class:on={app.view === "settings"}
            title={t("nav_settings")}
            aria-label={t("nav_settings")}
            onclick={() => (app.view = app.view === "settings" ? "chat" : "settings")}
          >
            <Icon name="settings" size={18} />
          </button>
        </div>
      </header>

      <main>
        {#if app.view === "chat"}
          <Chat />
        {:else if app.view === "models"}
          <Models />
        {:else}
          <Settings />
        {/if}
      </main>
    </div>
  </div>
{:else if failed}
  <div class="empty selectable" style="height:100vh">{failed}</div>
{/if}

{#if app.toast}
  <div class="toast fade-in" role="status">{app.toast}</div>
{/if}
<UpdateDialog />

<svelte:window
  onkeydown={(e) => {
    // Escape leaves Models or Settings, unless a panel on top of them is handling it.
    if (e.key === "Escape" && app.view !== "chat" && !document.querySelector(".drawer, .menu, .item.open")) app.view = "chat";
  }}
/>

<style>
  .shell {
    display: grid;
    grid-template-columns: 256px minmax(0, 1fr);
    height: 100vh;
    transition: grid-template-columns 0.2s cubic-bezier(0.2, 0.8, 0.2, 1);
  }

  .shell.collapsed {
    grid-template-columns: 0 minmax(0, 1fr);
  }

  .shell.collapsed aside {
    opacity: 0;
    padding-inline: 0;
  }

  .shell.collapsed .main {
    border-left: 0;
  }

  /* ---- sidebar: brand, new chat, history ---- */
  aside {
    display: flex;
    flex-direction: column;
    min-height: 0;
    min-width: 0;
    overflow: hidden;
    padding: 14px 10px 10px;
    gap: 12px;
    transition: opacity 0.15s;
  }

  aside > :global(*) {
    min-width: 236px;
  }

  .brand {
    display: flex;
    align-items: center;
    gap: 10px;
    height: 30px;
    padding: 0 6px;
    font: 600 15px var(--font-display);
    letter-spacing: -0.01em;
  }

  .logo {
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    border-radius: 9px;
    color: #fff;
    background: linear-gradient(140deg, color-mix(in srgb, var(--brand) 75%, #fff), color-mix(in srgb, var(--brand) 85%, #000));
    box-shadow: 0 2px 10px color-mix(in srgb, var(--brand) 40%, transparent);
  }

  .new {
    display: flex;
    align-items: center;
    gap: 9px;
    height: 38px;
    padding: 0 12px;
    border-radius: 10px;
    font-weight: 600;
    background: var(--surface);
    border: 1px solid var(--border);
    box-shadow: 0 1px 2px rgb(0 0 0 / 0.05);
    transition: border-color 0.12s, transform 0.06s;
  }

  .new :global(svg) {
    color: var(--accent);
  }

  .new:hover {
    border-color: var(--border-strong);
  }

  .new:active {
    transform: scale(0.985);
  }

  .find {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 32px;
    padding: 0 10px;
    border-radius: 9px;
    background: var(--surface-3);
    color: var(--text-3);
    cursor: text;
  }

  .find input {
    flex: 1;
    min-width: 0;
    border: 0;
    outline: 0;
    background: none;
    font-size: 13px;
    color: var(--text);
  }

  .history {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    margin: 0 -6px;
    padding: 0 6px 6px;
  }

  .server {
    display: flex;
    align-items: center;
    gap: 11px;
    min-height: 52px;
    padding: 8px 8px 8px 13px;
    border-radius: 12px;
    background: var(--surface);
    border: 1px solid var(--border);
  }

  .srv-title {
    font-size: 13px;
    font-weight: 600;
    line-height: 1.25;
    white-space: nowrap;
  }

  .info {
    min-width: 0;
    display: grid;
    gap: 1px;
  }

  .led {
    display: grid;
    place-items: center;
    width: 16px;
    flex: none;
  }

  .srv-sub {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 11.5px;
    color: var(--text-3);
  }

  .srv-sub.error {
    color: var(--no);
  }

  .addr {
    display: block;
    font: 11.5px var(--mono);
    color: var(--text-3);
  }

  .server.on {
    border-color: color-mix(in srgb, var(--great) 30%, var(--border));
  }

  .group {
    padding: 12px 10px 6px;
  }

  .group:first-child {
    padding-top: 2px;
  }

  .item {
    position: relative;
    display: flex;
    align-items: center;
    border-radius: 9px;
    margin-bottom: 1px;
  }

  .item:hover {
    background: var(--surface-3);
  }

  /* Long press: a red ring draws itself around the bin; releasing early cancels. */
  .del {
    position: relative;
  }

  .ring {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    rotate: -90deg;
    pointer-events: none;
  }

  .ring circle {
    fill: none;
    stroke: var(--no);
    stroke-width: 2;
    stroke-linecap: round;
    stroke-dasharray: 100;
    stroke-dashoffset: 100;
  }

  .item.holding .ring circle {
    animation: ring-fill var(--hold) linear forwards;
  }

  @keyframes ring-fill {
    to {
      stroke-dashoffset: 0;
    }
  }

  .item.holding .del {
    color: var(--no);
    background: color-mix(in srgb, var(--no) 12%, transparent);
  }

  .item.holding .actions {
    display: flex;
  }

  .item.on {
    background: var(--surface);
    box-shadow: 0 0 0 1px var(--border), 0 1px 2px rgb(0 0 0 / 0.05);
  }

  .open {
    flex: 1;
    min-width: 0;
    display: grid;
    gap: 1px;
    padding: 7px 10px;
    text-align: left;
  }

  .title {
    font-size: 13px;
    font-weight: 500;
    color: var(--text);
  }

  .when {
    font-size: 11.5px;
    color: var(--text-3);
    font-variant-numeric: tabular-nums;
  }

  .actions {
    position: absolute;
    right: 5px;
    display: none;
    gap: 1px;
    padding-left: 18px;
    background: linear-gradient(to right, transparent, var(--surface-3) 16px);
  }

  .item.on .actions {
    background: linear-gradient(to right, transparent, var(--surface) 16px);
  }

  .item:hover .actions,
  .item:focus-within .actions {
    display: flex;
  }

  .actions .icon-btn {
    width: 28px;
    height: 28px;
    border-radius: 50%;
  }

  .del:hover {
    color: var(--no) !important;
  }

  .rename {
    flex: 1;
    min-width: 0;
    height: 34px;
    margin: 3px;
    padding: 0 8px;
    border-radius: 7px;
    border: 1px solid var(--accent);
    outline: 0;
    background: var(--surface);
    font-size: 13px;
    box-shadow: 0 0 0 3px color-mix(in srgb, var(--accent) 18%, transparent);
  }

  .none {
    display: grid;
    justify-items: center;
    gap: 10px;
    padding: 36px 20px;
    text-align: center;
    color: var(--text-3);
  }

  .none .glyph {
    display: grid;
    place-items: center;
    width: 40px;
    height: 40px;
    border-radius: 12px;
    background: var(--surface-3);
  }

  /* ---- main column ---- */
  .main {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    background: var(--surface);
    border-left: 1px solid var(--border);
  }

  header {
    display: grid;
    grid-template-columns: 1fr auto 1fr;
    align-items: center;
    gap: 12px;
    height: 54px;
    padding: 0 12px;
    border-bottom: 1px solid var(--border);
    flex: none;
  }

  .left {
    display: flex;
    align-items: center;
    gap: 2px;
    min-width: 0;
  }

  .center {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }

  .ram {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    margin-right: 6px;
    white-space: nowrap;
    font-variant-numeric: tabular-nums;
  }

  .ram {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    margin-right: 6px;
    white-space: nowrap;
    font-variant-numeric: tabular-nums;
  }

  .right {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 4px;
  }

  .downloads {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 32px;
    padding: 0 8px 0 10px;
    border-radius: 999px;
    color: var(--accent);
    background: color-mix(in srgb, var(--accent) 10%, transparent);
  }

  .gear {
    width: 36px;
    height: 36px;
    border-radius: 50%;
  }

  .gear.on {
    color: var(--accent);
    background: color-mix(in srgb, var(--accent) 10%, transparent);
  }

  .count {
    min-width: 18px;
    height: 18px;
    padding: 0 5px;
    border-radius: 9px;
    background: var(--accent);
    color: var(--on-accent);
    font-size: 11px;
    font-weight: 700;
    line-height: 18px;
    text-align: center;
  }

  main {
    flex: 1;
    min-height: 0;
  }

  .toast {
    position: fixed;
    left: 50%;
    bottom: 24px;
    transform: translateX(-50%);
    max-width: min(560px, 90vw);
    padding: 10px 16px;
    border-radius: 10px;
    background: var(--text);
    color: var(--surface);
    font-size: 13px;
    font-weight: 500;
    box-shadow: var(--shadow-lg);
    z-index: 50;
  }
</style>
