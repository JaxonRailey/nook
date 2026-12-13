<script lang="ts">
  import { onMount } from "svelte";
  import Avatar from "../lib/Avatar.svelte";
  import { call } from "../lib/api";
  import Caps from "../lib/Caps.svelte";
  import { ago, bytes, compact, ctxLen, GB, int, paramCount } from "../lib/format";
  import Icon, { type IconName } from "../lib/Icon.svelte";
  import { errText, t, type Key } from "../lib/i18n";
  import { modalities, runnable } from "../lib/modality";
  import { app, DEFAULT_FILTERS, fileState, saveSettings, startDownload } from "../lib/state.svelte";
  import type { Compat, Filters, Modality, Model, SearchPage } from "../lib/types";

  const TRUSTED = new Set([
    "bartowski", "unsloth", "lmstudio-community", "ggml-org", "mradermacher", "thebloke", "quantfactory",
    "google", "microsoft", "meta-llama", "qwen", "mistralai", "deepseek-ai", "openai", "nvidia", "ibm-granite",
    "huggingfacetb", "nomic-ai", "liquidai", "tiiuae", "allenai", "apple",
  ]);
  const RANK: Record<Compat, number> = { great: 0, good: 1, tight: 2, no: 3 };

  // Slider stops. 0 always means "no limit".
  type SliderKey = "maxParams" | "maxGb" | "ctx" | "updated";
  const SLIDERS: { key: SliderKey; label: Key; stops: number[]; show: (v: number) => string }[] = [
    {
      key: "maxParams",
      label: "f_params_max",
      stops: [1, 2, 4, 8, 14, 20, 32, 70, 0],
      show: (v) => t("f_params_upto", { n: v }),
    },
    {
      key: "maxGb",
      label: "f_file_max",
      stops: [1, 2, 3, 4, 6, 8, 12, 16, 24, 32, 0],
      show: (v) => t("f_file_upto", { n: v }),
    },
    {
      key: "ctx",
      label: "f_ctx_min_l",
      stops: [0, 4096, 8192, 16384, 32768, 65536, 131072, 262144],
      show: (v) => ctxLen(v),
    },
    {
      key: "updated",
      label: "f_updated",
      stops: [0, 365, 180, 90, 30],
      show: (v) => t(`f_updated_${v}` as Key),
    },
  ];
  const TOGGLES: { key: "reasoning" | "vision" | "tools"; icon: IconName }[] = [
    { key: "reasoning", icon: "bulb" },
    { key: "vision", icon: "eye" },
    { key: "tools", icon: "wrench" },
  ];
  const TYPES: Modality[] = ["text", "image", "audio", "video"];
  // Chips match the start of a quantization name, so "Q4" covers Q4_0, Q4_K_M and so on.
  const QUANTS = ["IQ1", "IQ2", "IQ3", "IQ4", "TQ", "Q1", "Q2", "Q3", "Q4", "Q5", "Q6", "Q8", "F16", "BF16", "F32", "FP8", "MXFP4", "NVFP4"];
  const COMPAT: [Filters["compat"], Key][] = [
    ["", "f_all"],
    ["usable", "f_usable_short"],
    ["great", "f_great_short"],
  ];

  let search = $state("");
  // Hugging Face only serves results from the most downloaded or the most recent down. Every other order,
  // and both ascending directions, are applied here to the results loaded so far.
  type Sort = "downloads" | "lastModified" | "size" | "params";
  let sort = $state<Sort>("downloads");
  let ascending = $state(false);
  /** Models matching on the Hub, when it tells us. */
  let total = $state<number | null>(null);
  let scroller = $state<HTMLElement>();
  let sentinel = $state<HTMLElement>();
  /** Pages loaded in a row that added nothing visible: stops the infinite scroll from running away. */
  let barren = $state(0);
  let items = $state<Model[]>([]);
  let next = $state<string | null>(null);
  let loading = $state(false);
  let loadingMore = $state(false);
  let error = $state("");
  /** Id of the model whose versions are expanded under its row (accordion: one at a time). */
  let expanded = $state<string | null>(null);
  /** Per-model file details, fetched lazily. `null` = the request failed. */
  const details = $state<Record<string, Model | null>>({});

  const f = $derived(app.settings.filters);
  const activeFilters = $derived(
    (Object.keys(DEFAULT_FILTERS) as (keyof Filters)[]).filter((k) => {
      const value = f[k];
      return Array.isArray(value) ? value.length > 0 : value !== DEFAULT_FILTERS[k];
    }).length,
  );
  const visible = $derived.by(() => {
    const key: (m: Model) => number | null | undefined =
      sort === "params"
        ? (m) => m.params
        : sort === "size"
          ? (m) => m.est_size
          : sort === "lastModified"
            ? (m) => (m.updated ? Date.parse(m.updated) : null)
            : (m) => m.downloads;
    const dir = ascending ? 1 : -1;
    // Unknown values always go last.
    return items.filter(passes).sort((a, b) => {
      const x = key(a);
      const y = key(b);
      return x == null ? (y == null ? 0 : 1) : y == null ? -1 : (x - y) * dir;
    });
  });

  let requestId = 0;
  /** Tells the progress events of the running request apart from older ones. */
  let request = $state(0);
  const percent = $derived(app.searchProgress.request === request ? app.searchProgress.percent : 0);
  async function load(more = false) {
    const mine = ++requestId;
    loading = true;
    request = Date.now();
    loadingMore = more;
    error = "";
    if (!more) barren = 0;
    const before = visible.length;
    try {
      const page = await call<SearchPage>("hf_search", {
        query: { search, sort: serverSort(sort), kind: f.kind, language: f.language },
        cursor: more ? next : null,
        request,
      });
      if (mine !== requestId) return;
      if (!more) {
        total = page.total;
        scroller?.scrollTo({ top: 0 });
      }
      const known = new Set(more ? items.map((m) => m.id) : []);
      const fresh = page.items.filter((m) => !known.has(m.id));
      items = more ? [...items, ...fresh] : fresh;
      next = page.next;
      barren = more && visible.length === before ? barren + 1 : 0;
    } catch (e) {
      if (mine === requestId) error = errText(e);
    } finally {
      if (mine === requestId) {
        loading = false;
        requestAnimationFrame(fillViewport);
      }
    }
  }

  /** Infinite scroll: loads the next page while the end of the list is near the visible area. */
  function fillViewport() {
    if (!scroller || !sentinel || !next || loading || error || barren >= 3) return;
    if (sentinel.getBoundingClientRect().top < scroller.getBoundingClientRect().bottom + 800) void load(true);
  }

  const serverSort = (value: Sort) => (value === "lastModified" ? "lastModified" : "downloads");

  function setSort(value: Sort) {
    // Only a change of the order applied by Hugging Face needs a new search.
    const reload = serverSort(value) !== serverSort(sort);
    sort = value;
    // Sensible starting direction: most downloaded / newest first, smallest first for sizes.
    ascending = value === "size" || value === "params";
    if (reload) void load();
    else scroller?.scrollTo({ top: 0 });
  }

  /** Expands the row. This is the only moment the real file list is requested, one model at a time. */
  function open(m: Model) {
    expanded = expanded === m.id ? null : m.id;
    if (expanded === null || m.id in details) return;
    call<Model>("hf_details", { id: m.id }).then(
      (d) => (details[m.id] = d),
      () => (details[m.id] = null),
    );
  }

  let debounce: ReturnType<typeof setTimeout>;
  function onSearch() {
    clearTimeout(debounce);
    debounce = setTimeout(load, 350);
  }

  /** Stores a filter. Type and language are applied by Hugging Face, so they trigger a new search. */
  function setFilter<K extends keyof Filters>(key: K, value: Filters[K]) {
    app.settings.filters[key] = value;
    saveSettings();
    if (key === "kind" || key === "language") void load();
  }

  /** Adds or removes a value of a multiple choice filter. */
  function toggle<T extends string>(list: T[], value: T): T[] {
    return list.includes(value) ? list.filter((v) => v !== value) : [...list, value];
  }

  function resetFilters() {
    const server = f.kind !== "" || f.language !== "";
    Object.assign(app.settings.filters, DEFAULT_FILTERS);
    saveSettings();
    if (server) void load();
  }

  function bestCompat(d: Model): Compat | null {
    if (!d.files?.length) return null;
    return d.files.reduce<Compat>((best, file) => (RANK[file.compat] < RANK[best] ? file.compat : best), "no");
  }

  /** Unknown values never exclude a model; only a known mismatch does. */
  function passes(m: Model): boolean {
    if (f.reasoning && m.reasoning === false) return false;
    if (f.vision && !m.vision) return false;
    if (f.tools && m.tools === false) return false;
    if (f.maxParams && m.params != null && m.params > f.maxParams * 1.05e9) return false;
    if (f.ctx && m.context != null && m.context < f.ctx) return false;
    // FP16 and FP32 are other spellings of F16 and F32 (FP8 is its own format).
    if (f.quant.length && !m.quants.some((q) => f.quant.some((w) => q.replace(/^FP(?=16|32)/, "F").startsWith(w)))) return false;
    if (f.types.length && !modalities(m).some((x) => f.types.includes(x))) return false;
    if (f.uncensored && !m.uncensored) return false;
    if (f.trusted && !TRUSTED.has(m.author.toLowerCase())) return false;
    if (f.updated && m.updated && Date.now() - new Date(m.updated).getTime() > f.updated * 86_400_000) return false;
    if (f.maxGb && m.min_size != null && m.min_size > f.maxGb * GB) return false;
    if (f.compat && m.compat && (f.compat === "great" ? m.compat !== "great" : m.compat === "no")) return false;
    return true;
  }

  onMount(() => void load());
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && (expanded = null)} />

