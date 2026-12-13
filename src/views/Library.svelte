<script lang="ts">
  import { onMount } from "svelte";
  import { call } from "../lib/api";
  import { bytes, eta } from "../lib/format";
  import Icon from "../lib/Icon.svelte";
  import Ring from "../lib/Ring.svelte";
  import { errText, t } from "../lib/i18n";
  import { app, loadModel, refreshLibrary, showModels, toast, unloadModel } from "../lib/state.svelte";
  import type { LocalModel, Progress } from "../lib/types";

  /** Path of the model whose delete button is waiting for a second, confirming click. */
  let confirming = $state("");

  const jobs = $derived(app.downloads.filter((d) => d.state !== "done"));
  const totalSize = $derived(app.library.reduce((sum, m) => sum + m.size, 0));
  const engineBusy = $derived(app.engine.state === "loading" || app.engine.state === "installing");

  function jobAction(action: "pause" | "resume" | "remove", job: Progress) {
    if (action === "remove") app.downloads = app.downloads.filter((d) => d.id !== job.id);
    call(`download_${action}`, { id: job.id }).catch((e) => toast(errText(e)));
  }

  // Models copied into the folder by hand show up when the view opens or the window gets focus again.
  onMount(() => void refreshLibrary());

  async function remove(m: LocalModel) {
    if (confirming !== m.path) {
      confirming = m.path;
      setTimeout(() => confirming === m.path && (confirming = ""), 3500);
      return;
    }
    confirming = "";
    try {
      await call("library_delete", { path: m.path });
      app.downloads = app.downloads.filter((d) => d.id !== `${m.repo}/${m.name}`);
    } catch (e) {
      toast(errText(e));
    }
    await refreshLibrary();
  }
</script>

<svelte:window onfocus={() => refreshLibrary()} />

