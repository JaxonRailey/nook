//! Resumable model downloads from the Hugging Face Hub, plus the local library.

use crate::hf::{self, Part};
use futures_util::StreamExt;
use serde::Serialize;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::AsyncWriteExt;

pub const CANCELLED: &str = "cancelled";

#[derive(Serialize, Clone)]
pub struct Progress {
    pub id: String,
    pub repo: String,
    pub name: String,
    pub done: u64,
    pub total: u64,
    /// bytes per second
    pub speed: f64,
    /// running | paused | done | error
    pub state: &'static str,
    pub error: Option<String>,
}

pub struct Job {
    pub progress: Progress,
    pub parts: Vec<Part>,
    pub cancel: Arc<AtomicBool>,
}

#[derive(Default)]
pub struct Downloads {
    pub jobs: Mutex<HashMap<String, Job>>,
}

/// Where a repo file lives on disk. Rejects anything that could escape the models folder.
pub fn local_path(models_dir: &Path, repo: &str, rel: &str) -> Result<PathBuf, String> {
    if !hf::valid_repo(repo) {
        return Err("invalid model id".into());
    }
    let mut out = models_dir.to_path_buf();
    for seg in repo.split('/').chain(rel.split('/')) {
        let bad = seg.is_empty() || seg == "." || seg == ".." || seg.contains(['\\', ':', '\0']);
        if bad {
            return Err("invalid file path".into());
        }
        out.push(seg);
    }
    Ok(out)
}

fn part_file(dest: &Path) -> PathBuf {
    let mut s = dest.as_os_str().to_owned();
    s.push(".part");
    PathBuf::from(s)
}

fn len_of(path: &Path) -> u64 {
    fs::metadata(path).map(|m| m.len()).unwrap_or(0)
}

/// Bytes already on disk for these parts (finished files and partial ones).
pub fn bytes_on_disk(models_dir: &Path, repo: &str, parts: &[Part]) -> u64 {
    parts
        .iter()
        .filter_map(|p| local_path(models_dir, repo, &p.path).ok())
        .map(|dest| if dest.exists() { len_of(&dest) } else { len_of(&part_file(&dest)) })
        .sum()
}

/// Downloads every part, resuming partial files. `on_progress(done, bytes_per_second)`.
pub async fn run(
    http: &reqwest::Client,
    models_dir: &Path,
    repo: &str,
    parts: &[Part],
    cancel: &AtomicBool,
    on_progress: impl Fn(u64, f64),
) -> Result<(), String> {
    let mut done = bytes_on_disk(models_dir, repo, parts);
    let mut last_emit = Instant::now();
    let mut window = (Instant::now(), done);
    let mut speed = 0.0;

    for part in parts {
        let dest = local_path(models_dir, repo, &part.path)?;
        if dest.exists() {
            continue;
        }
        if let Some(dir) = dest.parent() {
            fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let tmp = part_file(&dest);
        let have = len_of(&tmp);

        if !(part.size > 0 && have == part.size) {
            let mut url = reqwest::Url::parse("https://huggingface.co").unwrap();
            url.path_segments_mut()
                .unwrap()
                .extend(repo.split('/'))
                .extend(["resolve", "main"])
                .extend(part.path.split('/'));
            let mut req = http.get(url);
            if have > 0 {
                req = req.header("Range", format!("bytes={have}-"));
            }
            let res = req.send().await.map_err(|e| e.to_string())?;
            let status = res.status().as_u16();
            let append = match status {
                206 => true,
                200 => false,
                401 | 403 => return Err("gated".into()),
                _ => return Err(format!("HTTP {status}")),
            };
            if !append {
                done -= have;
            }
            let mut file = tokio::fs::OpenOptions::new()
                .create(true)
                .write(true)
                .append(append)
                .truncate(!append)
                .open(&tmp)
                .await
                .map_err(|e| e.to_string())?;
            let mut stream = res.bytes_stream();
            while let Some(chunk) = stream.next().await {
                if cancel.load(Ordering::Relaxed) {
                    file.flush().await.ok();
                    return Err(CANCELLED.into());
                }
                let chunk = chunk.map_err(|e| e.to_string())?;
                file.write_all(&chunk).await.map_err(|e| e.to_string())?;
                done += chunk.len() as u64;
                if last_emit.elapsed() >= Duration::from_millis(200) {
                    let dt = window.0.elapsed().as_secs_f64();
                    if dt >= 1.0 {
                        speed = (done - window.1) as f64 / dt;
                        window = (Instant::now(), done);
                    }
                    on_progress(done, speed);
                    last_emit = Instant::now();
                }
            }
            file.flush().await.map_err(|e| e.to_string())?;
        }
        if part.size > 0 && len_of(&tmp) != part.size {
            return Err("incomplete download".into());
        }
        fs::rename(&tmp, &dest).map_err(|e| e.to_string())?;
    }
    on_progress(done, 0.0);
    Ok(())
}

/// Removes the partial files of a cancelled download.
pub fn discard(models_dir: &Path, repo: &str, parts: &[Part]) {
    for p in parts {
        if let Ok(dest) = local_path(models_dir, repo, &p.path) {
            fs::remove_file(part_file(&dest)).ok();
            prune_empty(models_dir, dest.parent());
        }
    }
}

fn prune_empty(models_dir: &Path, mut dir: Option<&Path>) {
    while let Some(d) = dir {
        // remove_dir only succeeds on empty folders
        if d == models_dir || !d.starts_with(models_dir) || fs::remove_dir(d).is_err() {
            break;
        }
        dir = d.parent();
    }
}

// ---- library ----

#[derive(Serialize)]
pub struct LocalModel {
    pub path: String,
    pub repo: String,
    pub name: String,
    pub quant: Option<String>,
    pub size: u64,
    pub vision: bool,
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            walk(&p, out);
        } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("gguf")) {
            out.push(p);
        }
    }
}

