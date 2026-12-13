mod downloads;
mod engine;
mod gguf;
mod hardware;
mod hf;
mod settings;
mod voice;
mod web;

use downloads::{Downloads, Job, LocalModel, Progress};
use engine::Engine;
use hardware::Hardware;
use serde_json::Value;
use settings::Settings;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State};

struct App {
    /// For files: takes the bytes exactly as sent, so sizes and resumed downloads add up.
    http: reqwest::Client,
    /// For the Hugging Face API: asks for compressed answers, a third of the size.
    api: reqwest::Client,
    data_dir: PathBuf,
    settings: Mutex<Settings>,
    hw: Hardware,
    engine: Arc<Engine>,
    downloads: Arc<Downloads>,
}

impl App {
    fn settings(&self) -> Settings {
        self.settings.lock().unwrap().clone()
    }

    fn models_dir(&self) -> PathBuf {
        self.settings.lock().unwrap().models_dir(&self.data_dir)
    }
}

type R<T> = Result<T, String>;

// ---- hardware & settings ----

#[tauri::command]
fn get_hardware(app: State<App>) -> Hardware {
    app.hw.clone()
}

#[tauri::command]
fn ram_free() -> u64 {
    hardware::free_ram()
}

#[tauri::command]
fn get_settings(app: State<App>) -> Settings {
    app.settings()
}

#[tauri::command]
fn save_settings(app: State<App>, mut settings: Settings) -> R<()> {
    settings.ensure_key();
    settings.save(&app.data_dir)?;
    *app.settings.lock().unwrap() = settings;
    Ok(())
}

// ---- web tools ----

#[tauri::command]
async fn web_search(query: String) -> R<Vec<web::Hit>> {
    web::search(&query).await
}

#[tauri::command]
async fn web_fetch(url: String) -> R<String> {
    web::fetch(&url).await
}

// ---- Hugging Face ----

#[tauri::command]
async fn hf_search(
    app: State<'_, App>,
    handle: AppHandle,
    query: hf::Query,
    cursor: Option<String>,
    request: u64,
) -> R<hf::SearchPage> {
    hf::search(&app.api, &app.hw, &query, cursor, |percent| {
        let _ = handle.emit("search", serde_json::json!({ "request": request, "percent": percent }));
    })
    .await
}

#[tauri::command]
async fn hf_details(app: State<'_, App>, id: String) -> R<hf::Model> {
    hf::details(&app.api, &app.hw, &id).await
}

#[tauri::command]
async fn hf_avatar(app: State<'_, App>, name: String) -> R<Option<String>> {
    hf::avatar(&app.api, &name).await
}

// ---- downloads ----

/// Runs (or resumes) the job `id` in the background, reporting through "download" events.
fn spawn_download(handle: AppHandle, id: String) {
    let app = handle.state::<App>();
    let (repo, parts, cancel) = {
        let mut jobs = app.downloads.jobs.lock().unwrap();
        let Some(job) = jobs.get_mut(&id) else { return };
        if job.progress.state == "running" {
            return;
        }
        job.cancel = Arc::new(AtomicBool::new(false));
        job.progress.state = "running";
        job.progress.error = None;
        handle.emit("download", &job.progress).ok();
        (job.progress.repo.clone(), job.parts.clone(), job.cancel.clone())
    };
    let (http, models_dir, downloads) = (app.http.clone(), app.models_dir(), app.downloads.clone());

    tauri::async_runtime::spawn(async move {
        let report = |change: &dyn Fn(&mut Progress)| -> bool {
            let mut jobs = downloads.jobs.lock().unwrap();
            match jobs.get_mut(&id) {
                Some(job) => {
                    change(&mut job.progress);
                    handle.emit("download", &job.progress).ok();
                    true
                }
                None => false,
            }
        };
        let result = downloads::run(&http, &models_dir, &repo, &parts, &cancel, |done, speed| {
            report(&|p| {
                p.done = done;
                p.speed = speed;
            });
        })
        .await;
        let still_listed = report(&|p| {
            p.speed = 0.0;
            match &result {
                Ok(()) => {
                    p.state = "done";
                    p.done = p.total;
                }
                Err(e) if e == downloads::CANCELLED => p.state = "paused",
                Err(e) => {
                    p.state = "error";
                    p.error = Some(e.clone());
                }
            }
        });
        // Removed by the user while running: throw the partial files away.
        if !still_listed && result.is_err() {
            downloads::discard(&models_dir, &repo, &parts);
        }
    });
}

