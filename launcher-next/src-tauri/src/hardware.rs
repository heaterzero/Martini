// SPDX-License-Identifier: GPL-3.0-or-later
//! Read-only host facts. Cached once per launcher process.
use serde::Serialize;
use std::sync::OnceLock;

#[derive(Clone, Debug, Serialize)]
pub struct Adapter {
    name: String,
    dedicated_bytes: u64,
    shared_bytes: u64,
    recommendation: Option<&'static str>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Snapshot {
    logical_processors_available: Option<usize>,
    physical_memory_bytes: Option<u64>,
    adapters: Vec<Adapter>,
}

fn recommended_console(dedicated_bytes: u64) -> Option<&'static str> {
    const GIB: u64 = 1 << 30;
    match dedicated_bytes {
        0 => None, // UMA/unknown is not equivalent to zero usable VRAM.
        n if n < 11 * GIB => Some("series-s"),
        _ => Some("series-x"),
    }
}

#[cfg(windows)]
fn detect() -> Result<Snapshot, String> {
    use windows::Win32::Graphics::Dxgi::{
        CreateDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE, DXGI_ERROR_NOT_FOUND, IDXGIFactory1,
    };
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    // These APIs only enumerate and query the system; no GPU device or
    // utility subprocess is created, and no graphics preferences are set.
    let factory: IDXGIFactory1 = unsafe { CreateDXGIFactory1() }.map_err(|e| e.to_string())?;
    let mut adapters = Vec::new();
    for index in 0..64u32 {
        let adapter = match unsafe { factory.EnumAdapters1(index) } {
            Ok(adapter) => adapter,
            Err(e) if e.code() == DXGI_ERROR_NOT_FOUND => break,
            Err(e) => return Err(format!("Adapter enumeration failed: {e}")),
        };
        let desc = unsafe { adapter.GetDesc1() }.map_err(|e| e.to_string())?;
        if desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 {
            continue;
        }
        let end = desc.Description.iter().position(|&unit| unit == 0).unwrap_or(desc.Description.len());
        let name = String::from_utf16_lossy(&desc.Description[..end]);
        let dedicated_bytes = desc.DedicatedVideoMemory as u64;
        adapters.push(Adapter {
            name,
            dedicated_bytes,
            shared_bytes: desc.SharedSystemMemory as u64,
            recommendation: recommended_console(dedicated_bytes),
        });
    }
    let mut memory: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    memory.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
    let physical_memory_bytes = (unsafe { GlobalMemoryStatusEx(&mut memory) } != 0)
        .then_some(memory.ullTotalPhys);
    Ok(Snapshot {
        logical_processors_available: std::thread::available_parallelism().ok().map(|n| n.get()),
        physical_memory_bytes,
        adapters,
    })
}

#[cfg(not(windows))]
fn detect() -> Result<Snapshot, String> {
    Err("Native DXGI hardware detection is available on Windows only.".into())
}

pub fn cached() -> Result<Snapshot, String> {
    static SNAPSHOT: OnceLock<Result<Snapshot, String>> = OnceLock::new();
    SNAPSHOT.get_or_init(detect).clone()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recommendations_are_advisory_and_use_dedicated_memory_only() {
        assert_eq!(recommended_console(0), None);
        assert_eq!(recommended_console(8 << 30), Some("series-s"));
        assert_eq!(recommended_console((11 << 30) - 1), Some("series-s"));
        assert_eq!(recommended_console(16 << 30), Some("series-x"));
    }
}