/// All files that make up the model starting at `first` (itself, or every split part).
fn siblings(first: &Path) -> Vec<PathBuf> {
    let name = first.file_name().unwrap_or_default().to_string_lossy();
    let (base, idx) = hf::split_base(&name);
    if idx.is_none() {
        return vec![first.to_path_buf()];
    }
    let mut all = Vec::new();
    if let Some(dir) = first.parent() {
        walk(dir, &mut all);
    }
    all.retain(|p| {
        p.parent() == first.parent() && {
            let n = p.file_name().unwrap_or_default().to_string_lossy();
            let (b, i) = hf::split_base(&n);
            i.is_some() && b == base
        }
    });
    all
}

pub fn mmproj_for(model: &Path) -> Option<PathBuf> {
    let mut all = Vec::new();
    walk(model.parent()?, &mut all);
    all.into_iter().find(|p| p.parent() == model.parent() && hf::is_mmproj(&p.to_string_lossy()))
}

pub fn library(models_dir: &Path) -> Vec<LocalModel> {
    let mut files = Vec::new();
    walk(models_dir, &mut files);
    let mut out = Vec::new();
    for path in files {
        let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
        let (base, idx) = hf::split_base(&name);
        if hf::is_mmproj(&name) || idx.is_some_and(|i| i != 1) {
            continue;
        }
        let rel = path.strip_prefix(models_dir).unwrap_or(&path);
        let repo: Vec<String> = rel.iter().take(2).map(|s| s.to_string_lossy().to_string()).collect();
        out.push(LocalModel {
            size: siblings(&path).iter().map(|p| len_of(p)).sum(),
            quant: hf::quant_of(&name),
            repo: if rel.iter().count() > 2 { repo.join("/") } else { String::new() },
            name: base,
            vision: mmproj_for(&path).is_some(),
            path: path.to_string_lossy().to_string(),
        });
    }
    out.sort_by(|a, b| a.repo.to_lowercase().cmp(&b.repo.to_lowercase()).then(a.size.cmp(&b.size)));
    out
}

/// Checks that `path` is a GGUF inside the models folder.
pub fn checked_model(models_dir: &Path, path: &str) -> Result<PathBuf, String> {
    let p = PathBuf::from(path);
    let inside = p.is_absolute()
        && p.starts_with(models_dir)
        && !p.components().any(|c| matches!(c, std::path::Component::ParentDir));
    if !inside || !p.extension().is_some_and(|x| x.eq_ignore_ascii_case("gguf")) || !p.is_file() {
        return Err("model file not found".into());
    }
    Ok(p)
}

