//! Метрики ЦП/ОЗУ через WinAPI, GPU через PDH и DXGI; без фоновых потоков.
use crate::win::{
    CloseHandle, EmptyWorkingSet, EnumProcesses, GetDiskFreeSpaceExW, GetLogicalDrives,
    GetSystemTimes, GlobalMemoryStatusEx, NtSetSystemInformation, OpenProcess,
    RtlAdjustPrivilege, SetProcessWorkingSetSizeEx, FILETIME, MEMORYSTATUSEX,
};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

static PREV_IDLE: AtomicU64 = AtomicU64::new(0);
static PREV_KERNEL: AtomicU64 = AtomicU64::new(0);
static PREV_USER: AtomicU64 = AtomicU64::new(0);
static HAS_PREV: AtomicU32 = AtomicU32::new(0);
static CPU_PCT: AtomicU32 = AtomicU32::new(0); // bits of f32
static RAM_USED: AtomicU64 = AtomicU64::new(0);
static RAM_TOTAL: AtomicU64 = AtomicU64::new(0);
static GPU_MONITOR: OnceLock<Option<Mutex<GpuMonitor>>> = OnceLock::new();

#[derive(Clone, Copy)]
pub struct GpuSample {
    pub utilization: f32,
    pub memory_used: u64,
    pub memory_total: u64,
}

#[derive(Clone)]
pub struct DiskSample {
    pub name: String,
    pub used: u64,
    pub total: u64,
}

pub fn disks() -> Vec<DiskSample> {
    unsafe {
        let mask = GetLogicalDrives();
        let mut result = Vec::new();
        for index in 0..26 {
            if mask & (1 << index) == 0 {
                continue;
            }
            let name = format!("{}:", (b'A' + index) as char);
            let mut path = name.encode_utf16().chain(std::iter::once(b'\\' as u16)).collect::<Vec<_>>();
            path.push(0);
            let mut available = 0u64;
            let mut total = 0u64;
            let mut free = 0u64;
            if GetDiskFreeSpaceExW(path.as_ptr(), &mut available, &mut total, &mut free) != 0
                && total > 0
            {
                result.push(DiskSample {
                    name,
                    used: total.saturating_sub(free),
                    total,
                });
            }
        }
        result
    }
}

struct GpuMonitor {
    query: isize,
    engine: isize,
    dedicated: isize,
    memory_total: u64,
    collect_error_logged: bool,
}

#[repr(C)]
struct PdhCounterValue {
    status: u32,
    value: PdhValue,
}

#[repr(C)]
union PdhValue {
    long_value: i32,
    large_value: i64,
    double_value: f64,
    ansi_string: *mut i8,
    wide_string: *mut u16,
}

#[repr(C)]
struct PdhCounterValueItem {
    name: *mut u16,
    value: PdhCounterValue,
}

#[repr(C)]
struct Guid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

#[repr(C)]
struct Luid {
    low_part: u32,
    high_part: i32,
}

#[repr(C)]
struct DxgiAdapterDesc {
    description: [u16; 128],
    vendor_id: u32,
    device_id: u32,
    sub_sys_id: u32,
    revision: u32,
    dedicated_video_memory: usize,
    dedicated_system_memory: usize,
    shared_system_memory: usize,
    adapter_luid: Luid,
}

#[link(name = "pdh")]
extern "system" {
    fn PdhOpenQueryW(source: *const u16, user_data: usize, query: *mut isize) -> i32;
    fn PdhAddEnglishCounterW(
        query: isize,
        path: *const u16,
        user_data: usize,
        counter: *mut isize,
    ) -> i32;
    fn PdhCollectQueryData(query: isize) -> i32;
    fn PdhGetFormattedCounterArrayW(
        counter: isize,
        format: u32,
        buffer_size: *mut u32,
        item_count: *mut u32,
        buffer: *mut PdhCounterValueItem,
    ) -> i32;
    fn PdhCloseQuery(query: isize) -> i32;
}

