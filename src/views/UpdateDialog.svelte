<script lang="ts">
  import Icon from "../lib/Icon.svelte";
  import { t } from "../lib/i18n";
  import { installUpdate, upd } from "../lib/update.svelte";

  const busy = $derived(upd.status === "downloading");
</script>

{#if upd.dialog}
  <div class="backdrop">
    <div class="dialog card fade-in" role="alertdialog" aria-labelledby="upd-title">
      <span class="glyph"><Icon name="download" size={22} /></span>
      <h2 id="upd-title">{t("u_title")}</h2>
      <p class="muted">{t("u_body", { n: upd.version })}</p>
      {#if upd.notes}<div class="notes selectable">{upd.notes}</div>{/if}

      {#if busy}
        <div class="progress">
          <div class="small muted">{t("u_downloading")} {Math.round(upd.progress * 100)}%</div>
          <div class="bar"><i style="width:{upd.progress * 100}%"></i></div>
        </div>
      {:else}
        {#if upd.status === "failed"}<p class="failed small">{t("u_failed")}</p>{/if}
        <div class="row actions">
          <button class="btn" onclick={() => (upd.dialog = false)}>{t("u_later")}</button>
          <button class="btn primary" onclick={installUpdate}>
            {upd.status === "failed" ? t("retry") : t("u_now")}
          </button>
        </div>
      {/if}
    </div>
  </div>
{/if}

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    display: grid;
    place-items: center;
    background: rgb(0 0 0 / 0.4);
    z-index: 40;
  }

  .dialog {
    width: min(420px, 90vw);
    padding: 26px;
    display: grid;
    gap: 8px;
    box-shadow: var(--shadow-lg);
  }

  .glyph {
    display: grid;
    place-items: center;
    width: 46px;
    height: 46px;
    border-radius: 14px;
    margin-bottom: 6px;
    color: var(--accent);
    background: color-mix(in srgb, var(--accent) 12%, transparent);
  }

  h2 {
    font-size: 17px;
  }

  .notes {
    max-height: 160px;
    overflow-y: auto;
    margin-top: 6px;
    padding: 10px 12px;
    border-radius: 10px;
    background: var(--surface-2);
    font-size: 13px;
    color: var(--text-2);
    white-space: pre-wrap;
  }

  .progress {
    display: grid;
    gap: 8px;
    margin-top: 12px;
  }

  .actions {
    justify-content: flex-end;
    margin-top: 14px;
  }

  .failed {
    color: var(--no);
  }
</style>
