<script lang="ts" module>
  import type { Model } from "../lib/types";

  // Well-known general-purpose models, tried in this order. Only the ones that fit this PC are offered.
  const CANDIDATES = [
    "unsloth/Qwen3-8B-GGUF",
    "unsloth/gemma-3-4b-it-GGUF",
    "unsloth/Qwen3-4B-GGUF",
    "unsloth/gemma-3-12b-it-GGUF",
    "unsloth/Phi-4-mini-instruct-GGUF",
    "unsloth/Qwen3-1.7B-GGUF",
    "unsloth/gemma-3-1b-it-GGUF",
  ];
  let cache: Model[] | null = null;
</script>

<script lang="ts">
  import { onMount } from "svelte";
  import { call } from "../lib/api";
  import Caps from "../lib/Caps.svelte";
  import { bytes, ctxLen, paramCount } from "../lib/format";
  import Icon from "../lib/Icon.svelte";
  import { t } from "../lib/i18n";
  import { app, fileState, showModels, startDownload } from "../lib/state.svelte";

  let picks = $state<Model[] | null>(cache);

  onMount(async () => {
    if (cache) return;
    const found = await Promise.all(CANDIDATES.map((id) => call<Model>("hf_details", { id }).catch(() => null)));
    // Without a dedicated GPU, bigger models answer too slowly to be a good first experience.
    const limit = app.hw.vram ? Infinity : 9e9;
    cache = picks = found
      .filter((m): m is Model => {
        const file = m?.files && m.recommended != null ? m.files[m.recommended] : null;
        return !!m && !!file && file.compat !== "tight" && (m.params ?? 0) <= limit;
      })
      .slice(0, 3);
  });
</script>

<div class="starters fade-in">
  <span class="glyph"><Icon name="download" size={24} /></span>
  <h1>{t("starter_title")}</h1>
  <p class="muted">{t("starter_sub")}</p>

  {#if picks === null}
    <div class="row muted small wait"><span class="spinner"></span>{t("starter_loading")}</div>
  {:else if picks.length}
    <div class="cards">
      {#each picks as m (m.id)}
        {@const file = m.files![m.recommended!]}
        {@const state = fileState(m.id, file.name)}
        <div class="card pick">
          <div class="row">
            <span class="name ellipsis grow">{m.name.replace(/-GGUF$/i, "")}</span>
            <Caps model={m} />
          </div>
          <div class="small muted">
            {#if m.params}{t("params_label", { n: paramCount(m.params) })}{/if}
            {#if m.context}· {t("ctx_label", { n: ctxLen(m.context) })}{/if}
          </div>
          <div class="row foot">
            <span class="badge c-{file.compat}">{t(`compat_${file.compat}`)}</span>
            <span class="grow"></span>
            {#if state === "local"}
              <span class="small done"><Icon name="check" size={14} />{t("downloaded")}</span>
            {:else if state}
              <span class="small muted">{state.total ? Math.round((state.done / state.total) * 100) : 0}%</span>
            {:else}
              <button class="btn sm primary" onclick={() => startDownload(m, file)}>
                <Icon name="download" size={13} />{bytes(file.size)}
              </button>
            {/if}
          </div>
          {#if state && state !== "local"}
            <div class="bar"><i style="width:{state.total ? (state.done / state.total) * 100 : 0}%"></i></div>
          {/if}
        </div>
      {/each}
    </div>
  {/if}

  <button class="btn" onclick={() => showModels("discover")}>
    <Icon name="search" size={15} />{t("starter_all")}
  </button>
</div>

<style>
  .starters {
    display: grid;
    justify-items: center;
    align-content: center;
    gap: 10px;
    min-height: 100%;
    padding: 24px;
    text-align: center;
  }

  .glyph {
    display: grid;
    place-items: center;
    width: 56px;
    height: 56px;
    border-radius: 18px;
    margin-bottom: 6px;
    color: var(--accent);
    background: color-mix(in srgb, var(--accent) 12%, transparent);
  }

  p {
    max-width: 460px;
  }

  .wait {
    margin: 22px 0;
  }

  .cards {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(210px, 1fr));
    gap: 10px;
    width: min(720px, 100%);
    margin: 18px 0 14px;
    text-align: left;
  }

  .pick {
    display: grid;
    gap: 4px;
    padding: 14px 16px;
    transition: border-color 0.12s, box-shadow 0.12s;
  }

  .pick:hover {
    border-color: var(--border-strong);
    box-shadow: var(--shadow);
  }

  .name {
    font-weight: 600;
    font-size: 14.5px;
  }

  .foot {
    margin-top: 10px;
    min-height: 28px;
  }

  .done {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-weight: 600;
    color: var(--great);
  }

  .bar {
    margin-top: 8px;
  }
</style>
