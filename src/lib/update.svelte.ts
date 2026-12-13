import { check, type Update } from "@tauri-apps/plugin-updater";
import { inTauri } from "./api";

// The updater reads the version JSON configured in src-tauri/tauri.conf.json (plugins.updater.endpoints).
export const upd = $state({
  status: "idle" as "idle" | "checking" | "available" | "none" | "error" | "downloading" | "failed",
  version: "",
  notes: "",
  /** 0..1 while downloading */
  progress: 0,
  dialog: false,
});

let pending: Update | null = null;

/** `manual` is false for the silent check at startup: failures are then ignored. */
export async function checkUpdate(manual: boolean) {
  if (!inTauri || upd.status === "checking" || upd.status === "downloading") return;
  upd.status = "checking";
  try {
    pending = await check();
    if (pending) {
      upd.version = pending.version;
      upd.notes = pending.body ?? "";
      upd.status = "available";
      upd.dialog = true;
    } else {
      upd.status = "none";
    }
  } catch {
    upd.status = manual ? "error" : "idle";
  }
}

/** Downloads the signed installer and runs it; on Windows the app closes itself to be replaced. */
export async function installUpdate() {
  if (!pending) return;
  upd.status = "downloading";
  upd.progress = 0;
  let total = 0;
  let received = 0;
  try {
    await pending.downloadAndInstall((e) => {
      if (e.event === "Started") total = e.data.contentLength ?? 0;
      else if (e.event === "Progress") {
        received += e.data.chunkLength;
        upd.progress = total ? received / total : 0;
      }
    });
  } catch {
    upd.status = "failed";
  }
}