#[tauri::command]
fn download_start(handle: AppHandle, app: State<App>, repo: String, name: String, parts: Vec<hf::Part>) -> R<()> {
    let models_dir = app.models_dir();
    for p in &parts {
        downloads::local_path(&models_dir, &repo, &p.path)?;
    }
    if parts.is_empty() {
        return Err("nothing to download".into());
    }
    let id = format!("{repo}/{name}");
    {
        let mut jobs = app.downloads.jobs.lock().unwrap();
        jobs.entry(id.clone()).or_insert_with(|| Job {
            progress: Progress {
                id: id.clone(),
                done: downloads::bytes_on_disk(&models_dir, &repo, &parts),
                total: parts.iter().map(|p| p.size).sum(),
                repo,
                name,
                speed: 0.0,
                state: "paused",
                error: None,
            },
            parts,
            cancel: Arc::default(),
        });
    }
    spawn_download(handle, id);
    Ok(())
}

#[tauri::command]
fn download_pause(app: State<App>, id: String) {
    if let Some(job) = app.downloads.jobs.lock().unwrap().get(&id) {
        job.cancel.store(true, Ordering::Relaxed);
    }
}

#[tauri::command]
fn download_resume(handle: AppHandle, id: String) {
    spawn_download(handle, id);
}

/// Forgets a job. Unfinished ones also lose their partial files.
#[tauri::command]
fn download_remove(app: State<App>, id: String) {
    let Some(job) = app.downloads.jobs.lock().unwrap().remove(&id) else { return };
    match job.progress.state {
        "running" => job.cancel.store(true, Ordering::Relaxed), // the task cleans up
        "done" => {}
        _ => downloads::discard(&app.models_dir(), &job.progress.repo, &job.parts),
    }
}

#[tauri::command]
fn downloads_list(app: State<App>) -> Vec<Progress> {
    app.downloads.jobs.lock().unwrap().values().map(|j| j.progress.clone()).collect()
}

// ---- library ----

/// (folder in use, default folder) for downloaded models.
#[tauri::command]
fn models_dirs(app: State<App>) -> (String, String) {
    let default = app.data_dir.join("models");
    (app.models_dir().to_string_lossy().to_string(), default.to_string_lossy().to_string())
}

/// Shows the models folder in Explorer, creating it if it does not exist yet.
#[tauri::command]
fn open_models_dir(app: State<App>) -> R<()> {
    let dir = app.models_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    std::process::Command::new("explorer").arg(&dir).spawn().map_err(|e| e.to_string())?;
    Ok(())
}

/// Full path of the settings file.
#[tauri::command]
fn config_path(app: State<App>) -> String {
    app.data_dir.join("settings.json").to_string_lossy().to_string()
}

