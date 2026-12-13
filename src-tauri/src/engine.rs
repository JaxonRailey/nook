//! llama.cpp's `llama-server`: downloaded on demand, run as a child process.
//! It provides the OpenAI-compatible HTTP API used by the chat view and by other apps.

use crate::settings::{write_json, Settings};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::VecDeque;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};
use tokio::process::{Child, Command};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation, SetInformationJobObject,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
};

const RELEASES: &str = "https://api.github.com/repos/ggml-org/llama.cpp/releases?per_page=10";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const MAX_LOG_LINES: usize = 400;

#[derive(Serialize, Deserialize, Clone)]
pub struct Installed {
    pub tag: String,
    pub variant: String,
}

#[derive(Serialize, Clone, Default)]
pub struct Caps {
    /// The model can produce a separate reasoning block.
    pub reasoning: bool,
    /// Reasoning can be switched on and off per request.
    pub toggle: bool,
    /// The template understands low / medium / high effort.
    pub effort: bool,
    pub vision: bool,
    /// The template understands tool (function) calls.
    pub tools: bool,
    pub n_ctx: u64,
}

#[derive(Serialize, Clone)]
pub struct Status {
    /// stopped | installing | loading | ready | error
    pub state: &'static str,
    pub model: Option<String>,
    pub port: u16,
    /// True when the public API (user port, LAN, user key) is the one being served.
    pub api: bool,
    /// Key the app itself must send to the running server (empty = none).
    pub key: String,
    pub error: Option<String>,
    pub caps: Option<Caps>,
    pub installed: Option<Installed>,
    /// Engine download progress: (done, total) bytes.
    pub progress: Option<(u64, u64)>,
}

struct Inner {
    child: Option<Child>,
    status: Status,
    logs: VecDeque<String>,
    /// Bumped on every start/stop so stale watchers stop touching the state.
    generation: u64,
}

/// Windows job object: every process assigned to it dies when the app does, even on a crash.
struct Job(HANDLE);
unsafe impl Send for Job {}
unsafe impl Sync for Job {}

impl Job {
    fn new() -> Option<Self> {
        unsafe {
            let handle = CreateJobObjectW(None, windows::core::PCWSTR::null()).ok()?;
            let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            SetInformationJobObject(
                handle,
                JobObjectExtendedLimitInformation,
                (&raw const info).cast(),
                size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            )
            .ok()?;
            Some(Self(handle))
        }
    }
}

pub type Notify = Box<dyn Fn(&Status) + Send + Sync>;

pub struct Engine {
    dir: PathBuf,
    inner: Mutex<Inner>,
    job: Option<Job>,
    notify: Notify,
}

impl Engine {
    pub fn new(dir: PathBuf, notify: Notify) -> Arc<Self> {
        let installed = fs::read(dir.join("engine.json")).ok().and_then(|b| serde_json::from_slice(&b).ok());
        Arc::new(Self {
            inner: Mutex::new(Inner {
                child: None,
                status: Status {
                    state: "stopped",
                    model: None,
                    port: 0,
                    api: false,
                    key: String::new(),
                    error: None,
                    caps: None,
                    installed,
                    progress: None,
                },
                logs: VecDeque::new(),
                generation: 0,
            }),
            dir,
            job: Job::new(),
            notify,
        })
    }

    pub fn status(&self) -> Status {
        self.inner.lock().unwrap().status.clone()
    }

    pub fn logs(&self) -> String {
        let inner = self.inner.lock().unwrap();
        inner.logs.iter().map(String::as_str).collect::<Vec<_>>().join("\n")
    }

    fn update(&self, f: impl FnOnce(&mut Status)) {
        let status = {
            let mut inner = self.inner.lock().unwrap();
            f(&mut inner.status);
            inner.status.clone()
        };
        (self.notify)(&status);
    }

    fn log(&self, line: String) {
        let mut inner = self.inner.lock().unwrap();
        if inner.logs.len() >= MAX_LOG_LINES {
            inner.logs.pop_front();
        }
        inner.logs.push_back(line);
    }