<div class="page">
  <div class="page-inner">
    <div class="row summary small muted">
      <span class="grow">
        {#if app.library.length}{t("total_size", { n: app.library.length, s: bytes(totalSize) })} · {/if}{t("lib_hint")}
      </span>
      <button class="btn sm" onclick={() => call("open_models_dir").catch((e) => toast(errText(e)))}>
        <Icon name="folder" size={13} />{t("open_folder")}
      </button>
    </div>

    {#if jobs.length}
      <h3>{t("in_progress")}</h3>
      <div class="list">
        {#each jobs as job (job.id)}
          {@const pct = job.total ? (job.done / job.total) * 100 : 0}
          <div class="card item">
            <div class="grow">
              <div class="row">
                <span class="name ellipsis">{job.name.replace(/\.gguf$/i, "")}</span>
                <span class="grow"></span>
                <span class="small muted nums">
                  {bytes(job.done)} / {bytes(job.total)}
                  {#if job.state === "running" && job.speed > 0}
                    · {bytes(job.speed)}/s · {eta((job.total - job.done) / job.speed)}
                  {:else if job.state === "paused"}
                    · {t("dl_paused")}
                  {/if}
                </span>
              </div>
              <div class="bar" style="margin-top:8px"><i style="width:{pct}%"></i></div>
              {#if job.state === "error"}
                <div class="small error selectable">{job.error === "gated" ? t("dl_error_gated") : job.error}</div>
              {:else}
                <div class="small faint ellipsis" style="margin-top:5px">{job.repo}</div>
              {/if}
            </div>
            {#if job.state === "running"}
              <button class="icon-btn" title={t("pause")} aria-label={t("pause")} onclick={() => jobAction("pause", job)}>
                <Icon name="pause" />
              </button>
            {:else}
              <button
                class="icon-btn"
                title={t("resume")}
                aria-label={t("resume")}
                onclick={() => jobAction("resume", job)}
              >
                <Icon name="play" />
              </button>
            {/if}
            <button class="icon-btn" title={t("cancel")} aria-label={t("cancel")} onclick={() => jobAction("remove", job)}>
              <Icon name="x" />
            </button>
          </div>
        {/each}
      </div>
    {/if}

    {#if app.library.length}
      {#if jobs.length}<h3>{t("library_title")}</h3>{/if}
      <div class="list">
        {#each app.library as m (m.path)}
          {@const active = app.engine.model === m.path}
          <div class="card item" class:active>
            <span class="glyph"><Icon name="layers" size={18} /></span>
            <div class="grow">
              <div class="name ellipsis">{m.name.replace(/\.gguf$/i, "")}</div>
              <div class="row small muted meta">
                {#if m.repo}<span class="ellipsis">{m.repo}</span>{/if}
                <span>{bytes(m.size)}</span>
                {#if m.quant}<span class="tag">{m.quant}</span>{/if}
                {#if m.vision}<span class="tag"><Icon name="eye" size={12} />{t("f_vision")}</span>{/if}
              </div>
            </div>
            {#if active && app.engine.state === "ready"}
              <span class="badge c-great">{t("loaded")}</span>
              <button class="btn sm" onclick={unloadModel}>{t("unload")}</button>
            {:else if active && engineBusy}
              {@const prog = app.engine.progress}
              <span class="row small muted">
                {#if prog?.[1]}<Ring value={(prog[0] / prog[1]) * 100} size={18} stroke={3} />{:else}<span class="spinner"></span>{/if}
                {t("eng_loading")}
              </span>
            {:else}
              <button class="btn sm primary" disabled={engineBusy} onclick={() => loadModel(m.path)}>
                <Icon name="play" size={12} />{t("load")}
              </button>
            {/if}
            <button
              class="btn sm danger"
              class:confirm={confirming === m.path}
              title={t("delete_confirm", { n: m.name })}
              onclick={() => remove(m)}
            >
              <Icon name="trash" size={13} />{confirming === m.path ? `${t("delete")}?` : ""}
            </button>
          </div>
        {/each}
      </div>
    {:else if !jobs.length}
      <div class="empty">
        <span class="glyph"><Icon name="layers" size={24} /></span>
        <h2>{t("library_empty_title")}</h2>
        <p>{t("chat_no_models_sub")}</p>
        <button class="btn primary" style="margin-top:8px" onclick={() => showModels("discover")}>
          <Icon name="search" size={15} />{t("chat_browse")}
        </button>
      </div>
    {/if}

    {#if app.engine.state === "error" && app.engine.error}
      <pre class="card log selectable">{app.engine.error}</pre>
    {/if}
  </div>
</div>

<style>
  .page {
    padding-top: 18px;
  }

  .summary {
    gap: 14px;
    margin-bottom: 12px;
  }

  h3:first-child {
    margin-top: 0;
  }

  h3 {
    margin: 22px 0 10px;
    font: 600 12.5px var(--font);
    color: var(--text-2);
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }

  .list {
    display: grid;
    gap: 8px;
  }

  .item {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 13px 14px 13px 16px;
  }

  .item.active {
    border-color: color-mix(in srgb, var(--great) 45%, transparent);
  }

  .item > .glyph {
    display: grid;
    place-items: center;
    width: 38px;
    height: 38px;
    border-radius: 11px;
    flex: none;
    color: var(--accent);
    background: color-mix(in srgb, var(--accent) 11%, transparent);
  }

  .name {
    font-weight: 600;
    font-size: 14.5px;
  }

  .meta {
    gap: 10px;
    margin-top: 3px;
  }

  .nums {
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }

  .error {
    margin-top: 6px;
    color: var(--no);
  }

  .btn.confirm {
    color: var(--no);
    border-color: color-mix(in srgb, var(--no) 45%, transparent);
    background: color-mix(in srgb, var(--no) 10%, transparent);
  }

  .log {
    margin: 16px 0 0;
    padding: 12px 14px;
    font: 12px/1.5 var(--mono);
    color: var(--no);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
</style>
