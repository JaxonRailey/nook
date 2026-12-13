<script lang="ts">
  import Icon from "./Icon.svelte";
  import { t } from "./i18n";

  // What a model can do, as small colored icons with a tooltip.
  let { model }: { model: { reasoning: boolean | null; vision: boolean; tools: boolean | null } } = $props();
</script>

<span class="caps">
  {#if model.reasoning}<span class="cap reasoning" title={t("f_reasoning")}><Icon name="bulb" size={13} /></span>{/if}
  {#if model.vision}<span class="cap vision" title={t("f_vision")}><Icon name="eye" size={13} /></span>{/if}
  {#if model.tools}<span class="cap tools" title={t("f_tools")}><Icon name="wrench" size={13} /></span>{/if}
</span>

<style>
  .caps {
    display: inline-flex;
    gap: 4px;
  }
</style>
