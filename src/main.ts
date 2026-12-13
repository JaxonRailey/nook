import { mount } from "svelte";
import "./app.css";
import { call } from "./lib/api";
import { setLang } from "./lib/i18n";
import type { Settings } from "./lib/types";

// A desktop app should not show the browser context menu (text fields keep theirs for copy/paste).
window.addEventListener("contextmenu", (e) => {
  if (!(e.target as HTMLElement).closest("input, textarea, .selectable")) e.preventDefault();
});

// The language is applied before the rest of the app is loaded: some modules (dates, numbers)
// read it once when they start.
void (async () => {
  const pref = await call<Settings>("get_settings").then((s) => s.language).catch(() => "auto");
  setLang(pref);
  const { default: App } = await import("./App.svelte");
  mount(App, { target: document.getElementById("app")! });
})();
