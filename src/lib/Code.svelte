<script lang="ts">
  import { highlight } from "./highlight";

  let { code, lang }: { code: string; lang: string } = $props();
  const html = $derived(highlight(code, lang));
</script>

<pre class="code selectable"><code>{@html html}</code></pre>

<style>
  .code {
    margin: 0;
    padding: 14px 16px;
    overflow-x: auto;
    font: 12.5px/1.6 var(--mono);
    color: var(--text);
    tab-size: 2;
  }

  code {
    font: inherit;
    white-space: pre;
  }
</style>