    fn exe(&self) -> Option<PathBuf> {
        find_file(&self.dir.join("bin"), "llama-server.exe")
    }

    pub fn is_installed(&self) -> bool {
        self.exe().is_some()
    }

    /// Downloads the newest llama.cpp Windows build for `variant` (cpu | vulkan | cuda).
    pub async fn install(&self, http: &reqwest::Client, variant: &str) -> Result<(), String> {
        self.stop().await;
        self.update(|s| {
            s.state = "installing";
            s.error = None;
            s.progress = Some((0, 0));
        });
        let result = self.install_inner(http, variant).await;
        self.update(|s| {
            s.progress = None;
            match &result {
                Ok(installed) => {
                    s.state = "stopped";
                    s.installed = Some(installed.clone());
                }
                Err(e) => {
                    s.state = "error";
                    s.error = Some(e.clone());
                }
            }
        });
        result.map(|_| ())
    }

    async fn install_inner(&self, http: &reqwest::Client, variant: &str) -> Result<Installed, String> {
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
        let (tag, assets) = releases
            .iter()
            .find_map(|r| {
                let names: Vec<(String, String, u64)> = r["assets"]
                    .as_array()?
                    .iter()
                    .filter_map(|a| {
                        Some((
                            a["name"].as_str()?.to_string(),
                            a["browser_download_url"].as_str()?.to_string(),
                            a["size"].as_u64().unwrap_or(0),
                        ))
                    })
                    .collect();
                let picked = pick_assets(&names, variant);
                (!picked.is_empty()).then(|| (r["tag_name"].as_str().unwrap_or("?").to_string(), picked))
            })
            .ok_or("no llama.cpp build found for this system")?;

        let staging = self.dir.join("bin-new");
        fs::remove_dir_all(&staging).ok();
        fs::create_dir_all(&staging).map_err(|e| e.to_string())?;
        let total: u64 = assets.iter().map(|a| a.2).sum();
        let mut done = 0u64;
        for (name, url, _) in &assets {
            if !url.starts_with("https://github.com/") {
                return Err("unexpected download host".into());
            }
            // GitHub publishes the SHA-256 of every release file; a file without one is not trusted.
            let expected = releases
                .iter()
                .flat_map(|r| r["assets"].as_array().into_iter().flatten())
                .find(|a| a["name"].as_str() == Some(name.as_str()))
                .and_then(|a| a["digest"].as_str())
                .and_then(|d| d.strip_prefix("sha256:"))
                .ok_or("the release has no checksum for this file")?
                .to_ascii_lowercase();
            let mut hasher = Sha256::new();
            let zip_path = self.dir.join(name);
            let res = http
                .get(url)
                .header("User-Agent", "nook")
                .send()
                .await
                .and_then(|r| r.error_for_status())
                .map_err(|e| e.to_string())?;
            let mut file = tokio::fs::File::create(&zip_path).await.map_err(|e| e.to_string())?;
            let mut stream = res.bytes_stream();
            let mut last = std::time::Instant::now();
            while let Some(chunk) = stream.next().await {
                let chunk = chunk.map_err(|e| e.to_string())?;
                hasher.update(&chunk);
                tokio::io::AsyncWriteExt::write_all(&mut file, &chunk).await.map_err(|e| e.to_string())?;
                done += chunk.len() as u64;
                if last.elapsed() >= Duration::from_millis(200) {
                    last = std::time::Instant::now();
                    self.update(|s| s.progress = Some((done, total)));
                }
            }
            tokio::io::AsyncWriteExt::flush(&mut file).await.map_err(|e| e.to_string())?;
            drop(file);
            if format!("{:x}", hasher.finalize()) != expected {
                fs::remove_file(&zip_path).ok();
                return Err(format!("checksum mismatch for {name}"));
            }
            let (zp, st) = (zip_path.clone(), staging.clone());
            tokio::task::spawn_blocking(move || -> Result<(), String> {
                let f = fs::File::open(&zp).map_err(|e| e.to_string())?;
                zip::ZipArchive::new(f).map_err(|e| e.to_string())?.extract(&st).map_err(|e| e.to_string())
            })
            .await
            .map_err(|e| e.to_string())??;
            fs::remove_file(&zip_path).ok();
        }
        if find_file(&staging, "llama-server.exe").is_none() {
            return Err("llama-server.exe missing from the downloaded build".into());
        }
        let bin = self.dir.join("bin");
        fs::remove_dir_all(&bin).ok();
        fs::rename(&staging, &bin).map_err(|e| e.to_string())?;
        let installed = Installed { tag, variant: variant.to_string() };
        write_json(&self.dir.join("engine.json"), &installed)?;
        Ok(installed)
    }