{#snippet badge(level: Compat | null | undefined, pending: boolean)}
  {#if pending}
    <span class="badge loading"></span>
  {:else if level}
    <span class="badge c-{level}" title={t(`compat_${level}_tip` as Key)}>{t(`compat_${level}` as Key)}</span>
  {:else}
    <span class="badge c-unknown">{t("compat_unknown")}</span>
  {/if}
{/snippet}

<div class="discover">
  <div class="results" bind:this={scroller} onscroll={fillViewport}>
    <div class="searchbar">
      <div class="search">
        <Icon name="search" />
        <input
          bind:value={search}
          oninput={onSearch}
          placeholder={t("search_placeholder")}
          spellcheck="false"
          aria-label={t("search_placeholder")}
        />
        {#if loading}<span class="spinner faint"></span>{/if}
      </div>
      <select
        class="select sort"
        value={sort}
        onchange={(e) => setSort(e.currentTarget.value as Sort)}
        aria-label={t("sort_by")}
      >
        <option value="downloads">{t("sort_downloads")}</option>
        <option value="lastModified">{t("sort_date")}</option>
        <option value="size">{t("sort_size")}</option>
        <option value="params">{t("sort_params")}</option>
      </select>
      <button
        class="icon-btn dir"
        title={t(ascending ? "sort_asc" : "sort_desc")}
        aria-label={t(ascending ? "sort_asc" : "sort_desc")}
        onclick={() => ((ascending = !ascending), scroller?.scrollTo({ top: 0 }))}
      >
        <span class:flip={!ascending}><Icon name="up" size={16} /></span>
      </button>
    </div>

    {#if error}
      <div class="empty fill">
        <span class="glyph"><Icon name="x" size={22} /></span>
        <p class="selectable">{error}</p>
        <button class="btn" onclick={() => load()}>{t("retry")}</button>
      </div>
    {:else if loading && !loadingMore}
      <div class="empty fill" role="status" aria-live="polite">
        <!-- nothing to measure until Hugging Face starts answering -->
        {#if percent}
          <div class="bar progress" role="progressbar" aria-valuenow={percent} aria-valuemin="0" aria-valuemax="100">
            <i style="width:{percent}%"></i>
          </div>
          <p>{t("searching")} {percent}%</p>
        {:else}
          <span class="spinner big"></span>
          <p>{t("searching")}</p>
        {/if}
      </div>
    {:else if !visible.length}
      <div class="empty fill">
        <span class="glyph"><Icon name="search" size={22} /></span>
        <h2>{t("no_results_title")}</h2>
        <p>{t("no_results_sub")}</p>
        {#if activeFilters}<button class="btn" onclick={resetFilters}>{t("reset")}</button>{/if}
      </div>
    {:else}
      <div class="legend small muted">
        <span class="grow">{t("compat_est")}</span>
        {#each ["great", "good", "tight", "no"] as const as level}
          <span class="c-{level}"><i></i>{t(`compat_${level}`)}</span>
        {/each}
      </div>
      <div class="cols label-caps">
        <span>
          {t("col_model")}
          <span class="count">· {t("results_total", { n: int(visible.length), m: int(total ?? items.length) })}</span>
        </span>
        <span>{t("col_params")}</span>
        <span>{t("col_file")}</span>
        <span>{t("col_caps")}</span>
      </div>
      <div class="list">
        {#each visible as m (m.id)}
          {@const isOpen = expanded === m.id}
          {@const d = details[m.id]}
          <!-- a memory estimate means nothing for a model the engine cannot run -->
          {@const usable = runnable(m)}
          {@const compat = usable ? m.compat : null}
          <div class="item" class:open={isOpen}>
          <button
            class="rowm c-{compat ?? 'unknown'}"
            aria-expanded={isOpen}
            title={compat ? `${t(`compat_${compat}`)} · ${t(`compat_${compat}_tip`)}` : t(usable ? "compat_unknown" : "unsupported_note")}
            onclick={() => open(m)}
          >
            <span class="who">
              <Avatar name={m.maker} />
              <span class="names">
                <span class="name ellipsis">{m.name.replace(/[-_]GGUF$/i, "")}</span>
                <span class="sub ellipsis">
                  {#if !usable}<span class="unsupported">{t("unsupported_tag")}</span> · {/if}
                  {m.author} · <Icon name="download" size={11} />
                  {compact(m.downloads)}{m.updated ? ` · ${ago(m.updated)}` : ""}
                </span>
              </span>
            </span>
            <span class="num">{m.params ? paramCount(m.params) : "—"}</span>
            <span class="rec">
              {#if m.est_size}
                <span class="num">~{bytes(m.est_size)}</span>
                <span class="sub">{m.est_quant}</span>
              {:else}
                <span class="sub">—</span>
              {/if}
            </span>
            <span class="caps-cell">
              <Caps model={m} />
              <span class="chev" class:flip={!isOpen}><Icon name="up" size={14} /></span>
            </span>
          </button>
          {#if isOpen}
            <div class="panel">
              <div class="row">
                {#if usable}{@render badge(d ? bestCompat(d) : null, d === undefined)}{/if}
                {#if m.gated}<span class="tag">{t("gated")}</span>{/if}
                {#if m.context}<span class="muted small">{t("f_ctx")}: {ctxLen(m.context)}</span>{/if}
                {#if m.arch}<span class="muted small">Arch: {m.arch}</span>{/if}
                {#if m.license}<span class="muted small">{t("f_license")}: {m.license}</span>{/if}
              </div>
              {#if m.gated}<p class="note small">{t("gated_note")}</p>{/if}
              {#if !usable}<p class="note small">{t("unsupported_note")}</p>{/if}
              {#if d?.mmproj}<p class="note small">{t("vision_note", { n: bytes(d.mmproj.size) })}</p>{/if}

              {#if d === undefined}
                <div class="empty"><span class="spinner"></span></div>
              {:else if !d?.files?.length}
                <p class="muted small">{d === null ? t("compat_unknown") : t("no_files")}</p>
              {:else}
                <div class="files">
                  {#each d.files as file, i (file.name)}
                    {@const st = fileState(d.id, file.name)}
                    <div class="file" class:rec={usable && i === d.recommended}>
                      <div class="grow">
                        <div class="row">
                          <span class="quant">{file.quant ?? "GGUF"}</span>
                          <span class="muted">{bytes(file.size)}</span>
                          {#if usable && i === d.recommended}<span class="tag accent">{t("recommended")}</span>{/if}
                        </div>
                        <div class="small faint ellipsis" title={t("needs", { n: bytes(file.need) })}>
                          {#if usable}<span class="est c-{file.compat}">{t(`compat_${file.compat}` as Key)}</span> · {/if}{file.name}
                        </div>
                        {#if st && st !== "local"}
                          <div class="bar" style="margin-top:6px">
                            <i style="width:{st.total ? (st.done / st.total) * 100 : 0}%"></i>
                          </div>
                        {/if}
                      </div>
                      {#if st === "local"}
                        <span class="state" title={t("downloaded")} aria-label={t("downloaded")}><Icon name="check" size={16} /></span>
                      {:else if st}
                        <span class="state small muted">{st.total ? Math.round((st.done / st.total) * 100) : 0}%</span>
                      {:else}
                        <button
                          class="btn sm dl"
                          class:primary={usable && i === d.recommended}
                          title={t("download")}
                          aria-label={t("download")}
                          onclick={() => startDownload(d, file)}
                        >
                          <Icon name="download" size={15} />
                        </button>
                      {/if}
                    </div>
                  {/each}
                </div>
              {/if}
            </div>
          {/if}
          </div>
        {/each}
      </div>
      <div class="more" bind:this={sentinel}>
        {#if loading}
          <span class="row small muted">
            <span class="spinner faint"></span>
            {#if percent}{percent}%{/if}
          </span>
        {:else if next && barren >= 3}
          <button class="btn" onclick={() => ((barren = 0), load(true))}>{t("load_more")}</button>
        {/if}
      </div>
    {/if}
  </div>

  <aside>
    <div class="row fhead">
      <h2 class="grow">{t("filters")}</h2>
      {#if activeFilters}
        <button class="clear" onclick={resetFilters}>{t("reset")} · {activeFilters}</button>
      {/if}
    </div>

    <section>
      <div class="label-caps">{t("f_compat")}</div>
      <div class="seg wide">
        {#each COMPAT as [value, label]}
          <button class:on={f.compat === value} onclick={() => setFilter("compat", value)}>{t(label)}</button>
        {/each}
      </div>
    </section>

    <section>
      <div class="label-caps">{t("f_type")}</div>
      <div class="chips">
        {#each TYPES as type (type)}
          <button class="chip" class:on={f.types.includes(type)} aria-pressed={f.types.includes(type)} onclick={() => setFilter("types", toggle(f.types, type))}>
            {t(`f_type_${type}`)}
          </button>
        {/each}
      </div>
      {#if f.types.some((x) => x !== "text")}
        <p class="hint small muted">{t("f_type_hint")}</p>
      {/if}
    </section>

    <section>
      <div class="label-caps">{t("f_caps")}</div>
      {#each TOGGLES as tg (tg.key)}
        <label class="toggle">
          <span class="cap {tg.key}"><Icon name={tg.icon} size={13} /></span>
          <span class="grow">{t(`f_${tg.key}`)}</span>
          <input class="switch" type="checkbox" checked={f[tg.key]} onchange={(e) => setFilter(tg.key, e.currentTarget.checked)} />
        </label>
      {/each}
    </section>

    <section class="sliders">
      {#each SLIDERS as s (s.key)}
        {@const i = Math.max(0, s.stops.indexOf(f[s.key]))}
        <label class="slider">
          <span class="row">
            <span class="grow">{t(s.label)}</span>
            <span class="value" class:set={f[s.key] !== 0}>{f[s.key] ? s.show(f[s.key]) : t("f_any")}</span>
          </span>
          <input
            class="fill"
            type="range"
            min="0"
            max={s.stops.length - 1}
            step="1"
            value={i}
            style="--p:{(i / (s.stops.length - 1)) * 100}%"
            oninput={(e) => setFilter(s.key, s.stops[+e.currentTarget.value])}
          />
        </label>
      {/each}
    </section>

    <section>
      <div class="label-caps">{t("f_quant")}</div>
      <div class="chips">
        {#each QUANTS as q (q)}
          <button class="chip" class:on={f.quant.includes(q)} aria-pressed={f.quant.includes(q)} onclick={() => setFilter("quant", toggle(f.quant, q))}>
            {q}
          </button>
        {/each}
      </div>
    </section>

    <section class="selects">
      <label>
        <span class="label-caps">{t("f_kind")}</span>
        <select class="select" value={f.kind} onchange={(e) => setFilter("kind", e.currentTarget.value as Filters["kind"])}>
          <option value="">{t("f_all")}</option>
          <option value="chat">{t("f_kind_chat")}</option>
          <option value="code">{t("f_kind_code")}</option>
          <option value="embedding">{t("f_kind_embedding")}</option>
        </select>
      </label>
      <label>
        <span class="label-caps">{t("f_language")}</span>
        <select class="select" value={f.language} onchange={(e) => setFilter("language", e.currentTarget.value)}>
          <option value="">{t("f_any")}</option>
          <option value="it">{t("f_lang_it")}</option>
          <option value="en">{t("f_lang_en")}</option>
          <option value="multilingual">{t("f_lang_multi")}</option>
        </select>
      </label>
    </section>

    <section>
      <label class="toggle" title={t("f_uncensored_tip")}>
        <span class="grow">{t("f_uncensored")}</span>
        <input class="switch" type="checkbox" checked={f.uncensored} onchange={(e) => setFilter("uncensored", e.currentTarget.checked)} />
      </label>
      <label class="toggle">
        <span class="grow">{t("f_trusted")}</span>
        <input class="switch" type="checkbox" checked={f.trusted} onchange={(e) => setFilter("trusted", e.currentTarget.checked)} />
      </label>
    </section>
  </aside>
</div>

<style>
  .discover {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 344px;
    height: 100%;
  }

  /* ---- filter sidebar ---- */
  aside {
    overflow-y: auto;
    padding: 16px 20px 24px 18px;
    border-left: 1px solid var(--border);
    background: color-mix(in srgb, var(--surface-2) 45%, var(--surface));
  }

  .fhead {
    min-height: 28px;
  }

  .clear {
    height: 24px;
    padding: 0 9px;
    border-radius: 999px;
    font-size: 12px;
    font-weight: 600;
    color: var(--accent);
    background: color-mix(in srgb, var(--accent) 11%, transparent);
  }

  .clear:hover {
    background: color-mix(in srgb, var(--accent) 20%, transparent);
  }

  section {
    display: grid;
    gap: 8px;
    padding: 16px 0;
    border-bottom: 1px solid var(--border);
  }

  section:last-child {
    border-bottom: 0;
  }

  .seg.wide {
    display: flex;
  }

  .seg.wide button {
    padding: 0 6px;
  }

  .toggle {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 30px;
    font-size: 13.5px;
    cursor: pointer;
  }

  .sliders {
    gap: 18px;
  }

  .slider {
    display: grid;
    gap: 10px;
    font-size: 13.5px;
  }

  .value {
    font-size: 12.5px;
    color: var(--text-3);
  }

  .value.set {
    font-weight: 600;
    color: var(--accent);
  }

  .hint {
    margin: 0;
  }

  .unsupported {
    font-weight: 600;
    color: var(--tight);
  }

  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }

  .chips .chip {
    height: 26px;
    padding: 0 10px;
  }

  .selects {
    gap: 12px;
  }

  .selects label {
    display: grid;
    gap: 6px;
  }

  .selects .select {
    height: 34px;
    font-size: 13.5px;
  }

  /* ---- results ---- */
  .results {
    display: flex;
    flex-direction: column;
    overflow-y: auto;
    padding: 16px 20px 32px;
    container-type: inline-size;
  }

  .searchbar {
    flex: none;
    display: flex;
    gap: 10px;
    margin-bottom: 14px;
  }

  .search {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 10px;
    height: 40px;
    padding: 0 14px;
    border: 1px solid var(--border-strong);
    border-radius: 12px;
    background: var(--surface);
    color: var(--text-3);
    transition: border-color 0.12s, box-shadow 0.12s;
  }

  .search:focus-within {
    border-color: var(--accent);
    box-shadow: 0 0 0 3px color-mix(in srgb, var(--accent) 18%, transparent);
  }

  .search input {
    flex: 1;
    min-width: 0;
    border: 0;
    outline: 0;
    background: none;
    color: var(--text);
    font-size: 14px;
  }

  .sort {
    width: auto;
    height: 40px;
    border-radius: 12px;
  }

  .cols,
  .rowm {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 64px 84px 112px;
    align-items: center;
    gap: 12px;
    padding: 0 12px;
  }

  .cols {
    height: 30px;
    white-space: nowrap;
  }

  .cols span {
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .end {
    justify-self: end;
  }

  .count {
    font-weight: 500;
    text-transform: none;
    letter-spacing: 0;
  }

  .list {
    display: grid;
    border-top: 1px solid var(--border);
  }

  .item {
    border-bottom: 1px solid var(--border);
    /* thousands of rows: let the browser skip the ones off screen */
    content-visibility: auto;
    contain-intrinsic-size: auto 62px;
  }

  .item.open {
    background: color-mix(in srgb, var(--accent) 4%, var(--surface-2));
  }

  .item.open .rowm {
    background: color-mix(in srgb, var(--accent) 7%, transparent);
  }

  .panel {
    display: grid;
    gap: 10px;
    padding: 6px 12px 16px 24px;
  }

  .panel .note {
    margin: 0;
  }

  .caps-cell {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding-right: 8px;
  }

  .chev {
    display: grid;
    color: var(--text-3);
    transition: transform 0.15s;
  }

  .chev.flip {
    transform: rotate(180deg);
  }

  .rowm {
    position: relative;
    width: 100%;
    min-height: 62px;
    text-align: left;
    transition: background 0.1s;
  }

  /* Compatibility is shown only as a colored bar on the left edge of the row. */
  .rowm::before {
    content: "";
    position: absolute;
    left: 0;
    top: 9px;
    bottom: 9px;
    width: 4px;
    border-radius: 4px;
    background: var(--c);
  }

  .rowm.c-unknown::before {
    background: var(--border-strong);
  }

  .rowm .who {
    padding-left: 6px;
  }

  .sub :global(svg) {
    vertical-align: -1px;
  }

  .legend {
    display: flex;
    justify-content: flex-end;
    gap: 14px;
    margin-bottom: 4px;
  }

  .legend span:not(.grow) {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }

  .legend i {
    width: 4px;
    height: 12px;
    border-radius: 4px;
    background: var(--c);
  }

  .dir {
    width: 40px;
    height: 40px;
    border: 1px solid var(--border-strong);
    border-radius: 12px;
  }

  .dir span {
    display: grid;
    transition: transform 0.15s;
  }

  .dir .flip {
    transform: rotate(180deg);
  }

  .rowm:hover {
    background: var(--surface-2);
  }

  .who {
    display: flex;
    align-items: center;
    gap: 12px;
    min-width: 0;
  }

  .names {
    display: grid;
    min-width: 0;
  }

  .name {
    font-weight: 600;
    font-size: 14px;
  }

  .sub {
    font-size: 12px;
    color: var(--text-3);
  }

  .num {
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }

  .rec {
    display: grid;
    line-height: 1.3;
  }

  .pop {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-variant-numeric: tabular-nums;
  }

  /* placeholders (searching, no results, error) take all the height left under the search bar */
  .empty.fill {
    flex: 1;
    align-content: center;
    padding: 24px;
  }

  .bar.progress {
    width: min(320px, 80%);
    justify-self: center;
  }

  .spinner.big {
    width: 30px;
    height: 30px;
    border-width: 3px;
    color: var(--accent);
  }

  .more {
    display: grid;
    place-items: center;
    min-height: 64px;
  }

  .note {
    margin-top: 12px;
    padding: 9px 12px;
    border-radius: 10px;
    color: var(--text-2);
    background: var(--surface-2);
  }

  /* Versions hang off the model with a rail, so they read as children of the row above. */
  .files {
    display: grid;
    gap: 6px;
    margin-left: 14px;
    padding-left: 16px;
    border-left: 2px solid color-mix(in srgb, var(--accent) 35%, var(--border-strong));
  }

  .file {
    display: flex;
    align-items: center;
    gap: 12px;
    position: relative;
    padding: 10px 12px;
    border: 1px solid var(--border);
    border-radius: 11px;
    background: var(--surface);
  }

  /* short connector from the rail to each version */
  .file::before {
    content: "";
    position: absolute;
    left: -18px;
    top: 50%;
    width: 16px;
    border-top: 2px solid color-mix(in srgb, var(--accent) 35%, var(--border-strong));
  }

  .file.rec {
    border-color: color-mix(in srgb, var(--accent) 50%, transparent);
    background: color-mix(in srgb, var(--accent) 5%, transparent);
  }

  .quant {
    font-weight: 700;
  }

  .state {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 5px;
    min-width: 34px;
    height: 34px;
    font-weight: 600;
    color: var(--great);
  }

  .state.muted {
    color: var(--text-2);
  }

  .file .dl {
    width: 34px;
    height: 34px;
    padding: 0;
    justify-content: center;
  }

  .est {
    font-weight: 600;
    color: var(--c);
  }
</style>