#[link(name = "dxgi")]
extern "system" {
    fn CreateDXGIFactory(iid: *const Guid, factory: *mut *mut std::ffi::c_void) -> i32;
}

fn ft(t: FILETIME) -> u64 {
    ((t.dwHighDateTime as u64) << 32) | t.dwLowDateTime as u64
}

/// Вызывается раз в секунду из главного таймера.
pub fn sample(sample_gpu: bool) {
    unsafe {
        let mut idle = FILETIME {
            dwLowDateTime: 0,
            dwHighDateTime: 0,
        };
        let mut kernel = FILETIME {
            dwLowDateTime: 0,
            dwHighDateTime: 0,
        };
        let mut user = FILETIME {
            dwLowDateTime: 0,
            dwHighDateTime: 0,
        };
        if GetSystemTimes(&mut idle, &mut kernel, &mut user) != 0 {
            let (i, k, u) = (ft(idle), ft(kernel), ft(user));
            if HAS_PREV.swap(1, Ordering::Relaxed) == 1 {
                let total = (k + u).saturating_sub(
                    PREV_KERNEL.load(Ordering::Relaxed) + PREV_USER.load(Ordering::Relaxed),
                );
                let idled = i.saturating_sub(PREV_IDLE.load(Ordering::Relaxed));
                if total > 0 {
                    let pct = 100.0 * (total - idled) as f64 / total as f64;
                    CPU_PCT.store((pct.clamp(0.0, 100.0) as f32).to_bits(), Ordering::Relaxed);
                }
            }
            PREV_IDLE.store(i, Ordering::Relaxed);
            PREV_KERNEL.store(k, Ordering::Relaxed);
            PREV_USER.store(u, Ordering::Relaxed);
        }

        let mut ms = MEMORYSTATUSEX {
            dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
            dwMemoryLoad: 0,
            ullTotalPhys: 0,
            ullAvailPhys: 0,
            ullTotalPageFile: 0,
            ullAvailPageFile: 0,
            ullTotalVirtual: 0,
            ullAvailVirtual: 0,
            ullAvailExtendedVirtual: 0,
        };
        if GlobalMemoryStatusEx(&mut ms) != 0 {
            RAM_TOTAL.store(ms.ullTotalPhys, Ordering::Relaxed);
            RAM_USED.store(
                ms.ullTotalPhys.saturating_sub(ms.ullAvailPhys),
                Ordering::Relaxed,
            );
        }
    }

    if sample_gpu {
        let monitor = GPU_MONITOR.get_or_init(|| match GpuMonitor::new() {
            Ok(monitor) => Some(Mutex::new(monitor)),
            Err(error) => {
                crate::config::log(&format!("GPU counters: {error}"));
                None
            }
        });
        if let Some(monitor) = monitor {
            if let Ok(mut monitor) = monitor.lock() {
                if let Some(sample) = monitor.sample() {
                    GPU_UTILIZATION.store(sample.utilization.to_bits(), Ordering::Relaxed);
                    GPU_MEMORY_USED.store(sample.memory_used, Ordering::Relaxed);
                    GPU_MEMORY_TOTAL.store(sample.memory_total, Ordering::Relaxed);
                    GPU_AVAILABLE.store(1, Ordering::Relaxed);
                } else {
                    GPU_AVAILABLE.store(0, Ordering::Relaxed);
                }
            }
        }
    }
}

pub fn cpu_percent() -> f32 {
    f32::from_bits(CPU_PCT.load(Ordering::Relaxed))
}

pub fn ram() -> (u64, u64) {
    (
        RAM_USED.load(Ordering::Relaxed),
        RAM_TOTAL.load(Ordering::Relaxed),
    )
}

