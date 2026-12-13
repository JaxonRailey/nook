import { invoke } from "@tauri-apps/api/core";
import { call, on } from "./api";
import { errText, lang, t } from "./i18n";
import { toast } from "./state.svelte";

// Dictation: the microphone is recorded here, converted to a 16 kHz WAV and transcribed on this PC
// by the backend (whisper.cpp). The speech model is downloaded the first time.

const RATE = 16_000;
const MAX_SECONDS = 120;

export const voice = $state({
  state: "idle" as "idle" | "installing" | "recording" | "transcribing",
  /** 0..1 while the speech model downloads */
  progress: 0,
  seconds: 0,
});

on<[number, number]>("voice", ([done, total]) => (voice.progress = total ? done / total : 0));

let recorder: MediaRecorder | null = null;

/** Starts recording, or stops it and hands the transcription to `insert`. */
export async function toggleDictation(insert: (text: string) => void) {
  if (voice.state === "recording") {
    recorder?.stop();
    return;
  }
  if (voice.state !== "idle") return;

  try {
    if (!(await call<boolean>("voice_status"))) {
      voice.state = "installing";
      voice.progress = 0;
      await call("voice_install");
    }
  } catch (e) {
    voice.state = "idle";
    toast(errText(e));
    return;
  }

  let stream: MediaStream;
  try {
    stream = await navigator.mediaDevices.getUserMedia({ audio: true });
  } catch {
    voice.state = "idle";
    toast(t("voice_denied"));
    return;
  }

  const chunks: Blob[] = [];
  const timer = setInterval(() => {
    if (++voice.seconds >= MAX_SECONDS) recorder?.stop();
  }, 1000);
  recorder = new MediaRecorder(stream);
  recorder.ondataavailable = (e) => chunks.push(e.data);
  recorder.onstop = async () => {
    clearInterval(timer);
    stream.getTracks().forEach((track) => track.stop());
    recorder = null;
    voice.state = "transcribing";
    try {
      const wav = await toWav(new Blob(chunks));
      const text = await invoke<string>("voice_transcribe", wav, { headers: { lang } });
      if (text) insert(text);
      else toast(t("voice_nothing"));
    } catch (e) {
      toast(errText(e));
    } finally {
      voice.state = "idle";
    }
  };
  voice.seconds = 0;
  voice.state = "recording";
  recorder.start();
}

/** Decodes whatever the browser recorded and re-encodes it as 16-bit mono WAV at 16 kHz. */
async function toWav(recording: Blob): Promise<Uint8Array> {
  const decoder = new AudioContext();
  const audio = await decoder.decodeAudioData(await recording.arrayBuffer());
  void decoder.close();
  const offline = new OfflineAudioContext(1, Math.max(1, Math.ceil(audio.duration * RATE)), RATE);
  const source = offline.createBufferSource();
  source.buffer = audio;
  source.connect(offline.destination);
  source.start();
  const samples = (await offline.startRendering()).getChannelData(0);

  const view = new DataView(new ArrayBuffer(44 + samples.length * 2));
  const ascii = (offset: number, text: string) => [...text].forEach((c, i) => view.setUint8(offset + i, c.charCodeAt(0)));
  ascii(0, "RIFF");
  view.setUint32(4, 36 + samples.length * 2, true);
  ascii(8, "WAVEfmt ");
  view.setUint32(16, 16, true); // PCM header size
  view.setUint16(20, 1, true); // PCM
  view.setUint16(22, 1, true); // mono
  view.setUint32(24, RATE, true);
  view.setUint32(28, RATE * 2, true); // bytes per second
  view.setUint16(32, 2, true); // bytes per sample
  view.setUint16(34, 16, true); // bits per sample
  ascii(36, "data");
  view.setUint32(40, samples.length * 2, true);
  for (let i = 0; i < samples.length; i++) {
    const s = Math.max(-1, Math.min(1, samples[i]));
    view.setInt16(44 + i * 2, s < 0 ? s * 0x8000 : s * 0x7fff, true);
  }
  return new Uint8Array(view.buffer);
}
