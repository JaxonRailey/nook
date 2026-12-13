//! Dictation. Speech is transcribed on this PC by whisper.cpp; nothing is sent anywhere.
//! The program (~9 MB) and the speech model (~190 MB) are downloaded the first time it is used.

use crate::engine::find_file;
use futures_util::StreamExt;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::io::AsyncWriteExt;

const RELEASES: &str = "https://api.github.com/repos/ggml-org/whisper.cpp/releases?per_page=10";
const ASSET: &str = "whisper-bin-x64.zip";
/// Multilingual "small" model, quantized: good accuracy in Italian at a reasonable size.
const MODEL: &str = "ggml-small-q5_1.bin";
const MODEL_URL: &str = "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small-q5_1.bin";
const MODEL_SIZE: u64 = 190_085_487;
const MODEL_SHA256: &str = "ae85e4a935d7a567bd102fe55afc16bb595bdb618e11b2fc7591bc08120411bb";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn exe(dir: &Path) -> Option<PathBuf> {
    find_file(&dir.join("bin"), "whisper-cli.exe")
}

pub fn installed(dir: &Path) -> bool {
    exe(dir).is_some() && dir.join(MODEL).is_file()
}

async fn fetch(
    http: &reqwest::Client,
    url: &str,
    dest: &Path,
    done: &mut u64,
    on_progress: &impl Fn(u64),
    sha256: &str,
) -> Result<(), String> {
    let res = http
        .get(url)
        .header("User-Agent", "nook")
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|e| e.to_string())?;
    let mut file = tokio::fs::File::create(dest).await.map_err(|e| e.to_string())?;
    let mut stream = res.bytes_stream();
    let mut last = Instant::now();
    let mut hasher = Sha256::new();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| e.to_string())?;
        hasher.update(&chunk);
        file.write_all(&chunk).await.map_err(|e| e.to_string())?;
        *done += chunk.len() as u64;
        if last.elapsed() >= Duration::from_millis(200) {
            last = Instant::now();
            on_progress(*done);
        }
    }
    file.flush().await.map_err(|e| e.to_string())?;
    drop(file);
    if format!("{:x}", hasher.finalize()) != sha256.to_ascii_lowercase() {
        fs::remove_file(dest).ok();
        return Err("checksum mismatch".into());
    }
    Ok(())
}

/// Downloads whatever is missing. `on_progress(done, total)` in bytes.
pub async fn install(http: &reqwest::Client, dir: &Path, on_progress: impl Fn(u64, u64)) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let mut done = 0u64;

    if exe(dir).is_none() {
        let releases: Vec<Value> = http
            .get(RELEASES)
            .header("User-Agent", "nook")
            .header("Accept", "application/vnd.github+json")
            .timeout(Duration::from_secs(25))
            .send()
            .await
            .and_then(|r| r.error_for_status())
            .map_err(|e| e.to_string())?
            .json()
            .await
            .map_err(|e| e.to_string())?;
        let (url, size, digest) = releases
            .iter()
            .flat_map(|r| r["assets"].as_array().cloned().unwrap_or_default())
            .find(|a| a["name"] == ASSET)
            .and_then(|a| {
                let digest = a["digest"].as_str()?.strip_prefix("sha256:")?.to_string();
                Some((a["browser_download_url"].as_str()?.to_string(), a["size"].as_u64().unwrap_or(0), digest))
            })
            .ok_or("no whisper.cpp build found for this system")?;
        if !url.starts_with("https://github.com/") {
            return Err("unexpected download host".into());
        }
        let total = size + MODEL_SIZE;
        let zip_path = dir.join(ASSET);
        fetch(http, &url, &zip_path, &mut done, &|d| on_progress(d, total), &digest).await?;

        let staging = dir.join("bin-new");
        fs::remove_dir_all(&staging).ok();
        let (zp, st) = (zip_path.clone(), staging.clone());
        tokio::task::spawn_blocking(move || -> Result<(), String> {
            let f = fs::File::open(&zp).map_err(|e| e.to_string())?;
            zip::ZipArchive::new(f).map_err(|e| e.to_string())?.extract(&st).map_err(|e| e.to_string())
        })
        .await
        .map_err(|e| e.to_string())??;
        fs::remove_file(&zip_path).ok();
        if find_file(&staging, "whisper-cli.exe").is_none() {
            return Err("whisper-cli.exe missing from the downloaded build".into());
        }
        let bin = dir.join("bin");
        fs::remove_dir_all(&bin).ok();
        fs::rename(&staging, &bin).map_err(|e| e.to_string())?;
    }

    let model = dir.join(MODEL);
    if !model.is_file() {
        let total = done + MODEL_SIZE;
        let tmp = dir.join(format!("{MODEL}.part"));
        fetch(http, MODEL_URL, &tmp, &mut done, &|d| on_progress(d, total), MODEL_SHA256).await?;
        fs::rename(&tmp, &model).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Transcribes a 16 kHz mono WAV recording. `lang` is a two-letter code or "auto".
pub async fn transcribe(dir: &Path, wav: &[u8], lang: &str) -> Result<String, String> {
    let exe = exe(dir).ok_or("dictation is not installed")?;
    let lang = if lang.len() == 2 && lang.bytes().all(|b| b.is_ascii_lowercase()) { lang } else { "auto" };
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let wav_path = dir.join(format!("rec-{stamp}.wav"));
    fs::write(&wav_path, wav).map_err(|e| e.to_string())?;

    let output = tokio::process::Command::new(&exe)
        .current_dir(exe.parent().unwrap())
        .arg("-m")
        .arg(dir.join(MODEL))
        .arg("-f")
        .arg(&wav_path)
        .args(["-l", lang, "--no-timestamps", "--no-prints"])
        .stdin(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .await;
    fs::remove_file(&wav_path).ok();
    let output = output.map_err(|e| format!("cannot start whisper: {e}"))?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        return Err(err.lines().last().unwrap_or("transcription failed").to_string());
    }
    let text = String::from_utf8_lossy(&output.stdout);
    // Whisper marks silence and noises as "[BLANK_AUDIO]", "(music)"…: those are not words.
    let words: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !(l.starts_with(['[', '(']) && l.ends_with([']', ')'])))
        .collect();
    Ok(words.join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Installs dictation in a temp folder and transcribes a sentence spoken by the Windows voice.
    #[tokio::test]
    #[ignore = "network, downloads ~200 MB"]
    async fn live_install_and_transcribe() {
        let dir = std::env::temp_dir().join("nook-voice-test");
        let http = reqwest::Client::builder().gzip(false).build().unwrap();
        install(&http, &dir, |_, _| {}).await.unwrap();
        assert!(installed(&dir));

        let wav = dir.join("sample.wav");
        let script = format!(
            "Add-Type -AssemblyName System.Speech; \
             $s = New-Object System.Speech.Synthesis.SpeechSynthesizer; \
             $f = New-Object System.Speech.AudioFormat.SpeechAudioFormatInfo(16000, 'Sixteen', 'Mono'); \
             $s.SetOutputToWaveFile('{}', $f); \
             $s.Speak('The quick brown fox jumps over the lazy dog.'); $s.Dispose()",
            wav.display()
        );
        let status = std::process::Command::new("powershell").args(["-NoProfile", "-Command", &script]).status().unwrap();
        assert!(status.success());

        let started = Instant::now();
        let text = transcribe(&dir, &fs::read(&wav).unwrap(), "en").await.unwrap();
        println!("transcribed in {:?}: {text:?}", started.elapsed());
        assert!(text.to_lowercase().contains("fox"), "{text}");
    }
}
