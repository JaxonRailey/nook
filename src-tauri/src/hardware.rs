use serde::Serialize;
use windows::core::w;
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE};
use windows::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

const GIB: u64 = 1 << 30;
/// Below this an adapter is an integrated GPU sharing system RAM.
const DEDICATED_MIN: u64 = 3 * GIB / 2;

#[derive(Serialize, Clone)]
pub struct Gpu {
    pub name: String,
    pub vram: u64,
    pub dedicated: bool,
    pub vendor: &'static str,
}

#[derive(Serialize, Clone)]
pub struct Hardware {
    pub cpu: String,
    pub cores: usize,
    pub ram_total: u64,
    pub ram_free: u64,
    pub gpus: Vec<Gpu>,
    /// VRAM of the best dedicated GPU, 0 if none.
    pub vram: u64,
    /// Engine build that suits this machine: cuda | vulkan | cpu
    pub backend: &'static str,
}

impl Hardware {
    pub fn detect() -> Self {
        let (ram_total, ram_free) = memory();
        let gpus = gpus();
        let best = gpus.iter().filter(|g| g.dedicated).max_by_key(|g| g.vram);
        let backend = match best {
            Some(g) if g.vendor == "nvidia" => "cuda",
            Some(_) => "vulkan",
            None => "cpu",
        };
        Self {
            cpu: cpu_name(),
            cores: std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1),
            ram_total,
            ram_free,
            vram: best.map(|g| g.vram).unwrap_or(0),
            gpus,
            backend,
        }
    }

    /// Estimated memory needed to run a GGUF of `size` bytes, and how well it fits:
    /// great (all in VRAM) | good | tight | no
    pub fn compat(&self, size: u64) -> (&'static str, u64) {
        let need = size + size / 10 + GIB;
        let ram = self.ram_total as f64;
        let vram = self.vram as f64;
        let n = need as f64;
        let level = if self.vram > 0 && n <= vram * 0.95 {
            "great"
        } else if n <= vram * 0.9 + ram * 0.6 {
            "good"
        } else if n <= vram * 0.9 + ram * 0.85 {
            "tight"
        } else {
            "no"
        };
        (level, need)
    }
}

/// Free physical memory right now, in bytes.
pub fn free_ram() -> u64 {
    memory().1
}

fn memory() -> (u64, u64) {
    let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    match unsafe { GlobalMemoryStatusEx(&mut m) } {
        Ok(()) => (m.ullTotalPhys, m.ullAvailPhys),
        Err(_) => (0, 0),
    }
}

fn cpu_name() -> String {
    let mut buf = [0u16; 128];
    let mut size = (buf.len() * 2) as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            w!("HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0"),
            w!("ProcessorNameString"),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    if status.is_err() {
        return "CPU".into();
    }
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len]).trim().to_string()
}

fn gpus() -> Vec<Gpu> {
    let mut out: Vec<Gpu> = Vec::new();
    let Ok(factory) = (unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }) else {
        return out;
    };
    let mut i = 0;
    while let Ok(adapter) = unsafe { factory.EnumAdapters1(i) } {
        i += 1;
        let Ok(desc) = (unsafe { adapter.GetDesc1() }) else { continue };
        if desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 {
            continue;
        }
        let len = desc.Description.iter().position(|&c| c == 0).unwrap_or(desc.Description.len());
        let name = String::from_utf16_lossy(&desc.Description[..len]);
        // The same adapter can be listed once per output.
        if out.iter().any(|g| g.name == name) {
            continue;
        }
        let vram = desc.DedicatedVideoMemory as u64;
        out.push(Gpu {
            name,
            vram,
            dedicated: vram >= DEDICATED_MIN,
            vendor: match desc.VendorId {
                0x10DE => "nvidia",
                0x1002 | 0x1022 => "amd",
                0x8086 => "intel",
                _ => "other",
            },
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hw(ram_gb: u64, vram_gb: u64) -> Hardware {
        Hardware {
            cpu: String::new(),
            cores: 8,
            ram_total: ram_gb * GIB,
            ram_free: 0,
            gpus: vec![],
            vram: vram_gb * GIB,
            backend: "cpu",
        }
    }

    #[test]
    fn compat_levels() {
        let cpu_only = hw(16, 0);
        assert_eq!(cpu_only.compat(2 * GIB).0, "good");
        assert_eq!(cpu_only.compat(10 * GIB).0, "tight");
        assert_eq!(cpu_only.compat(20 * GIB).0, "no");
        let gpu = hw(32, 12);
        assert_eq!(gpu.compat(8 * GIB).0, "great");
        assert_eq!(gpu.compat(20 * GIB).0, "good");
    }

    #[test]
    fn detects_this_machine() {
        let h = Hardware::detect();
        assert!(h.ram_total > GIB);
        assert!(!h.cpu.is_empty());
        println!("{}", serde_json::to_string_pretty(&h).unwrap());
    }
}
