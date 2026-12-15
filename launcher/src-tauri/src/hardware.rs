use serde::Serialize;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Hardware {
    pub gpu: Option<String>,
    pub vendor_id: Option<u32>,
    pub vram_bytes: Option<usize>,
    pub budget_bytes: Option<u64>,
    pub logical_cores: usize,
    pub physical_cores: Option<usize>,
    pub efficiency_classes: Option<Vec<(u8, usize)>>,
    pub refresh_hz: Option<u32>,
    pub ram_bytes: Option<u64>,
    pub display_width: Option<u32>,
    pub display_height: Option<u32>,
    pub driver_version: Option<String>,
    pub adapter_identity: Option<String>,
    pub cpu: Option<String>,
    pub device_id: Option<u32>,
    os: String,
}

#[cfg(windows)]
pub fn detect() -> Hardware {
    use windows::{
        Wdk::System::SystemServices::RtlGetVersion,
        Win32::{
            Graphics::Gdi::{EnumDisplaySettingsW, DEVMODEW, ENUM_CURRENT_SETTINGS},
            Graphics::Dxgi::{
                CreateDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE,
                DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE, IDXGIAdapter1, IDXGIAdapter3, IDXGIDevice, IDXGIFactory1, IDXGIFactory6,
                DXGI_MEMORY_SEGMENT_GROUP_LOCAL,
            },
            System::{SystemInformation::{OSVERSIONINFOW, MEMORYSTATUSEX, GlobalMemoryStatusEx, GetLogicalProcessorInformationEx, RelationProcessorCore},
                Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW}},
            UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN},
        },
        core::Interface,
    };

    let mut version = OSVERSIONINFOW {
        dwOSVersionInfoSize: std::mem::size_of::<OSVERSIONINFOW>() as u32,
        ..Default::default()
    };
    // DXGI fills the adapter descriptor and ntdll fills the sized version structure.
    let adapter = unsafe {
        CreateDXGIFactory1::<IDXGIFactory1>()
            .ok()
            .and_then(|factory| {
                let preferred = factory.cast::<IDXGIFactory6>().ok();
                (0..)
                    .map_while(|index| {
                        preferred
                            .as_ref()
                            .map_or_else(
                                || factory.EnumAdapters1(index),
                                |factory| {
                                    factory.EnumAdapterByGpuPreference::<IDXGIAdapter1>(
                                        index,
                                        DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE,
                                    )
                                },
                            )
                            .ok()
                    })
                    .filter_map(|adapter| adapter.GetDesc1().ok().map(|desc| (adapter, desc)))
                    .find(|(_, desc)| desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 == 0
                        && (desc.VendorId, desc.DeviceId) != (0x1414, 0x8c)
                        && (desc.DedicatedVideoMemory > 0 || matches!(desc.VendorId, 0x10de | 0x1002 | 0x8086)))
            })
    };
    let os = if unsafe { RtlGetVersion(&mut version) }.is_ok() {
        let name = if version.dwBuildNumber >= 22000 {
            "Windows 11"
        } else {
            "Windows"
        };
        format!(
            "{name} · {}.{}.{}",
            version.dwMajorVersion, version.dwMinorVersion, version.dwBuildNumber
        )
    } else {
        "Windows".into()
    };
    let mut memory = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    let ram_bytes = unsafe { GlobalMemoryStatusEx(&mut memory) }.ok().map(|_| memory.ullTotalPhys);
    let dimension = |metric| u32::try_from(unsafe { GetSystemMetrics(metric) }).ok().filter(|v| *v > 0);
    let budget_bytes = adapter.as_ref().and_then(|(a, _)| a.cast::<IDXGIAdapter3>().ok()).and_then(|a| {
        let mut info = Default::default();
        unsafe { a.QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, &mut info) }.ok().map(|_| info.Budget)
    });
    // DXGI returns a UMD version hint, not a guarantee of the active D3D12 driver build.
    let driver = adapter.as_ref().and_then(|(a, _)| unsafe { a.CheckInterfaceSupport(&IDXGIDevice::IID) }.ok().map(|v| v as u64));
    let driver_version = driver.map(|v| format!("{v:016x}"));
    let adapter_identity = adapter.as_ref().and_then(|(_, d)| driver.map(|v| format!(
        "{:08x}:{:08x}:{:08x}:{:08x}:{:08x}:{:08x}:{:016x}", d.VendorId, d.DeviceId, d.SubSysId, d.Revision,
        d.AdapterLuid.HighPart as u32, d.AdapterLuid.LowPart, v)));
    let mut cpu_text = [0u16; 256];
    let mut cpu_size = std::mem::size_of_val(&cpu_text) as u32;
    let cpu = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE,
        windows::core::w!("HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0"),
        windows::core::w!("ProcessorNameString"), RRF_RT_REG_SZ, None,
        Some(cpu_text.as_mut_ptr().cast()), Some(&mut cpu_size)) }.ok().ok()
        .map(|_| String::from_utf16_lossy(&cpu_text).trim_matches('\0').trim().to_owned())
        .filter(|s| !s.is_empty());
    let mut length = 0u32;
    // Query the required buffer size first; Windows returns variable-sized records.
    let _ = unsafe { GetLogicalProcessorInformationEx(RelationProcessorCore, None, &mut length) };
    let topology = if (10..=1024*1024).contains(&length) {
        let mut buffer = vec![0u64; (length as usize).div_ceil(8)];
        let capacity = length;
        if unsafe { GetLogicalProcessorInformationEx(RelationProcessorCore, Some(buffer.as_mut_ptr().cast()), &mut length) }.is_ok() && length <= capacity {
            // Aligned, initialized allocation; only the reported bytes are parsed.
            parse_core_records(unsafe { std::slice::from_raw_parts(buffer.as_ptr().cast::<u8>(), length as usize) })
        } else { None }
    } else { None };
    let mut mode = DEVMODEW { dmSize: std::mem::size_of::<DEVMODEW>() as u16, ..Default::default() };
    let refresh_hz = unsafe { EnumDisplaySettingsW(windows::core::PCWSTR::null(), ENUM_CURRENT_SETTINGS, &mut mode) }.as_bool()
        .then_some(mode.dmDisplayFrequency).filter(|v| *v > 1);
    Hardware {
        physical_cores: topology.as_ref().map(|classes| classes.iter().map(|(_,n)| n).sum()),
        efficiency_classes: topology, refresh_hz,
        gpu: adapter.as_ref().map(|(_, desc)| {
            String::from_utf16_lossy(&desc.Description)
                .trim_end_matches('\0')
                .to_owned()
        }),
        vendor_id: adapter.as_ref().map(|(_, desc)| desc.VendorId),
        device_id: adapter.as_ref().map(|(_, desc)| desc.DeviceId),
        vram_bytes: adapter.map(|(_, desc)| desc.DedicatedVideoMemory),
        budget_bytes, ram_bytes, driver_version, adapter_identity, cpu,
        display_width: dimension(SM_CXSCREEN), display_height: dimension(SM_CYSCREEN),
        logical_cores: std::thread::available_parallelism().map_or(1, usize::from),
        os,
    }
}

