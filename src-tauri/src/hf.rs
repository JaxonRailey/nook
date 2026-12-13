//! Hugging Face Hub: model search and per-model file listing.

use crate::hardware::Hardware;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

const API: &str = "https://huggingface.co/api/models";
/// The most the Hub returns per request.
const PAGE_SIZE: u64 = 1000;
/// Every model of a list response carries this key exactly once.
const MARK: &[u8] = b"\"_id\":";
const EXPAND: [&str; 9] =
    ["gguf", "siblings", "downloads", "likes", "lastModified", "tags", "pipeline_tag", "author", "gated"];
/// Preferred quantizations, best trade-off first.
const QUANT_PREF: [&str; 8] = ["Q4_K_M", "Q5_K_M", "Q4_K_S", "Q4_0", "Q6_K", "Q5_K_S", "Q8_0", "Q3_K_M"];

#[derive(Deserialize)]
struct RawModel {
    id: String,
    author: Option<String>,
    downloads: Option<u64>,
    likes: Option<u64>,
    #[serde(rename = "lastModified")]
    last_modified: Option<String>,
    tags: Option<Vec<String>>,
    pipeline_tag: Option<String>,
    gated: Option<Value>,
    gguf: Option<RawGguf>,
    siblings: Option<Vec<RawSibling>>,
}

#[derive(Deserialize)]
struct RawGguf {
    total: Option<u64>,
    architecture: Option<String>,
    context_length: Option<u64>,
    chat_template: Option<String>,
}

