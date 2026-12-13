import { SvelteMap } from "svelte/reactivity";
import { call } from "./api";
import type { Model } from "./types";

/** Who made the original model behind a downloaded repository, once Hugging Face has told us. */
const makers = new SvelteMap<string, string>();
const asked = new Set<string>();

/** Undefined while unknown: still loading, offline, or a file with no repository. */
export function makerOf(repo: string): string | undefined {
  if (repo && !asked.has(repo)) {
    asked.add(repo);
    call<Model>("hf_details", { id: repo }).then(
      (m) => makers.set(repo, m.maker),
      () => {},
    );
  }
  return makers.get(repo);
}
