import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

/** Display name. The project name is not final: change it here and in src-tauri/tauri.conf.json. */
export const APP_NAME = "Nook";

export const inTauri = "__TAURI_INTERNALS__" in window;

/** Calls a Rust command. In a plain browser during development it falls back to sample data. */
export async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (inTauri) return invoke<T>(cmd, args);
  if (import.meta.env.DEV) return (await import("./mock")).mock(cmd, args) as T;
  throw new Error("backend unavailable");
}

export function on<T>(event: string, handler: (payload: T) => void) {
  if (inTauri) void listen<T>(event, (e) => handler(e.payload));
  // The sample data announces its events on the window.
  else if (import.meta.env.DEV) window.addEventListener(`mock:${event}`, (e) => handler((e as CustomEvent<T>).detail));
}
