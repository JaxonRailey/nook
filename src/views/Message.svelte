<script lang="ts">
  import { duration, int } from "../lib/format";
  import Icon from "../lib/Icon.svelte";
  import { t } from "../lib/i18n";
  import { render } from "../lib/md";
  import type { Msg } from "../lib/types";

  let { msg, streaming, onregenerate }: { msg: Msg; streaming: boolean; onregenerate?: () => void } = $props();

  // Some templates leave the thoughts inline as <think>…</think>: split them out here.
  const parts = $derived.by(() => {
    let reasoning = msg.reasoning ?? "";
    let content = msg.content;
    if (!reasoning && content.startsWith("<think>")) {
      const end = content.indexOf("</think>");
      reasoning = content.slice(7, end < 0 ? undefined : end).trim();
      content = end < 0 ? "" : content.slice(end + 8).trimStart();
    }
    return { reasoning, content };
  });
  const html = $derived(render(parts.content));
  const thinking = $derived(streaming && !parts.content && !msg.tools?.length);

  let open = $state(false);
  let copied = $state(false);

  function copy() {
    void navigator.clipboard.writeText(parts.content);
    copied = true;
    setTimeout(() => (copied = false), 1200);
  }
</script>

{#if msg.role === "user"}
  <div class="msg user">
    <div class="bubble selectable">
      {#if msg.images}
        <div class="imgs">
          {#each msg.images as src}<img {src} alt="" />{/each}
        </div>
      {/if}
      {#if msg.files}
        <div class="files">
          {#each msg.files as file}
            <span class="file"><Icon name="file" size={13} />{file.name}</span>
          {/each}
        </div>
      {/if}
      {msg.content}
    </div>
  </div>
{:else}
  <div class="msg">
    {#if parts.reasoning}
      <div class="think">
        <button class="think-head" aria-expanded={open || thinking} onclick={() => (open = !open)}>
          {#if thinking}
            <span class="spinner"></span>{t("thinking")}
          {:else}
            <Icon name="bulb" size={14} />{t("thought")}
          {/if}
          <span class="chev" class:open={open || thinking}><Icon name="chevron" size={14} /></span>
        </button>
        {#if open || thinking}
          <div class="think-body selectable">{parts.reasoning}</div>
        {/if}
      </div>
    {/if}

    {#if msg.tools?.length}
      <div class="calls">
        {#each msg.tools as c, i (i)}
          <span class="call" title={c.result ?? ""}>
            {#if c.result === undefined}<span class="spinner"></span>{:else}<Icon name={c.name.startsWith("web") ? "globe" : "wrench"} size={13} />{/if}
            {c.result === undefined ? t("tool_calling") : t("tool_used")}
            <code>{c.name}</code>
          </span>
        {/each}
      </div>
    {/if}

    {#if parts.content}
      <div class="md selectable">{@html html}</div>
    {:else if streaming && !parts.reasoning}
      <div class="dots" aria-label={t("thinking")}><i></i><i></i><i></i></div>
    {/if}

    {#if msg.error}
      <div class="error selectable">{msg.error}</div>
    {/if}

    {#if !streaming && msg.stats}
      {@const s = msg.stats}
      <div class="meta">
        {#if s.prompt != null}<span title={t("stat_prompt")}>↑ {int(s.prompt)}</span>{/if}
        {#if s.completion != null}<span title={t("stat_completion")}>↓ {int(s.completion)} token</span>{/if}
        <span title={t("stat_time")}><Icon name="clock" size={12} />{duration(s.ms)}</span>
        {#if s.tps}<span title={t("stat_speed")}>{s.tps.toFixed(1)} tok/s</span>{/if}
        <span class="grow"></span>
        {#if parts.content}
          <button class="icon-btn" title={t("copy")} aria-label={t("copy")} onclick={copy}>
            <Icon name={copied ? "check" : "copy"} size={14} />
          </button>
        {/if}
        {#if onregenerate}
          <button class="icon-btn" title={t("regenerate")} aria-label={t("regenerate")} onclick={onregenerate}>
            <Icon name="refresh" size={14} />
          </button>
        {/if}
      </div>
    {/if}
  </div>
{/if}

<style>
  .calls {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-bottom: 8px;
  }

  .call {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 24px;
    padding: 0 10px;
    border-radius: 999px;
    font-size: 12px;
    color: var(--text-2);
    background: var(--surface-2);
  }

  .call code {
    font-size: 11.5px;
    color: var(--text);
  }

  .msg {
    display: flex;
    flex-direction: column;
    gap: 10px;
    min-width: 0;
  }

  .user {
    align-items: flex-end;
  }

  .bubble {
    max-width: 82%;
    padding: 10px 14px;
    border-radius: 16px 16px 4px 16px;
    background: var(--surface-2);
    border: 1px solid var(--border);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  .imgs {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-bottom: 8px;
  }

  .imgs img {
    max-width: 220px;
    max-height: 180px;
    border-radius: 10px;
    display: block;
  }

  .files {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-bottom: 8px;
    white-space: normal;
  }

  .files:last-child,
  .imgs:last-child {
    margin-bottom: 0;
  }

  .file {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 26px;
    padding: 0 9px;
    border-radius: 7px;
    font-size: 12.5px;
    font-weight: 500;
    background: var(--surface);
    border: 1px solid var(--border);
  }

  .think {
    border: 1px solid var(--border);
    border-radius: 12px;
    background: var(--surface-2);
    overflow: hidden;
  }

  .think-head {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    height: 34px;
    padding: 0 12px;
    font-size: 12.5px;
    font-weight: 600;
    color: var(--text-2);
  }

  .think-head:hover {
    color: var(--text);
  }

  .chev {
    margin-left: auto;
    display: grid;
    transition: transform 0.15s;
  }

  .chev.open {
    transform: rotate(180deg);
  }

  .think-body {
    padding: 2px 14px 12px;
    font-size: 13px;
    line-height: 1.55;
    color: var(--text-2);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    max-height: 260px;
    overflow-y: auto;
  }

  .error {
    padding: 9px 12px;
    border-radius: 10px;
    font-size: 13px;
    color: var(--no);
    background: color-mix(in srgb, var(--no) 10%, transparent);
  }

  .meta {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 26px;
    font-size: 12px;
    color: var(--text-3);
    font-variant-numeric: tabular-nums;
  }

  .meta span {
    display: inline-flex;
    align-items: center;
    gap: 4px;
  }

  .meta .icon-btn {
    width: 26px;
    height: 26px;
    margin-left: -8px;
  }

  .dots {
    display: flex;
    gap: 5px;
    padding: 8px 2px;
  }

  .dots i {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--text-3);
    animation: pulse 1s ease-in-out infinite;
  }

  .dots i:nth-child(2) {
    animation-delay: 0.15s;
  }

  .dots i:nth-child(3) {
    animation-delay: 0.3s;
  }

  /* ---- rendered markdown ---- */
  .md {
    line-height: 1.65;
    overflow-wrap: anywhere;
  }

  .md :global(> :first-child) {
    margin-top: 0;
  }

  .md :global(> :last-child) {
    margin-bottom: 0;
  }

  .md :global(p),
  .md :global(ul),
  .md :global(ol),
  .md :global(blockquote),
  .md :global(table) {
    margin: 0 0 12px;
  }

  .md :global(h1),
  .md :global(h2),
  .md :global(h3),
  .md :global(h4) {
    margin: 20px 0 8px;
    font: 600 16px/1.35 var(--font-display);
  }

  .md :global(h1) {
    font-size: 19px;
  }

  .md :global(ul),
  .md :global(ol) {
    padding-left: 22px;
  }

  .md :global(li) {
    margin: 3px 0;
  }

  .md :global(a) {
    color: var(--accent);
    text-decoration: underline;
    text-underline-offset: 2px;
    cursor: pointer;
  }

  .md :global(blockquote) {
    padding: 2px 14px;
    border-left: 3px solid var(--border-strong);
    color: var(--text-2);
  }

  .md :global(hr) {
    border: 0;
    border-top: 1px solid var(--border);
    margin: 18px 0;
  }

  .md :global(code) {
    font: 12.5px var(--mono);
    font-variant-ligatures: none;
    padding: 2px 5px;
    border-radius: 5px;
    background: var(--surface-2);
    border: 1px solid var(--border);
  }

  .md :global(.codeblock) {
    margin: 0 0 12px;
    border: 1px solid var(--border);
    border-radius: 10px;
    overflow: hidden;
    background: var(--surface-2);
  }

  .md :global(.codehead) {
    display: flex;
    justify-content: space-between;
    align-items: center;
    height: 30px;
    padding: 0 6px 0 12px;
    font-size: 11.5px;
    color: var(--text-3);
    border-bottom: 1px solid var(--border);
  }

  .md :global(.codehead button) {
    padding: 3px 8px;
    border-radius: 6px;
    font-size: 11.5px;
    color: var(--text-2);
  }

  .md :global(.codehead button:hover) {
    background: var(--surface-3);
    color: var(--text);
  }

  .md :global(pre) {
    margin: 0;
    padding: 12px 14px;
    overflow-x: auto;
  }

  .md :global(pre code) {
    padding: 0;
    border: 0;
    background: none;
    line-height: 1.55;
  }

  .md :global(table) {
    border-collapse: collapse;
    display: block;
    overflow-x: auto;
    font-size: 13px;
  }

  .md :global(th),
  .md :global(td) {
    padding: 6px 12px;
    border: 1px solid var(--border);
    text-align: left;
  }

  .md :global(th) {
    background: var(--surface-2);
    font-weight: 600;
  }

  .md :global(img) {
    max-width: 100%;
  }
</style>
