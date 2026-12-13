<script lang="ts">
  import { bytes } from "../lib/format";
  import Icon from "../lib/Icon.svelte";
  import Ring from "../lib/Ring.svelte";
  import { t } from "../lib/i18n";
  import { app, loadModel, modelLabel, showModels, unloadModel } from "../lib/state.svelte";

  // The pill in the middle of the header: shows the loaded model and lets the user switch.
  let open = $state(false);
  let root = $state<HTMLElement>();

  const engine = $derived(app.engine);
  const working = $derived(engine.state === "loading" || engine.state === "installing");
  const pct = $derived(
    engine.progress?.[1] ? Math.round((engine.progress[0] / engine.progress[1]) * 100) : 0,
  );
  const label = $derived.by(() => {
    switch (engine.state) {
      case "ready":
        return modelLabel(engine.model);
      case "loading":
        return `${modelLabel(engine.model)} ${pct}%`;
      case "installing":
        return `${t("eng_installing")} ${pct}%`;
      case "error":
        return t("eng_error");
      default:
        return app.library.length ? t("chat_pick_model") : t("no_model");
    }
  });

  function pick(path: string) {
    open = false;
    if (path !== engine.model || engine.state !== "ready") void loadModel(path);
  }

  function manage() {
    open = false;
    showModels(app.library.length ? "library" : "discover");
  }
</script>

<svelte:window
  onclick={(e) => open && root && !root.contains(e.target as Node) && (open = false)}
  onkeydown={(e) => e.key === "Escape" && (open = false)}
/>

<div class="wrap" bind:this={root}>
  <button class="pill" aria-haspopup="menu" aria-expanded={open} onclick={() => (open = !open)}>
    {#if working && engine.progress?.[1]}
      <Ring value={pct} size={16} stroke={3} />
    {:else if working}
      <span class="spinner"></span>
    {:else}
      <span class="dot {engine.state}"></span>
    {/if}
    <span class="ellipsis">{label}</span>
    <span class="chev" class:open><Icon name="chevron" size={14} /></span>
  </button>

  {#if open}
    <div class="menu card fade-in" role="menu">
      {#if engine.state === "error" && engine.error}
        <div class="error selectable">{engine.error.split("\n").pop()}</div>
      {/if}
      {#each app.library as m (m.path)}
        {@const current = m.path === engine.model}
        <button class="opt" class:on={current} role="menuitem" onclick={() => pick(m.path)}>
          <span class="grow">
            <span class="name ellipsis">{m.name.replace(/\.gguf$/i, "")}</span>
            <span class="small muted">{bytes(m.size)}{m.quant ? ` · ${m.quant}` : ""}</span>
          </span>
          {#if current && engine.state === "ready"}<Icon name="check" size={15} />{/if}
          {#if current && working}
            {#if engine.progress?.[1]}<Ring value={pct} size={16} stroke={3} />{:else}<span class="spinner"></span>{/if}
          {/if}
        </button>
      {:else}
        <p class="none small muted">{t("mm_empty")}</p>
      {/each}
      <div class="sep"></div>
      {#if engine.model}
        <button class="opt act" role="menuitem" onclick={() => ((open = false), unloadModel())}>
          <Icon name="power" size={15} />{t("unload")}
        </button>
      {/if}
      <button class="opt act" role="menuitem" onclick={manage}>
        <Icon name="layers" size={15} />{t("manage_models")}
      </button>
    </div>
  {/if}
</div>

<style>
  .wrap {
    position: relative;
    min-width: 0;
  }

  .pill {
    display: flex;
    align-items: center;
    gap: 9px;
    max-width: 380px;
    height: 34px;
    padding: 0 10px 0 13px;
    border-radius: 999px;
    background: var(--surface-2);
    border: 1px solid var(--border);
    font-weight: 600;
    font-size: 13.5px;
    transition: background 0.12s, border-color 0.12s;
  }

  .pill:hover,
  .pill[aria-expanded="true"] {
    background: var(--surface-3);
    border-color: var(--border-strong);
  }

  .port {
    font: 500 11.5px var(--mono);
    color: var(--text-3);
  }

  .chev {
    display: grid;
    color: var(--text-3);
    transition: transform 0.15s;
  }

  .chev.open {
    transform: rotate(180deg);
  }

  .menu {
    position: absolute;
    top: calc(100% + 8px);
    left: 50%;
    translate: -50% 0;
    width: 340px;
    padding: 6px;
    box-shadow: var(--shadow-lg);
    z-index: 30;
  }

  .opt {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    padding: 8px 10px;
    border-radius: 8px;
    text-align: left;
  }

  .opt:hover {
    background: var(--surface-2);
  }

  .opt .grow {
    display: grid;
  }

  .opt.on {
    color: var(--accent);
  }

  .name {
    font-weight: 600;
    color: var(--text);
  }

  .act {
    font-weight: 500;
    color: var(--text-2);
    min-height: 34px;
  }

  .act:hover {
    color: var(--text);
  }

  .sep {
    height: 1px;
    margin: 6px 4px;
    background: var(--border);
  }

  .none {
    padding: 10px;
  }

  .error {
    margin: 2px 2px 6px;
    padding: 8px 10px;
    border-radius: 8px;
    font-size: 12.5px;
    color: var(--no);
    background: color-mix(in srgb, var(--no) 10%, transparent);
    overflow-wrap: anywhere;
  }
</style>