    pub async fn stop(&self) {
        let child = {
            let mut inner = self.inner.lock().unwrap();
            inner.generation += 1;
            inner.child.take()
        };
        if let Some(mut child) = child {
            child.kill().await.ok();
        }
        self.update(|s| {
            if s.state != "installing" {
                s.state = "stopped";
                s.error = None;
            }
            s.model = None;
            s.caps = None;
        });
    }

    /// Starts the server with `model`. Returns once the process is spawned; readiness is reported via `notify`.
    pub async fn start(self: &Arc<Self>, http: &reqwest::Client, settings: &Settings, model: &Path, mmproj: Option<PathBuf>) -> Result<(), String> {
        self.exe().ok_or("engine not installed")?;
        self.stop().await;
        let (generation, port, key) = self.launch(settings, model, mmproj.as_ref())?;
        let fallback = mmproj.is_some().then(|| (settings.clone(), model.to_path_buf()));
        tokio::spawn(self.clone().watch(http.clone(), generation, port, key, fallback));
        Ok(())
    }

    /// Spawns the llama-server process. Returns the generation its watcher must follow, plus the port and key in use.
    fn launch(self: &Arc<Self>, settings: &Settings, model: &Path, mmproj: Option<&PathBuf>) -> Result<(u64, u16, String), String> {
        let exe = self.exe().ok_or("engine not installed")?;
        let api = settings.api_enabled;
        // API off: loopback only, free port, random key. The chat still works; nothing else can use the server.
        let (host, port, key) = if api {
            let key = settings.api_key.trim();
            // Never serve without a key: any web page can reach a local port, and CORS lets it read the answers.
            let key = if key.is_empty() { random_key() } else { key.to_string() };
            (if settings.lan { "0.0.0.0" } else { "127.0.0.1" }, settings.port, key)
        } else {
            ("127.0.0.1", free_port().unwrap_or(settings.port), random_key())
        };
        let ctx = if settings.ctx_auto {
            let size = fs::metadata(model).map_or(0, |m| m.len());
            let c = crate::gguf::auto_ctx(model, crate::hardware::free_ram(), size);
            self.log(format!("[app] automatic context: {c} tokens"));
            c
        } else {
            u64::from(settings.ctx_size)
        };
        let mut cmd = Command::new(&exe);
        cmd.current_dir(exe.parent().unwrap())
            .arg("--model")
            .arg(model)
            .args(["--host", host])
            .args(["--port", &port.to_string()])
            .args(["--ctx-size", &ctx.to_string()])
            .args(["--jinja", "--no-webui"]);
        // llama-server answers /v1/embeddings only in this mode, and then it cannot chat: reserved for embedding models.
        if crate::gguf::read(model).is_some_and(|i| i.is_embedding()) {
            cmd.arg("--embeddings");
            self.log("[app] embedding model: /v1/embeddings enabled, chat disabled".into());
        }
        if settings.gpu_layers >= 0 {
            cmd.args(["--n-gpu-layers", &settings.gpu_layers.to_string()]);
        }
        if let Some(mm) = mmproj {
            cmd.arg("--mmproj").arg(mm);
        }
        if !key.is_empty() {
            cmd.args(["--api-key", &key]);
        }
        cmd.stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .creation_flags(CREATE_NO_WINDOW);

        let mut child = cmd.spawn().map_err(|e| format!("cannot start llama-server: {e}"))?;
        if let (Some(job), Some(handle)) = (&self.job, child.raw_handle()) {
            unsafe { AssignProcessToJobObject(job.0, HANDLE(handle)).ok() };
        }
        let (out, err) = (child.stdout.take(), child.stderr.take());
        let generation = {
            let mut inner = self.inner.lock().unwrap();
            inner.logs.clear();
            inner.child = Some(child);
            inner.generation
        };
        if let Some(o) = out {
            tokio::spawn(self.clone().pump(o));
        }
        if let Some(e) = err {
            tokio::spawn(self.clone().pump(e));
        }
        let name = model.to_string_lossy().to_string();
        let shared = key.clone();
        self.update(|s| {
            s.state = "loading";
            s.model = Some(name);
            s.port = port;
            s.api = api;
            s.key = shared;
            s.error = None;
            s.caps = None;
            s.progress = None;
        });
        Ok((generation, port, key))
    }