#[cfg(not(windows))]
pub fn detect() -> Hardware {
    Hardware {
        physical_cores: None, efficiency_classes: None, refresh_hz: None,
        gpu: None,
        vendor_id: None,
        vram_bytes: None, budget_bytes: None, ram_bytes: None,
        display_width: None, display_height: None, driver_version: None, device_id: None, adapter_identity: None, cpu: None,
        logical_cores: std::thread::available_parallelism().map_or(1, usize::from),
        os: std::env::consts::OS.to_owned(),
    }
}

// SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX begins with Relationship and Size
// (DWORD each). For RelationProcessorCore, PROCESSOR_RELATIONSHIP begins with
// Flags then EfficiencyClass. Do not cast a short variable-length record to
// the maximum-sized union. One core record represents one physical core.
fn parse_core_records(mut bytes: &[u8]) -> Option<Vec<(u8, usize)>> {
    let mut counts = std::collections::BTreeMap::new();
    while !bytes.is_empty() {
        let relationship = u32::from_le_bytes(bytes.get(..4)?.try_into().ok()?);
        let size = u32::from_le_bytes(bytes.get(4..8)?.try_into().ok()?) as usize;
        if relationship != 0 || size < 10 || size > bytes.len() { return None; }
        *counts.entry(bytes[9]).or_insert(0usize) += 1;
        bytes = &bytes[size..];
    }
    (!counts.is_empty()).then(|| counts.into_iter().collect())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn variable_core_records_reject_truncation_and_count_classes() {
        let mut data = vec![0u8; 32];
        data[4..8].copy_from_slice(&16u32.to_le_bytes());
        data[20..24].copy_from_slice(&16u32.to_le_bytes());
        data[25] = 1;
        assert_eq!(parse_core_records(&data), Some(vec![(0,1),(1,1)]));
        assert!(parse_core_records(&data[..31]).is_none());
        data[4..8].fill(0); assert!(parse_core_records(&data).is_none());
    }
}