pub fn release_ram() -> bool {
    unsafe {
        let mut privilege_enabled = 0i8;
        let _ = RtlAdjustPrivilege(13, 1, 0, &mut privilege_enabled);

        let mut trim_working_sets: u32 = 1;
        let working_sets_trimmed = NtSetSystemInformation(
            80,
            (&mut trim_working_sets as *mut u32).cast(),
            4,
        ) == 0;

        let mut purge_standby_list: u32 = 4;
        let standby_purged = NtSetSystemInformation(
            80,
            (&mut purge_standby_list as *mut u32).cast(),
            4,
        ) == 0;

        let mut process_ids = [0u32; 4096];
        let mut bytes_needed = 0u32;
        if EnumProcesses(
            process_ids.as_mut_ptr(),
            (process_ids.len() * std::mem::size_of::<u32>()) as u32,
            &mut bytes_needed,
        ) == 0
        {
            return false;
        }

        let count = (bytes_needed as usize / std::mem::size_of::<u32>())
            .min(process_ids.len());
        let mut cleared = 0usize;
        for &process_id in &process_ids[..count] {
            if process_id == 0 {
                continue;
            }
            let process = OpenProcess(0x0100 | 0x0400, 0, process_id);
            if process != 0 {
                let trimmed = SetProcessWorkingSetSizeEx(
                    process,
                    usize::MAX,
                    usize::MAX,
                    0,
                ) != 0
                    || EmptyWorkingSet(process) != 0;
                if trimmed {
                    cleared += 1;
                }
                CloseHandle(process);
            }
        }
        standby_purged || working_sets_trimmed || cleared > 0
    }
}

static GPU_UTILIZATION: AtomicU32 = AtomicU32::new(0);
static GPU_MEMORY_USED: AtomicU64 = AtomicU64::new(0);
static GPU_MEMORY_TOTAL: AtomicU64 = AtomicU64::new(0);
static GPU_AVAILABLE: AtomicU32 = AtomicU32::new(0);

pub fn gpu() -> Option<GpuSample> {
    if GPU_AVAILABLE.load(Ordering::Relaxed) == 0 {
        return None;
    }
    Some(GpuSample {
        utilization: f32::from_bits(GPU_UTILIZATION.load(Ordering::Relaxed)),
        memory_used: GPU_MEMORY_USED.load(Ordering::Relaxed),
        memory_total: GPU_MEMORY_TOTAL.load(Ordering::Relaxed),
    })
}

impl GpuMonitor {
    fn new() -> Result<Self, String> {
        let mut query = 0;
        let status = unsafe { PdhOpenQueryW(std::ptr::null(), 0, &mut query) };
        if status != 0 {
            return Err(format!("PdhOpenQueryW failed: 0x{:08X}", status as u32));
        }

        let mut engine = 0;
        let mut dedicated = 0;
        let engine_path: Vec<u16> = "\\GPU Engine(*)\\Utilization Percentage"
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let memory_path: Vec<u16> = "\\GPU Adapter Memory(*)\\Dedicated Usage"
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let engine_status =
            unsafe { PdhAddEnglishCounterW(query, engine_path.as_ptr(), 0, &mut engine) };
        let memory_status =
            unsafe { PdhAddEnglishCounterW(query, memory_path.as_ptr(), 0, &mut dedicated) };
        if engine_status != 0 || memory_status != 0 {
            unsafe { PdhCloseQuery(query) };
            return Err(format!(
                "PdhAddEnglishCounterW failed: engine=0x{:08X}, memory=0x{:08X}",
                engine_status as u32, memory_status as u32
            ));
        }

        Ok(Self {
            query,
            engine,
            dedicated,
            memory_total: dxgi_dedicated_memory(),
            collect_error_logged: false,
        })
    }

    fn sample(&mut self) -> Option<GpuSample> {
        let status = unsafe { PdhCollectQueryData(self.query) };
        if status != 0 {
            if !self.collect_error_logged {
                crate::config::log(&format!(
                    "GPU PdhCollectQueryData failed: 0x{:08X}",
                    status as u32
                ));
                self.collect_error_logged = true;
            }
            return None;
        }
        let engine_values = counter_values(self.engine)?;
        let memory_values = counter_values(self.dedicated)?;
        if engine_values.is_empty() || memory_values.is_empty() {
            return None;
        }

        let utilization = engine_values
            .into_iter()
            .fold(0.0f64, f64::max)
            .clamp(0.0, 100.0) as f32;
        let memory_used = memory_values
            .into_iter()
            .filter(|value| *value > 0.0)
            .sum::<f64>() as u64;
        Some(GpuSample {
            utilization,
            memory_used,
            memory_total: self.memory_total,
        })
    }
}

