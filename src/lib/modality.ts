import type { Modality, Model } from "./types";

/** Hub tasks llama.cpp is not made to run: media generation, speech and audio-only models. */
const UNSUPPORTED = new Set([
  "text-to-image", "image-to-image", "image-text-to-image", "text-to-video", "image-to-video",
  "image-text-to-video", "video-to-video", "image-to-3d", "text-to-speech", "text-to-audio",
  "audio-to-audio", "automatic-speech-recognition", "audio-classification", "voice-activity-detection",
]);

export const runnable = (m: Model) => !UNSUPPORTED.has(m.pipeline ?? "");

/** What a model reads or produces. Without a declared task it counts as a text model. */
export function modalities(m: Model): Modality[] {
  const task = m.pipeline ?? "";
  const omni = task === "any-to-any";
  const found: Modality[] = [];
  // Language models chat in text, whatever else they accept.
  if (runnable(m)) found.push("text");
  if (m.vision || omni || task.includes("image")) found.push("image");
  if (omni || /audio|speech|voice/.test(task)) found.push("audio");
  if (task.includes("video")) found.push("video");
  return found;
}
