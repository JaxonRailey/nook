<script module lang="ts">
  import { SvelteMap } from "svelte/reactivity";
  import { call } from "./api";
  import { app } from "./state.svelte";

  /** Logos found so far, kept while the app runs. null = this account has none. */
  const logos = new SvelteMap<string, string | null>();
  const waiting: string[] = [];
  const asked = new Set<string>();
  let running = 0;

  // A few at a time: a long list must not turn into a burst of requests.
  function pump() {
    while (running < 4 && waiting.length) {
      const name = waiting.shift()!;
      running++;
      call<string | null>("hf_avatar", { name })
        .then(
          (url) => void logos.set(name, url),
          () => void asked.delete(name),
        )
        .finally(() => {
          running--;
          pump();
        });
    }
  }

  function want(name: string) {
    if (!name || asked.has(name)) return;
    asked.add(name);
    waiting.push(name);
    pump();
  }
</script>

<script lang="ts">
  // The logo of whoever made a model; their initial on a colored tile until (or unless) there is one.
  // `pending`: the name is only a stand-in for the initial, so no logo is asked for it.
  let { name, pending = false }: { name: string; pending?: boolean } = $props();

  let broken = $state(false);
  // Nothing is asked for while logos are turned off in the settings.
  const plain = $derived(pending || !app.settings.logos);
  const logo = $derived(broken || plain ? null : logos.get(name));

  function hue(text: string): number {
    let h = 0;
    for (const c of text) h = (h * 31 + c.charCodeAt(0)) % 360;
    return h;
  }

  /** Asks for the logo only once the row comes near the screen. */
  function whenSeen(node: HTMLElement, who: string) {
    const observer = new IntersectionObserver(
      (entries) => {
        if (entries.some((e) => e.isIntersecting)) want(who);
      },
      { rootMargin: "200px" },
    );
    observer.observe(node);
    return {
      update(next: string) {
        who = next;
        broken = false;
        observer.unobserve(node);
        observer.observe(node);
      },
      destroy: () => observer.disconnect(),
    };
  }
</script>

<span class="avatar" class:logo style="--h:{hue(name)}" title={pending ? undefined : name} use:whenSeen={plain ? "" : name}>
  {#if logo}
    <img src={logo} alt="" onerror={() => (broken = true)} />
  {:else}
    {name[0]?.toUpperCase()}
  {/if}
</span>

<style>
  .avatar {
    display: grid;
    place-items: center;
    width: 34px;
    height: 34px;
    border-radius: 10px;
    overflow: hidden;
    flex: none;
    font: 700 15px var(--font-display);
    color: hsl(var(--h) 55% 40%);
    background: hsl(var(--h) 70% 50% / 0.14);
  }

  /* logos are often drawn for a white page */
  .avatar.logo {
    background: #fff;
  }

  img {
    width: 100%;
    height: 100%;
    object-fit: contain;
  }

  @media (prefers-color-scheme: dark) {
    .avatar {
      color: hsl(var(--h) 75% 75%);
    }
  }
</style>