    /// While the model loads, progress = memory the server holds / size of the model file.
    fn report_load(&self) {
        let (loaded, total) = {
            let mut inner = self.inner.lock().unwrap();
            let total = inner.status.model.as_deref().and_then(|m| fs::metadata(m).ok()).map_or(0, |m| m.len());
            let loaded = inner.child.as_mut().and_then(|c| c.raw_handle()).map_or(0, |h| {
                let mut info = PROCESS_MEMORY_COUNTERS::default();
                let size = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
                if unsafe { K32GetProcessMemoryInfo(HANDLE(h), &mut info, size) }.as_bool() {
                    info.WorkingSetSize as u64
                } else {
                    0
                }
            });
            (loaded, total)
        };
        if total > 0 {
            // Never claims to be done before /health says so.
            self.update(|s| s.progress = Some((loaded.min(total - total / 100), total)));
        }
    }

    async fn pump(self: Arc<Self>, stream: impl AsyncRead + Unpin) {
        let mut lines = BufReader::new(stream).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            self.log(line);
        }
    }

    /// Polls the child: marks it ready when /health answers, or failed if it exits.
    /// If `fallback` is set and the server dies because its vision projector is unusable, restarts the model text-only.
    async fn watch(self: Arc<Self>, http: reqwest::Client, mut generation: u64, mut port: u16, mut key: String, mut fallback: Option<(Settings, PathBuf)>) {
        let mut ready = false;
        loop {
            let base = format!("http://127.0.0.1:{port}");
            let exited = {
                let mut inner = self.inner.lock().unwrap();
                if inner.generation != generation {
                    return;
                }
                match inner.child.as_mut().map(|c| c.try_wait()) {
                    Some(Ok(None)) => false,
                    _ => {
                        inner.child = None;
                        true
                    }
                }
            };
            if exited {
                // Give the output readers a moment to drain the pipes.
                tokio::time::sleep(Duration::from_millis(150)).await;
                let tail = {
                    let inner = self.inner.lock().unwrap();
                    let n = inner.logs.len();
                    inner.logs.iter().skip(n.saturating_sub(6)).cloned().collect::<Vec<_>>().join("\n")
                };
                if tail.contains("multimodal model") || tail.contains("mtmd_init") {
                    if let Some((settings, model)) = fallback.take() {
                        if let Ok((g, p, k)) = self.launch(&settings, &model, None) {
                            (port, key) = (p, k);
                            self.log("[app] vision projector is incompatible with this llama.cpp build; loaded without image support".into());
                            generation = g;
                            continue;
                        }
                    }
                }
                self.update(|s| {
                    s.state = "error";
                    s.error = Some(if tail.is_empty() { "llama-server exited".into() } else { tail });
                    s.model = None;
                    s.caps = None;
                });
                return;
            }
            if !ready {
                self.report_load();
                let ok = http
                    .get(format!("{base}/health"))
                    .timeout(Duration::from_secs(2))
                    .send()
                    .await
                    .is_ok_and(|r| r.status().is_success());
                if ok {
                    ready = true;
                    let caps = fetch_caps(&http, &base, &key).await;
                    if self.inner.lock().unwrap().generation != generation {
                        return;
                    }
                    self.update(|s| {
                        s.state = "ready";
                        s.caps = Some(caps);
                        s.progress = None;
                    });
                }
            }
            tokio::time::sleep(Duration::from_millis(if ready { 1500 } else { 350 })).await;
        }
    }
}

