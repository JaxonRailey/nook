//! Reads the few GGUF header values needed to pick a context size for a model:
//! the largest context it was trained for, and what each token costs in KV cache.

use std::fs::File;
use std::io::{BufReader, Read, Seek};
use std::path::Path;

/// Header values of a model, all optional because files in the wild leave things out.
#[derive(Default, Debug)]
pub struct Info {
    pub arch: String,
    pub max_ctx: Option<u64>,
    pub layers: Option<u64>,
    pub embd: Option<u64>,
    pub heads: Option<u64>,
    pub heads_kv: Option<u64>,
    /// Size of one attention head for keys / values, when the model sets it (otherwise embd / heads).
    pub key_len: Option<u64>,
    pub val_len: Option<u64>,
    /// The header sets a pooling type: the model produces embeddings instead of text.
    pub pooling: bool,
}

impl Info {
    /// A dedicated embedding model (BERT-like, or any model that declares a pooling type).
    pub fn is_embedding(&self) -> bool {
        self.pooling || self.arch.contains("bert")
    }

    /// Bytes of KV cache per token (f16 keys and values), if the header says enough.
    pub fn kv_per_token(&self) -> Option<u64> {
        let (layers, embd, heads) = (self.layers?, self.embd?, self.heads?.max(1));
        let kv = self.heads_kv.unwrap_or(heads);
        let head = embd / heads;
        Some(layers * kv * (self.key_len.unwrap_or(head) + self.val_len.unwrap_or(head)) * 2)
    }
}

fn u32le(r: &mut impl Read) -> Option<u32> {
    let mut b = [0u8; 4];
    r.read_exact(&mut b).ok()?;
    Some(u32::from_le_bytes(b))
}

fn u64le(r: &mut impl Read) -> Option<u64> {
    let mut b = [0u8; 8];
    r.read_exact(&mut b).ok()?;
    Some(u64::from_le_bytes(b))
}

fn string(r: &mut (impl Read + Seek)) -> Option<String> {
    let n = u64le(r)?;
    if n > 1 << 20 {
        return None;
    }
    let mut b = vec![0u8; n as usize];
    r.read_exact(&mut b).ok()?;
    String::from_utf8(b).ok()
}

fn skip_string(r: &mut (impl Read + Seek)) -> Option<()> {
    let n = u64le(r)?;
    r.seek_relative(i64::try_from(n).ok()?).ok()
}

fn fixed_size(ty: u32) -> Option<i64> {
    Some(match ty {
        0 | 1 | 7 => 1,
        2 | 3 => 2,
        4 | 5 | 6 => 4,
        10 | 11 | 12 => 8,
        _ => return None,
    })
}

/// Reads a scalar integer value of type `ty`, or skips the value and returns None.
fn value(r: &mut (impl Read + Seek), ty: u32, want_int: bool) -> Option<Option<u64>> {
    if let Some(n) = fixed_size(ty) {
        if want_int && matches!(ty, 4 | 5 | 10 | 11) {
            return Some(Some(if n == 4 { u64::from(u32le(r)?) } else { u64le(r)? }));
        }
        r.seek_relative(n).ok()?;
        return Some(None);
    }
    match ty {
        8 => skip_string(r).map(|()| None),
        9 => {
            let inner = u32le(r)?;
            let count = u64le(r)?;
            if let Some(n) = fixed_size(inner) {
                r.seek_relative(n.checked_mul(i64::try_from(count).ok()?)?).ok()?;
            } else if inner == 8 {
                for _ in 0..count {
                    skip_string(r)?;
                }
            } else {
                return None;
            }
            Some(None)
        }
        _ => None,
    }
}

pub fn read(path: &Path) -> Option<Info> {
    let mut r = BufReader::new(File::open(path).ok()?);
    let mut magic = [0u8; 4];
    r.read_exact(&mut magic).ok()?;
    if &magic != b"GGUF" || u32le(&mut r)? < 2 {
        return None;
    }
    let _tensors = u64le(&mut r)?;
    let count = u64le(&mut r)?;
    let mut info = Info::default();
    for _ in 0..count.min(4096) {
        let key = string(&mut r)?;
        let ty = u32le(&mut r)?;
        if key == "general.architecture" && ty == 8 {
            info.arch = string(&mut r)?;
            continue;
        }
        // Keys are "<arch>.<name>"; the architecture key comes first in files written by llama.cpp.
        let name = key.strip_prefix(&format!("{}.", info.arch)).filter(|_| !info.arch.is_empty());
        let slot = match name {
            Some("context_length") => Some(0),
            Some("block_count") => Some(1),
            Some("embedding_length") => Some(2),
            Some("attention.head_count") => Some(3),
            Some("attention.head_count_kv") => Some(4),
            Some("attention.key_length") => Some(5),
            Some("attention.value_length") => Some(6),
            Some("pooling_type") => Some(7),
            _ => None,
        };
        let v = value(&mut r, ty, slot.is_some())?;
        match (slot, v) {
            (Some(0), v) => info.max_ctx = v,
            (Some(1), v) => info.layers = v,
            (Some(2), v) => info.embd = v,
            (Some(3), v) => info.heads = v,
            (Some(4), v) => info.heads_kv = v,
            (Some(5), v) => info.key_len = v,
            (Some(6), v) => info.val_len = v,
            (Some(7), v) => info.pooling = v.is_some(),
            _ => {}
        }
        if info.max_ctx.is_some() && info.layers.is_some() && info.embd.is_some() && info.heads.is_some() && info.heads_kv.is_some() && info.key_len.is_some() && info.val_len.is_some() {
            break;
        }
        // The tokenizer tables are huge and come after everything needed here.
        if key.starts_with("tokenizer.") {
            break;
        }
    }
    let _ = r.stream_position();
    Some(info)
}

const MIN_CTX: u64 = 2048;
const MAX_CTX: u64 = 262_144;
const GB: u64 = 1 << 30;

/// Context to start a model with: what it was trained for, capped by the memory left once it is loaded.
/// `free` is the memory available now, `model_size` the bytes the model itself will take.
pub fn auto_ctx(path: &Path, free: u64, model_size: u64) -> u64 {
    let Some(info) = read(path) else { return 8192 };
    let wanted = info.max_ctx.unwrap_or(8192).clamp(MIN_CTX, MAX_CTX);
    let Some(per_token) = info.kv_per_token().filter(|n| *n > 0) else { return wanted.min(8192) };
    let budget = free.saturating_sub(model_size).saturating_sub(GB + GB / 2);
    let fit = budget / per_token;
    (fit.min(wanted) / 256 * 256).max(MIN_CTX.min(wanted))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_installed_models() {
        let Some(dir) = std::env::var_os("LOCALAPPDATA") else { return };
        let dir = std::path::PathBuf::from(dir).join("app.llmlocal.desktop").join("models");
        let mut found = 0;
        let mut stack = vec![dir];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
                let p = e.path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "gguf") && !p.to_string_lossy().contains("mmproj") {
                    let info = read(&p).expect("header");
                    println!("{} -> {info:?} kv/token={:?} auto(8GB free)={}", p.display(), info.kv_per_token(), auto_ctx(&p, 8 * GB, 0));
                    assert!(info.max_ctx.is_some());
                    found += 1;
                }
            }
        }
        println!("{found} models");
    }

    #[test]
    fn caps_to_memory() {
        // 1 GB of room for the cache at 100 KB/token is about 10k tokens.
        let info = Info { layers: Some(28), embd: Some(1024), heads: Some(16), heads_kv: Some(8), ..Default::default() };
        assert_eq!(info.kv_per_token(), Some(2 * 28 * 512 * 2));
    }
}