#[derive(Deserialize)]
struct RawSibling {
    rfilename: String,
    size: Option<u64>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Part {
    pub path: String,
    pub size: u64,
}

#[derive(Serialize)]
pub struct ModelFile {
    pub name: String,
    pub quant: Option<String>,
    pub size: u64,
    /// More than one entry for split GGUFs.
    pub parts: Vec<Part>,
    pub compat: &'static str,
    pub need: u64,
}

#[derive(Serialize)]
pub struct Model {
    pub id: String,
    pub author: String,
    /// Who made the original model (the publisher when the repo does not say): whose logo to show.
    pub maker: String,
    pub name: String,
    pub downloads: u64,
    pub likes: u64,
    pub updated: Option<String>,
    pub license: Option<String>,
    pub gated: bool,
    pub pipeline: Option<String>,
    pub params: Option<u64>,
    pub context: Option<u64>,
    pub arch: Option<String>,
    /// None when the repo exposes no chat template to inspect.
    pub reasoning: Option<bool>,
    pub tools: Option<bool>,
    pub vision: bool,
    /// Published as uncensored / abliterated, going by its name and tags.
    pub uncensored: bool,
    pub quants: Vec<String>,
    /// Only filled by `details` (the search API has no file sizes).
    pub files: Option<Vec<ModelFile>>,
    pub mmproj: Option<Part>,
    pub recommended: Option<usize>,
    /// Estimates from the parameter count and the published quantizations, so the list needs no
    /// per-model request: how well the model fits this PC, the suggested quantization and its
    /// approximate size, and the approximate size of the smallest file.
    pub compat: Option<&'static str>,
    pub est_quant: Option<String>,
    pub est_size: Option<u64>,
    pub min_size: Option<u64>,
}

#[derive(Serialize)]
pub struct SearchPage {
    pub items: Vec<Model>,
    pub next: Option<String>,
    /// How many models match on the Hub. Only on the first page, and only when the Hub reports it.
    pub total: Option<u64>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Query {
    pub search: String,
    /// trendingScore | downloads | likes | lastModified
    pub sort: String,
    /// "" | chat | code | embedding
    pub kind: String,
    /// "" | language tag such as "it"
    pub language: String,
}

fn strip_gguf(path: &str) -> Option<&str> {
    let cut = path.len().checked_sub(5)?;
    let ext = path.get(cut..)?;
    ext.eq_ignore_ascii_case(".gguf").then(|| &path[..cut])
}

/// "dir/name-00001-of-00003.gguf" -> ("dir/name.gguf", Some(1)); other paths are returned unchanged.
pub fn split_base(path: &str) -> (String, Option<u32>) {
    if let Some(stem) = strip_gguf(path) {
        if let Some(cut) = stem.len().checked_sub(15) {
            if let Some(suffix) = stem.get(cut..) {
                let b = suffix.as_bytes();
                if b[0] == b'-'
                    && b[1..6].iter().all(u8::is_ascii_digit)
                    && &b[6..10] == b"-of-"
                    && b[10..15].iter().all(u8::is_ascii_digit)
                {
                    return (format!("{}.gguf", &stem[..cut]), suffix[1..6].parse().ok());
                }
            }
        }
    }
    (path.to_string(), None)
}

pub fn is_mmproj(path: &str) -> bool {
    file_name(path).to_ascii_lowercase().contains("mmproj")
}

fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

fn is_quant(t: &str) -> bool {
    let b = t.as_bytes();
    matches!(t, "F16" | "F32" | "BF16" | "FP16" | "FP32")
        || (b.len() >= 2 && b[0] == b'Q' && b[1].is_ascii_digit())
        || (b.len() >= 3 && matches!(b[0], b'I' | b'T') && b[1] == b'Q' && b[2].is_ascii_digit())
        || t == "FP8"
        || t.starts_with("MXFP4")
        || t.starts_with("NVFP4")
}

pub fn quant_of(path: &str) -> Option<String> {
    let (base, _) = split_base(file_name(path));
    let stem = strip_gguf(&base)?;
    stem.split(['-', '.']).rev().map(|t| t.to_ascii_uppercase()).find(|t| is_quant(t))
}

fn params_from_name(name: &str) -> Option<u64> {
    name.split(['-', '_']).find_map(|t| {
        let u = t.to_ascii_uppercase();
        let (num, mul) = match (u.strip_suffix('B'), u.strip_suffix('M')) {
            (Some(n), _) => (n.to_string(), 1e9),
            (_, Some(n)) => (n.to_string(), 1e6),
            _ => return None,
        };
        let v: f64 = num.parse().ok()?;
        (v > 0.0 && v < 2000.0).then_some((v * mul) as u64)
    })
}

/// Typical bits per weight of a GGUF quantization.
fn bits_per_weight(quant: &str) -> f64 {
    match quant {
        "Q1" | "Q1_0" => 1.15,
        "IQ1_S" => 1.6,
        "IQ1_M" => 1.75,
        "IQ2_XXS" => 2.1,
        "IQ2_XS" => 2.3,
        "IQ2_S" => 2.5,
        "IQ2_M" => 2.7,
        "IQ3_XXS" => 3.1,
        "IQ3_XS" => 3.3,
        "IQ3_S" => 3.45,
        "IQ3_M" => 3.7,
        "IQ4_XS" => 4.25,
        "IQ4_NL" => 4.5,
        "Q2_K" => 3.0,
        "Q3_K_S" => 3.5,
        "Q3_K_M" => 3.9,
        "Q3_K_L" => 4.3,
        "Q4_0" | "Q4_K_S" => 4.6,
        "Q4_K_M" => 4.85,
        "Q4_1" => 5.0,
        "Q5_0" | "Q5_K_S" => 5.55,
        "Q5_K_M" => 5.7,
        "Q5_1" => 6.0,
        "Q6_K" => 6.6,
        "Q8_0" => 8.5,
        "F16" | "BF16" | "FP16" => 16.0,
        "F32" | "FP32" => 32.0,
        // Unlisted variant: go by the digit in its name (Q4_K_XL -> about 4.6 bits).
        other => other.chars().find(char::is_ascii_digit).and_then(|c| c.to_digit(10)).map_or(5.0, |d| d as f64 + 0.6),
    }
}

/// Approximate file size of a model with `params` weights at a given quantization.
fn estimate_size(params: u64, quant: &str) -> u64 {
    (params as f64 * bits_per_weight(quant) / 8.0 * 1.03) as u64
}

/// (compat of the smallest file, suggested quant, its size, smallest size) for a model, all estimated.
fn estimate(params: Option<u64>, quants: &[String], hw: &Hardware) -> Option<(&'static str, String, u64, u64)> {
    let params = params?;
    let mut sized: Vec<(&String, u64)> = quants.iter().map(|q| (q, estimate_size(params, q))).collect();
    sized.sort_by_key(|x| x.1);
    let (_, min_size) = *sized.first()?;
    let fits = |size: u64| matches!(hw.compat(size).0, "great" | "good");
    let pick = QUANT_PREF
        .iter()
        .find_map(|p| sized.iter().find(|(q, size)| q.as_str() == *p && fits(*size)))
        .or_else(|| sized.iter().rev().find(|(_, size)| fits(*size)))
        .unwrap_or(&sized[0]);
    Some((hw.compat(min_size).0, pick.0.clone(), pick.1, min_size))
}

/// Repos with the refusals removed say so in their name or tags; there is no official field for it.
fn is_uncensored(id: &str, tags: &[String]) -> bool {
    std::iter::once(id).chain(tags.iter().map(String::as_str)).any(|s| {
        let s = s.to_ascii_lowercase();
        ["uncensored", "abliterat", "decensored", "heretic"].iter().any(|mark| s.contains(mark))
    })
}

/// Owner of the model this one derives from, read from tags such as `base_model:quantized:Qwen/Qwen3-4B`.
fn maker_of(tags: &[String]) -> Option<&str> {
    tags.iter()
        .filter_map(|t| t.strip_prefix("base_model:"))
        .find_map(|t| t.rsplit(':').next()?.split_once('/').map(|(owner, _)| owner))
}

/// `detailed` adds the real file list; it needs the sizes that only the single-model endpoint returns.
fn build(raw: RawModel, hw: &Hardware, detailed: bool) -> Model {
    let (author, name) = match raw.id.split_once('/') {
        Some((a, n)) => (a.to_string(), n.to_string()),
        None => (raw.author.clone().unwrap_or_default(), raw.id.clone()),
    };
    let tags = raw.tags.unwrap_or_default();
    let siblings = raw.siblings.unwrap_or_default();
    let ggufs: Vec<&RawSibling> = siblings.iter().filter(|s| strip_gguf(&s.rfilename).is_some()).collect();

    let mut quants: Vec<String> = Vec::new();
    for s in ggufs.iter().filter(|s| !is_mmproj(&s.rfilename)) {
        if let Some(q) = quant_of(&s.rfilename) {
            if !quants.contains(&q) {
                quants.push(q);
            }
        }
    }

    let template = raw.gguf.as_ref().and_then(|g| g.chat_template.as_deref());
    let reasoning = template.map(|t| {
        t.contains("enable_thinking") || t.contains("reasoning_effort") || t.contains("<think>") || t.contains("thinking")
    });
    let tools = template.map(|t| t.contains("tools"));
    let has_mmproj = ggufs.iter().any(|s| is_mmproj(&s.rfilename));
    let vision = has_mmproj || raw.pipeline_tag.as_deref() == Some("image-text-to-text");

    let (mut files, mut mmproj, mut recommended) = (None, None, None);
    if detailed {
        let mut list: Vec<ModelFile> = Vec::new();
        for s in &ggufs {
            let size = s.size.unwrap_or(0);
            let part = Part { path: s.rfilename.clone(), size };
            if is_mmproj(&s.rfilename) {
                // Prefer the f16 projector when several are published.
                let better = s.rfilename.to_ascii_lowercase().contains("f16");
                if mmproj.is_none() || better {
                    mmproj = Some(part);
                }
                continue;
            }
            let (base, _) = split_base(&s.rfilename);
            let display = file_name(&base).to_string();
            match list.iter_mut().find(|f| f.name == display) {
                Some(f) => {
                    f.size += size;
                    f.parts.push(part);
                }
                None => list.push(ModelFile {
                    quant: quant_of(&s.rfilename),
                    name: display,
                    size,
                    parts: vec![part],
                    compat: "no",
                    need: 0,
                }),
            }
        }
        for f in &mut list {
            f.parts.sort_by(|a, b| a.path.cmp(&b.path));
            (f.compat, f.need) = hw.compat(f.size);
        }
        list.sort_by_key(|f| f.size);
        let fits = |f: &ModelFile| matches!(f.compat, "great" | "good");
        recommended = QUANT_PREF
            .iter()
            .find_map(|q| list.iter().position(|f| fits(f) && f.quant.as_deref() == Some(q)))
            .or_else(|| list.iter().rposition(fits))
            .or_else(|| list.iter().position(|f| f.compat == "tight"));
        files = Some(list);
    }

    let params = raw.gguf.as_ref().and_then(|g| g.total).filter(|&t| t > 0).or_else(|| params_from_name(&name));
    let est = estimate(params, &quants, hw);

    Model {
        maker: maker_of(&tags).unwrap_or(&author).to_string(),
        uncensored: is_uncensored(&raw.id, &tags),
        params,
        compat: est.as_ref().map(|e| e.0),
        est_quant: est.as_ref().map(|e| e.1.clone()),
        est_size: est.as_ref().map(|e| e.2),
        min_size: est.as_ref().map(|e| e.3),
        context: raw.gguf.as_ref().and_then(|g| g.context_length),
        arch: raw.gguf.and_then(|g| g.architecture),
        license: tags.iter().find_map(|t| t.strip_prefix("license:")).map(str::to_string),
        gated: !matches!(raw.gated, None | Some(Value::Bool(false))),
        downloads: raw.downloads.unwrap_or(0),
        likes: raw.likes.unwrap_or(0),
        updated: raw.last_modified,
        pipeline: raw.pipeline_tag,
        id: raw.id,
        author,
        name,
        reasoning,
        tools,
        vision,
        quants,
        files,
        mmproj,
        recommended,
    }
}

fn next_link(headers: &reqwest::header::HeaderMap) -> Option<String> {
    let link = headers.get("link")?.to_str().ok()?;
    link.split(',').find(|p| p.contains("rel=\"next\"")).and_then(|p| {
        let url = p.split(';').next()?.trim().trim_start_matches('<').trim_end_matches('>');
        url.starts_with(API).then(|| url.to_string())
    })
}

/// Number of GGUF models matching the query. The list API has no count, so this asks the endpoint
/// behind the Hub's own model page; it is best effort and any failure just means "unknown".
async fn count(http: &reqwest::Client, q: &Query) -> Option<u64> {
    let mut p: Vec<(&str, &str)> = vec![("library", "gguf"), ("withCount", "true")];
    let search = q.search.trim();
    if !search.is_empty() {
        p.push(("search", search));
    }
    match q.kind.as_str() {
        "chat" => p.push(("pipeline_tag", "text-generation")),
        "embedding" => p.push(("pipeline_tag", "feature-extraction")),
        "code" => p.push(("other", "code")),
        _ => {}
    }
    let lang = q.language.trim();
    if !lang.is_empty() && lang.bytes().all(|b| b.is_ascii_alphanumeric()) {
        p.push(("language", lang));
    }
    let res = http
        .get("https://huggingface.co/models-json")
        .query(&p)
        .timeout(Duration::from_secs(15))
        .send()
        .await
        .ok()?;
    res.json::<Value>().await.ok()?["numTotalItems"].as_u64()
}

/// Counts the models in a response as it arrives; `tail` keeps a marker split between two chunks.
fn count_marks(tail: &mut Vec<u8>, chunk: &[u8]) -> u64 {
    tail.extend_from_slice(chunk);
    let found = tail.windows(MARK.len()).filter(|w| *w == MARK).count() as u64;
    let keep = tail.len().saturating_sub(MARK.len() - 1);
    tail.drain(..keep);
    found
}

/// `cursor` is the `next` URL of a previous page; when present the query is ignored.
pub async fn search(
    http: &reqwest::Client,
    hw: &Hardware,
    q: &Query,
    cursor: Option<String>,
    progress: impl Fn(u8),
) -> Result<SearchPage, String> {
    let first_page = cursor.is_none();
    // Models this page should bring: a full page, unless the count says the search matches fewer.
    let expected = AtomicU64::new(PAGE_SIZE);
    let page_size = PAGE_SIZE.to_string();
    let req = match cursor {
        Some(url) if url.starts_with(API) => http.get(url),
        Some(_) => return Err("invalid cursor".into()),
        None => {
            let mut p: Vec<(&str, &str)> = vec![("filter", "gguf"), ("limit", page_size.as_str()), ("direction", "-1")];
            let search = q.search.trim();
            if !search.is_empty() {
                p.push(("search", search));
            }
            p.push(("sort", match q.sort.as_str() {
                "likes" => "likes",
                "lastModified" => "lastModified",
                "trendingScore" => "trendingScore",
                _ => "downloads",
            }));
            match q.kind.as_str() {
                "chat" => p.push(("pipeline_tag", "text-generation")),
                "embedding" => p.push(("pipeline_tag", "feature-extraction")),
                "code" => p.push(("filter", "code")),
                _ => {}
            }
            let lang = q.language.trim();
            if !lang.is_empty() && lang.len() <= 20 && lang.bytes().all(|b| b.is_ascii_alphanumeric()) {
                p.push(("filter", lang));
            }
            p.extend(EXPAND.iter().map(|e| ("expand[]", *e)));
            http.get(API).query(&p)
        }
    };
    let list = async {
        let mut res = req.timeout(Duration::from_secs(90)).send().await.map_err(|e| e.to_string())?;
        if !res.status().is_success() {
            return Err(format!("Hugging Face: HTTP {}", res.status().as_u16()));
        }
        let next = next_link(res.headers());
        // The Hub sends no length, so progress is the number of models received so far.
        let (mut body, mut tail, mut seen, mut shown) = (Vec::new(), Vec::new(), 0, 0);
        while let Some(chunk) = res.chunk().await.map_err(|e| e.to_string())? {
            seen += count_marks(&mut tail, &chunk);
            body.extend_from_slice(&chunk);
            // 100 is the answer itself: until then the bar stops at 99.
            let percent = (seen * 100 / expected.load(Ordering::Relaxed).max(1)).min(99) as u8;
            if percent > shown {
                shown = percent;
                progress(percent);
            }
        }
        let raw: Vec<RawModel> = serde_json::from_slice(&body).map_err(|e| e.to_string())?;
        Ok((raw, next))
    };
    let total = async {
        if first_page {
            let total = count(http, q).await;
            if let Some(n) = total.filter(|&n| n > 0) {
                expected.store(n.min(PAGE_SIZE), Ordering::Relaxed);
            }
            total
        } else {
            None
        }
    };
    let (list, total) = tokio::join!(list, total);
    let (raw, next) = list?;
    Ok(SearchPage { items: raw.into_iter().map(|m| build(m, hw, false)).collect(), next, total })
}

/// A single path segment of a Hub address: an account or a repository name.
fn valid_name(s: &str) -> bool {
    !s.is_empty() && !s.starts_with('.') && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

pub fn valid_repo(id: &str) -> bool {
    matches!(id.split_once('/'), Some((a, n)) if valid_name(a) && valid_name(n))
}

/// Pictures uploaded by their owners live here; the generated placeholders do not.
const AVATARS: &str = "https://cdn-avatars.huggingface.co/";

/// Logo of an organization or user, None when they have not set one.
pub async fn avatar(http: &reqwest::Client, name: &str) -> Result<Option<String>, String> {
    if !valid_name(name) {
        return Ok(None);
    }
    for kind in ["organizations", "users"] {
        let res = http
            .get(format!("https://huggingface.co/api/{kind}/{name}/avatar"))
            .timeout(Duration::from_secs(15))
            .send()
            .await
            .map_err(|e| e.to_string())?;
        match res.status().as_u16() {
            404 => continue,
            200 => {
                let json: Value = res.json().await.map_err(|e| e.to_string())?;
                return Ok(json["avatarUrl"].as_str().filter(|u| u.starts_with(AVATARS)).map(str::to_string));
            }
            // Rate limits and outages are errors, so the interface asks again later.
            status => return Err(format!("Hugging Face: HTTP {status}")),
        }
    }
    Ok(None)
}

pub async fn details(http: &reqwest::Client, hw: &Hardware, id: &str) -> Result<Model, String> {
    if !valid_repo(id) {
        return Err("invalid model id".into());
    }
    let res = http
        .get(format!("{API}/{id}"))
        .query(&[("blobs", "true")])
        .timeout(Duration::from_secs(25))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !res.status().is_success() {
        return Err(format!("Hugging Face: HTTP {}", res.status().as_u16()));
    }
    let raw: RawModel = res.json().await.map_err(|e| e.to_string())?;
    Ok(build(raw, hw, true))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_models_across_chunks() {
        let mut tail = Vec::new();
        let json = br#"[{"_id":"a"},{"_id":"b"},{"_id":"c"}]"#;
        let found: u64 = json.chunks(3).map(|c| count_marks(&mut tail, c)).sum();
        assert_eq!(found, 3);
    }

    #[test]
    fn finds_the_maker() {
        let tags = |t: &[&str]| t.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(maker_of(&tags(&["gguf", "base_model:Qwen/Qwen3-4B"])), Some("Qwen"));
        assert_eq!(maker_of(&tags(&["base_model:quantized:google/gemma-3-4b-it"])), Some("google"));
        assert_eq!(maker_of(&tags(&["gguf"])), None);
    }

    #[tokio::test]
    #[ignore = "network"]
    async fn live_avatars() {
        let http = reqwest::Client::new();
        assert!(avatar(&http, "Qwen").await.unwrap().is_some()); // organization
        assert!(avatar(&http, "bartowski").await.unwrap().is_some()); // user
        assert!(avatar(&http, "nonexistent-zz-12345").await.unwrap().is_none());
    }

    #[test]
    fn parses_file_names() {
        assert_eq!(quant_of("Qwen3-0.6B-Q4_K_M.gguf").as_deref(), Some("Q4_K_M"));
        assert_eq!(quant_of("model.q8_0.gguf").as_deref(), Some("Q8_0"));
        assert_eq!(quant_of("IQ2_XS/Big-IQ2_XS-00001-of-00002.gguf").as_deref(), Some("IQ2_XS"));
        assert_eq!(quant_of("Qwen3-0.6B-BF16.gguf").as_deref(), Some("BF16"));
        assert_eq!(quant_of("Qwen3.gguf"), None);
        assert_eq!(quant_of("bitnet-TQ1_0.gguf").as_deref(), Some("TQ1_0"));
        assert_eq!(quant_of("gpt-oss-20b-MXFP4_MOE.gguf").as_deref(), Some("MXFP4_MOE"));
        assert_eq!(quant_of("model-NVFP4.gguf").as_deref(), Some("NVFP4"));
        assert_eq!(quant_of("model-FP8.gguf").as_deref(), Some("FP8"));
        assert_eq!(split_base("a/b-00002-of-00003.gguf"), ("a/b.gguf".to_string(), Some(2)));
        assert_eq!(split_base("a/b.gguf"), ("a/b.gguf".to_string(), None));
        assert_eq!(params_from_name("Qwen3-0.6B-GGUF"), Some(600_000_000));
        assert_eq!(params_from_name("SmolLM2-135M-Instruct"), Some(135_000_000));
        assert_eq!(params_from_name("phi-Q4_K_M"), None);
        assert!(valid_repo("unsloth/Qwen3-0.6B-GGUF"));
        assert!(is_uncensored("someone/Qwen3-4B-Abliterated-GGUF", &[]));
        assert!(is_uncensored("someone/model", &["uncensored".to_string()]));
        assert!(!is_uncensored("unsloth/Qwen3-0.6B-GGUF", &["conversational".to_string()]));
        assert!(!valid_repo("../etc"));
    }

    #[tokio::test]
    #[ignore = "network"]
    async fn live_search_and_details() {
        let http = reqwest::Client::new();
        let hw = Hardware::detect();
        let q = Query { search: "qwen3".into(), kind: "chat".into(), language: "en".into(), ..Default::default() };
        let steps = std::sync::Mutex::new(Vec::new());
        let page = search(&http, &hw, &q, None, |p| steps.lock().unwrap().push(p)).await.unwrap();
        let steps = steps.into_inner().unwrap();
        println!("progress steps: {} {:?}..{:?}", steps.len(), steps.first(), steps.last());
        assert!(steps.len() > 3 && steps.is_sorted());
        assert_eq!(page.items.len(), 1000);
        println!("total matching: {:?}", page.total);
        assert!(page.total.unwrap() > 1000);
        let m = &page.items[0];
        println!("{} params={:?} ctx={:?} reasoning={:?} quants={:?}", m.id, m.params, m.context, m.reasoning, m.quants);
        let page2 = search(&http, &hw, &q, page.next.clone(), |_| {}).await.unwrap();
        assert_ne!(page2.items[0].id, page.items[0].id);
        assert_eq!(page2.total, None);

        let known = page.items.iter().filter(|m| m.compat.is_some()).count();
        println!("models with an estimate: {known} of {}", page.items.len());
        assert!(known > 500);
        let d = details(&http, &hw, "unsloth/Qwen3-0.6B-GGUF").await.unwrap();
        let files = d.files.unwrap();
        assert!(files.iter().all(|f| f.size > 0));
        let rec = &files[d.recommended.unwrap()];
        println!("recommended {} {} bytes -> {}", rec.name, rec.size, rec.compat);
        // The estimate must land near the real file.
        let est = d.est_size.unwrap() as f64;
        println!("estimated {:?} {} bytes ({:+.0}%)", d.est_quant, est, (est / rec.size as f64 - 1.0) * 100.0);
        assert_eq!(d.est_quant.as_deref(), rec.quant.as_deref());
        assert!((est / rec.size as f64 - 1.0).abs() < 0.2);
        assert_eq!(d.reasoning, Some(true));
    }
}