fn free_port() -> Option<u16> {
    std::net::TcpListener::bind("127.0.0.1:0").ok()?.local_addr().ok().map(|a| a.port())
}

/// 192 random bits from the operating system, as hex.
pub fn random_key() -> String {
    let mut bytes = [0u8; 24];
    getrandom::fill(&mut bytes).expect("operating system random numbers");
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

async fn fetch_caps(http: &reqwest::Client, base: &str, key: &str) -> Caps {
    let mut req = http.get(format!("{base}/props")).timeout(Duration::from_secs(5));
    if !key.is_empty() {
        req = req.bearer_auth(key);
    }
    let Ok(res) = req.send().await else { return Caps::default() };
    let props: Value = res.json().await.unwrap_or(Value::Null);
    let template = props["chat_template"].as_str().unwrap_or("");
    let toggle = template.contains("enable_thinking");
    let effort = template.contains("reasoning_effort");
    Caps {
        reasoning: toggle || effort || template.contains("<think>") || template.contains("thinking"),
        toggle,
        effort,
        tools: supports_tools(&props, template),
        vision: props["modalities"]["vision"].as_bool().unwrap_or(false),
        n_ctx: props["default_generation_settings"]["n_ctx"].as_u64().unwrap_or(0),
    }
}

/// llama.cpp analyses the template itself; builds too old to say so fall back to looking at its text.
fn supports_tools(props: &Value, template: &str) -> bool {
    let caps = &props["chat_template_caps"];
    match caps["supports_tools"].as_bool() {
        Some(tools) => tools && caps["supports_tool_calls"].as_bool().unwrap_or(true),
        None => template.contains("tools") || template.contains("tool_call"),
    }
}

pub fn find_file(dir: &Path, name: &str) -> Option<PathBuf> {
    for e in fs::read_dir(dir).ok()?.flatten() {
        let p = e.path();
        if p.is_dir() {
            if let Some(found) = find_file(&p, name) {
                return Some(found);
            }
        } else if p.file_name().is_some_and(|n| n.eq_ignore_ascii_case(name)) {
            return Some(p);
        }
    }
    None
}

/// Picks the release zips for a variant from (name, url, size) assets.
/// CUDA needs two: the build itself and the matching CUDA runtime.
fn pick_assets(assets: &[(String, String, u64)], variant: &str) -> Vec<(String, String, u64)> {
    let marker = format!("-bin-win-{variant}-");
    let mut main: Vec<&(String, String, u64)> = assets
        .iter()
        .filter(|a| a.0.starts_with("llama-") && a.0.contains(&marker) && a.0.ends_with("-x64.zip"))
        .collect();
    // Several CUDA versions may be published; the oldest works with the widest range of drivers.
    main.sort_by(|a, b| a.0.cmp(&b.0));
    let Some(first) = main.first() else { return vec![] };
    let mut out = vec![(*first).clone()];
    if variant == "cuda" {
        let suffix = first.0.split_once("-bin-win-").map(|x| x.1).unwrap_or("");
        match assets.iter().find(|a| a.0.starts_with("cudart-") && a.0.ends_with(&format!("-bin-win-{suffix}"))) {
            Some(rt) => out.push(rt.clone()),
            None => return vec![],
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assets() -> Vec<(String, String, u64)> {
        [
            "cudart-llama-bin-win-cuda-12.4-x64.zip",
            "cudart-llama-bin-win-cuda-13.5-x64.zip",
            "llama-b1-bin-win-cpu-arm64.zip",
            "llama-b1-bin-win-cpu-x64.zip",
            "llama-b1-bin-win-cuda-12.4-x64.zip",
            "llama-b1-bin-win-cuda-13.5-x64.zip",
            "llama-b1-bin-win-vulkan-x64.zip",
            "llama-b1-bin-ubuntu-x64.tar.gz",
        ]
        .iter()
        .map(|n| (n.to_string(), String::new(), 1))
        .collect()
    }

    #[test]
    fn picks_release_assets() {
        let names = |v: &str| pick_assets(&assets(), v).into_iter().map(|a| a.0).collect::<Vec<_>>();
        assert_eq!(names("cpu"), ["llama-b1-bin-win-cpu-x64.zip"]);
        assert_eq!(names("vulkan"), ["llama-b1-bin-win-vulkan-x64.zip"]);
        assert_eq!(names("cuda"), ["llama-b1-bin-win-cuda-12.4-x64.zip", "cudart-llama-bin-win-cuda-12.4-x64.zip"]);
        assert!(names("metal").is_empty());
    }

    /// The download is checked against the SHA-256 GitHub publishes for it.
    #[tokio::test(flavor = "multi_thread")]
    #[ignore = "network, downloads the CPU engine"]
    async fn live_install_checks_checksum() {
        let http = reqwest::Client::builder().gzip(false).build().unwrap();
        let dir = std::env::temp_dir().join(format!("nook-engine-sum-{}", std::process::id()));
        let engine = Engine::new(dir.clone(), Box::new(|_| {}));
        engine.install(&http, "cpu").await.unwrap();
        assert!(engine.is_installed());
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn keys_are_random_and_long() {
        let (a, b) = (random_key(), random_key());
        assert_eq!(a.len(), 48);
        assert_ne!(a, b);
    }

    /// Full round trip: install the CPU engine, load the model fetched by the download test, chat.
    #[tokio::test(flavor = "multi_thread")]
    #[ignore = "network, needs the model from live_download_resume_and_library"]
    async fn live_install_start_chat() {
        let http = reqwest::Client::builder().gzip(false).build().unwrap();
        let dir = std::env::temp_dir().join("nook-engine-test");
        let engine = Engine::new(dir, Box::new(|s| println!("status: {} {:?} {:?}", s.state, s.progress, s.error)));
        if !engine.is_installed() {
            engine.install(&http, "cpu").await.unwrap();
        }
        println!("installed: {:?}", engine.status().installed.map(|i| i.tag));

        let models = std::env::temp_dir().join("nook-dl-test");
        let lib = crate::downloads::library(&models);
        let model = PathBuf::from(&lib.last().expect("run the download test first").path);
        let settings = Settings { port: 18181, ctx_size: 4096, ..Default::default() };
        engine.start(&http, &settings, &model, None).await.unwrap();
        for _ in 0..240 {
            if matches!(engine.status().state, "ready" | "error") {
                break;
            }
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
        let status = engine.status();
        assert_eq!(status.state, "ready", "logs:\n{}", engine.logs());
        let caps = status.caps.unwrap();
        println!("caps: {}", serde_json::to_string(&caps).unwrap());
        assert!(caps.reasoning && caps.toggle);

        for thinking in [true, false] {
            let body = serde_json::json!({
                "messages": [{"role": "user", "content": "What is 7 * 6? Answer briefly."}],
                "max_tokens": 300,
                "chat_template_kwargs": {"enable_thinking": thinking},
            });
            let v: Value = http
                .post("http://127.0.0.1:18181/v1/chat/completions")
                .json(&body)
                .send()
                .await
                .unwrap()
                .json()
                .await
                .unwrap();
            let msg = &v["choices"][0]["message"];
            let reasoning = msg["reasoning_content"].as_str().unwrap_or("");
            println!("thinking={thinking} reasoning_len={} content={:?}", reasoning.len(), msg["content"]);
            println!("usage={} timings={}", v["usage"], v["timings"]);
            assert_eq!(!reasoning.is_empty(), thinking);
        }
        engine.stop().await;
        assert_eq!(engine.status().state, "stopped");
    }
}