/// Shows the settings file selected in Explorer (or its folder if it was never written).
#[tauri::command]
fn reveal_config(app: State<App>) -> R<()> {
    let file = app.data_dir.join("settings.json");
    let mut cmd = std::process::Command::new("explorer");
    if file.exists() {
        cmd.arg(format!("/select,{}", file.display()));
    } else {
        std::fs::create_dir_all(&app.data_dir).map_err(|e| e.to_string())?;
        cmd.arg(&app.data_dir);
    }
    cmd.spawn().map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn library_list(app: State<App>) -> Vec<LocalModel> {
    downloads::library(&app.models_dir())
}

#[tauri::command]
async fn library_delete(app: State<'_, App>, path: String) -> R<()> {
    if app.engine.status().model.as_deref() == Some(path.as_str()) {
        app.engine.stop().await;
    }
    downloads::delete_model(&app.models_dir(), &path)
}

// ---- engine ----

fn variant(settings: &Settings, hw: &Hardware) -> String {
    match settings.engine_variant.as_str() {
        v @ ("cpu" | "vulkan" | "cuda") => v.to_string(),
        _ => hw.backend.to_string(),
    }
}

#[tauri::command]
fn engine_status(app: State<App>) -> engine::Status {
    app.engine.status()
}

#[tauri::command]
fn engine_logs(app: State<App>) -> String {
    app.engine.logs()
}

#[tauri::command]
async fn engine_install(app: State<'_, App>) -> R<()> {
    app.engine.install(&app.http, &variant(&app.settings(), &app.hw)).await
}

/// Loads a model, installing the engine first if needed.
#[tauri::command]
async fn engine_start(app: State<'_, App>, path: String) -> R<()> {
    let settings = app.settings();
    let model = downloads::checked_model(&settings.models_dir(&app.data_dir), &path)?;
    if !app.engine.is_installed() {
        app.engine.install(&app.http, &variant(&settings, &app.hw)).await?;
    }
    let mmproj = downloads::mmproj_for(&model);
    app.engine.start(&app.http, &settings, &model, mmproj).await?;
    let mut current = app.settings.lock().unwrap();
    current.last_model = path;
    current.save(&app.data_dir).ok();
    Ok(())
}

#[tauri::command]
async fn engine_stop(app: State<'_, App>) -> R<()> {
    app.engine.stop().await;
    Ok(())
}

// ---- dictation ----

#[tauri::command]
fn voice_status(app: State<App>) -> bool {
    voice::installed(&app.data_dir.join("voice"))
}

/// Downloads the speech program and model, reporting through "voice" events as (done, total) bytes.
#[tauri::command]
async fn voice_install(handle: AppHandle, app: State<'_, App>) -> R<()> {
    voice::install(&app.http, &app.data_dir.join("voice"), |done, total| {
        handle.emit("voice", (done, total)).ok();
    })
    .await
}

/// The request body is the recording as a WAV file; the "lang" header is the spoken language.
#[tauri::command]
async fn voice_transcribe(app: State<'_, App>, request: tauri::ipc::Request<'_>) -> R<String> {
    let tauri::ipc::InvokeBody::Raw(wav) = request.body() else {
        return Err("expected audio bytes".into());
    };
    let lang = request.headers().get("lang").and_then(|v| v.to_str().ok()).unwrap_or("auto").to_string();
    voice::transcribe(&app.data_dir.join("voice"), wav, &lang).await
}

// ---- conversations ----

#[tauri::command]
fn chats_list(app: State<App>) -> Vec<settings::ChatMeta> {
    settings::chats_list(&app.data_dir)
}

#[tauri::command]
fn chat_load(app: State<App>, id: String) -> R<Value> {
    settings::chat_load(&app.data_dir, &id)
}

#[tauri::command]
fn chat_save(app: State<App>, chat: Value) -> R<()> {
    settings::chat_save(&app.data_dir, &chat)
}

#[tauri::command]
fn chat_rename(app: State<App>, id: String, title: String) -> R<()> {
    settings::chat_rename(&app.data_dir, &id, &title)
}

#[tauri::command]
fn chats_clear(app: State<App>) -> R<()> {
    settings::chats_clear(&app.data_dir)
}

#[tauri::command]
fn chat_delete(app: State<App>, id: String) -> R<()> {
    settings::chat_delete(&app.data_dir, &id)
}

/// Asks where to save a chat and writes it: Markdown or JSON, depending on the extension picked in the dialog.
/// Returns false when the user cancels.
#[tauri::command]
async fn chat_export(handle: AppHandle, name: String, markdown: String, json: String) -> R<bool> {
    use tauri_plugin_dialog::DialogExt;
    let (tx, rx) = tokio::sync::oneshot::channel();
    handle
        .dialog()
        .file()
        .set_file_name(&name)
        .add_filter("Markdown", &["md"])
        .add_filter("JSON", &["json"])
        .save_file(move |path| {
            let _ = tx.send(path);
        });
    let Some(path) = rx.await.map_err(|e| e.to_string())? else { return Ok(false) };
    let mut path = path.into_path().map_err(|e| e.to_string())?;
    if path.extension().is_none() {
        path.set_extension("md");
    }
    let is_json = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("json"));
    std::fs::write(&path, if is_json { json } else { markdown }).map_err(|e| e.to_string())?;
    Ok(true)
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let data_dir = app.path().app_local_data_dir()?;
            std::fs::create_dir_all(&data_dir)?;
            let handle = app.handle().clone();
            let engine = Engine::new(
                data_dir.join("engine"),
                Box::new(move |status| {
                    handle.emit("engine", status).ok();
                }),
            );
            app.manage(App {
                http: reqwest::Client::builder()
                    .connect_timeout(Duration::from_secs(15))
                    .user_agent(concat!("nook/", env!("CARGO_PKG_VERSION")))
                    .gzip(false)
                    .build()?,
                api: reqwest::Client::builder()
                    .connect_timeout(Duration::from_secs(15))
                    .user_agent(concat!("nook/", env!("CARGO_PKG_VERSION")))
                    .build()?,
                settings: Mutex::new(Settings::load(&data_dir)),
                hw: Hardware::detect(),
                engine,
                downloads: Arc::default(),
                data_dir,
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_hardware,
            ram_free,
            web_search,
            web_fetch,
            get_settings,
            save_settings,
            hf_search,
            hf_details,
            hf_avatar,
            download_start,
            download_pause,
            download_resume,
            download_remove,
            downloads_list,
            models_dirs,
            open_models_dir,
            config_path,
            reveal_config,
            library_list,
            library_delete,
            engine_status,
            engine_logs,
            engine_install,
            engine_start,
            engine_stop,
            chats_list,
            chat_load,
            chat_save,
            chat_delete,
            chat_rename,
            chats_clear,
            chat_export,
            voice_status,
            voice_install,
            voice_transcribe,
        ])
        .run(tauri::generate_context!())
        .expect("error while running application");
}