impl Drop for GpuMonitor {
    fn drop(&mut self) {
        unsafe {
            PdhCloseQuery(self.query);
        }
    }
}

fn counter_values(counter: isize) -> Option<Vec<f64>> {
    const PDH_FMT_DOUBLE: u32 = 0x0000_0200;
    const PDH_MORE_DATA: i32 = 0x8000_07D2u32 as i32;
    let mut buffer_size = 0;
    let mut item_count = 0;
    let status = unsafe {
        PdhGetFormattedCounterArrayW(
            counter,
            PDH_FMT_DOUBLE,
            &mut buffer_size,
            &mut item_count,
            std::ptr::null_mut(),
        )
    };
    if status != PDH_MORE_DATA || buffer_size == 0 {
        return None;
    }
    let words =
        (buffer_size as usize + std::mem::size_of::<usize>() - 1) / std::mem::size_of::<usize>();
    let mut buffer = vec![0usize; words];
    let status = unsafe {
        PdhGetFormattedCounterArrayW(
            counter,
            PDH_FMT_DOUBLE,
            &mut buffer_size,
            &mut item_count,
            buffer.as_mut_ptr() as *mut PdhCounterValueItem,
        )
    };
    if status != 0 {
        return None;
    }

    let items = buffer.as_ptr() as *const PdhCounterValueItem;
    let mut values = Vec::with_capacity(item_count as usize);
    for index in 0..item_count as usize {
        let item = unsafe { &*items.add(index) };
        if item.value.status <= 1 {
            values.push(unsafe { item.value.value.double_value });
        }
    }
    Some(values)
}

fn dxgi_dedicated_memory() -> u64 {
    type EnumAdapters =
        unsafe extern "system" fn(*mut std::ffi::c_void, u32, *mut *mut std::ffi::c_void) -> i32;
    type GetDesc = unsafe extern "system" fn(*mut std::ffi::c_void, *mut DxgiAdapterDesc) -> i32;
    type Release = unsafe extern "system" fn(*mut std::ffi::c_void) -> u32;

    let iid = Guid {
        data1: 0x7b7166ec,
        data2: 0x21c7,
        data3: 0x44ae,
        data4: [0xb2, 0x1a, 0xc9, 0xae, 0x32, 0x1a, 0xe3, 0x69],
    };
    let mut factory = std::ptr::null_mut();
    if unsafe { CreateDXGIFactory(&iid, &mut factory) } < 0 || factory.is_null() {
        return 0;
    }

    let factory_vtable = unsafe { *(factory as *mut *mut *mut std::ffi::c_void) };
    let enumerate: EnumAdapters = unsafe { std::mem::transmute(*factory_vtable.add(7)) };
    let release_factory: Release = unsafe { std::mem::transmute(*factory_vtable.add(2)) };
    let mut total = 0u64;
    for index in 0.. {
        let mut adapter = std::ptr::null_mut();
        if unsafe { enumerate(factory, index, &mut adapter) } < 0 || adapter.is_null() {
            break;
        }
        let adapter_vtable = unsafe { *(adapter as *mut *mut *mut std::ffi::c_void) };
        let get_desc: GetDesc = unsafe { std::mem::transmute(*adapter_vtable.add(8)) };
        let release_adapter: Release = unsafe { std::mem::transmute(*adapter_vtable.add(2)) };
        let mut desc: DxgiAdapterDesc = unsafe { std::mem::zeroed() };
        if unsafe { get_desc(adapter, &mut desc) } >= 0 {
            total = total.saturating_add(desc.dedicated_video_memory as u64);
        }
        unsafe { release_adapter(adapter) };
    }
    unsafe { release_factory(factory) };
    total
}