pub fn delete_model(models_dir: &Path, path: &str) -> Result<(), String> {
    let model = checked_model(models_dir, path)?;
    for f in siblings(&model) {
        fs::remove_file(&f).map_err(|e| e.to_string())?;
    }
    // Drop the vision projector once no model in the folder needs it.
    if let Some(dir) = model.parent() {
        let mut rest = Vec::new();
        walk(dir, &mut rest);
        rest.retain(|p| p.parent() == Some(dir));
        if rest.iter().all(|p| hf::is_mmproj(&p.to_string_lossy())) {
            for p in rest {
                fs::remove_file(p).ok();
            }
        }
        prune_empty(models_dir, Some(dir));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_path_escapes() {
        let root = Path::new("C:\\models");
        assert!(local_path(root, "a/b", "Q4/x.gguf").is_ok());
        assert!(local_path(root, "a/b", "../x.gguf").is_err());
        assert!(local_path(root, "a/b", "C:/x.gguf").is_err());
        assert!(local_path(root, "../b", "x.gguf").is_err());
    }

    /// Models copied into the folder by hand (not downloaded) are listed, loadable and deletable.
    #[test]
    fn lists_models_copied_by_hand() {
        let dir = std::env::temp_dir().join(format!("nook-manual-test-{}", std::process::id()));
        fs::remove_dir_all(&dir).ok();
        fs::create_dir_all(dir.join("miei")).unwrap();
        fs::write(dir.join("mio-modello.Q4_K_M.gguf"), b"12345").unwrap();
        fs::write(dir.join("miei").join("altro-Q8_0.gguf"), b"123").unwrap();
        fs::write(dir.join("note.txt"), b"x").unwrap();

        let lib = library(&dir);
        assert_eq!(lib.len(), 2);
        let root = lib.iter().find(|m| m.name == "mio-modello.Q4_K_M.gguf").unwrap();
        assert_eq!((root.repo.as_str(), root.size, root.quant.as_deref()), ("", 5, Some("Q4_K_M")));
        assert!(lib.iter().any(|m| m.name == "altro-Q8_0.gguf" && m.repo.is_empty()));

        assert!(checked_model(&dir, &root.path).is_ok());
        assert!(checked_model(&dir, "C:\\Windows\\other.gguf").is_err());
        delete_model(&dir, &root.path).unwrap();
        assert_eq!(library(&dir).len(), 1);
        assert!(dir.join("note.txt").exists(), "unrelated files are left alone");
        fs::remove_dir_all(&dir).ok();
    }

    #[tokio::test]
    #[ignore = "network"]
    async fn live_download_resume_and_library() {
        let dir = std::env::temp_dir().join("nook-dl-test");
        fs::remove_dir_all(&dir).ok();
        let http = reqwest::Client::builder().gzip(false).build().unwrap();
        let repo = "unsloth/Qwen3-0.6B-GGUF";
        let hw = crate::hardware::Hardware::detect();
        let d = hf::details(&http, &hw, repo).await.unwrap();
        let file = d.files.unwrap().swap_remove(d.recommended.unwrap());
        println!("downloading {} ({} bytes)", file.name, file.size);

        // First attempt: cancel after ~20 MB.
        let cancel = Arc::new(AtomicBool::new(false));
        let c2 = cancel.clone();
        let r = run(&http, &dir, repo, &file.parts, &cancel, move |done, _| {
            if done > 20_000_000 {
                c2.store(true, Ordering::Relaxed);
            }
        })
        .await;
        assert_eq!(r.unwrap_err(), CANCELLED);
        let partial = bytes_on_disk(&dir, repo, &file.parts);
        assert!(partial > 0 && partial < file.size);

        // Second attempt resumes and completes.
        let fresh = AtomicBool::new(false);
        let first_report = Mutex::new(None);
        run(&http, &dir, repo, &file.parts, &fresh, |done, _| {
            first_report.lock().unwrap().get_or_insert(done);
        })
        .await
        .unwrap();
        assert!(first_report.lock().unwrap().unwrap() >= partial, "did not resume");

        let lib = library(&dir);
        assert_eq!(lib.len(), 1);
        assert_eq!(lib[0].size, file.size);
        assert_eq!(lib[0].repo, repo);
        println!("library: {} {:?}", lib[0].path, lib[0].quant);
    }
}
