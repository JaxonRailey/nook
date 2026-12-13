<script lang="ts">
  import Icon from "../lib/Icon.svelte";
  import { t } from "../lib/i18n";
  import { app } from "../lib/state.svelte";
  import Discover from "./Discover.svelte";
  import Library from "./Library.svelte";

  const pending = $derived(app.downloads.filter((d) => d.state !== "done").length);
</script>

<div class="models">
  <div class="head">
    <h1 class="grow">{t("models")}</h1>
    <div class="seg" role="tablist">
      <button role="tab" aria-selected={app.modelsTab === "library"} class:on={app.modelsTab === "library"} onclick={() => (app.modelsTab = "library")}>
        <Icon name="layers" size={14} />{t("tab_downloaded")}
        {#if app.library.length + pending}<span class="n">{app.library.length + pending}</span>{/if}
      </button>
      <button role="tab" aria-selected={app.modelsTab === "discover"} class:on={app.modelsTab === "discover"} onclick={() => (app.modelsTab = "discover")}>
        <Icon name="search" size={14} />{t("tab_discover")}
      </button>
    </div>
  </div>
  <div class="body">
    {#if app.modelsTab === "library"}<Library />{:else}<Discover />{/if}
  </div>
</div>

<style>
  .models {
    display: flex;
    flex-direction: column;
    height: 100%;
  }

  .head {
    display: flex;
    align-items: center;
    gap: 20px;
    padding: 18px 24px 14px;
  }

  .seg button {
    min-width: 116px;
  }

  .n {
    padding: 0 6px;
    border-radius: 8px;
    font-size: 11px;
    line-height: 16px;
    background: var(--surface-3);
    color: var(--text-2);
  }

  .body {
    flex: 1;
    min-height: 0;
    border-top: 1px solid var(--border);
  }
</style>
