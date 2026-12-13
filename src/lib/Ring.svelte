<script lang="ts">
  // A circle whose border fills up as `value` (0–100) grows.
  let { value, size = 20, stroke = 4, label = false }: { value: number; size?: number; stroke?: number; label?: boolean } = $props();
  const p = $derived(Math.max(0, Math.min(100, Math.round(value))));
</script>

<span class="wrap" style="--size:{size}px" role="progressbar" aria-valuemin="0" aria-valuemax="100" aria-valuenow={p}>
  <span class="arc" style="--p:{p};--stroke:{stroke}px"></span>
  {#if label}<span class="text">{p}%</span>{/if}
</span>

<style>
  .wrap {
    position: relative;
    display: inline-grid;
    place-items: center;
    width: var(--size);
    height: var(--size);
    flex: none;
  }

  .arc {
    position: absolute;
    inset: 0;
    border-radius: 50%;
    background: conic-gradient(var(--accent) calc(var(--p) * 1%), var(--surface-3) 0);
    mask: radial-gradient(farthest-side, transparent calc(100% - var(--stroke)), #000 calc(100% - var(--stroke) + 0.5px));
  }

  .text {
    font-size: calc(var(--size) * 0.22);
    font-weight: 700;
    font-variant-numeric: tabular-nums;
  }
</style>
