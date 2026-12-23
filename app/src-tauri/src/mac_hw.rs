// ==================== MACOS NATIVE HARDWARE SENSORS (AppleSMC + IOKit) ====================

#[cfg(target_os = "macos")]
mod inner {
    use crate::{FanInfo, TempSensor};
    use std::ffi::{c_char, c_void, CStr};
    use std::process::Command;
    use std::ptr::null;
    use std::sync::{Mutex, OnceLock};
    use std::time::{Duration, Instant};

    #[repr(C)]
    struct CfOpaque {
        _private: [u8; 0],
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        static kCFTypeDictionaryKeyCallBacks: CfOpaque;
        static kCFTypeDictionaryValueCallBacks: CfOpaque;

        fn CFStringCreateWithCString(alloc: *const c_void, c_str: *const c_char, encoding: u32) -> *const c_void;
        fn CFStringGetCString(the_string: *const c_void, buffer: *mut c_char, buffer_size: isize, encoding: u32) -> bool;
        fn CFNumberCreate(alloc: *const c_void, the_type: isize, value_ptr: *const c_void) -> *const c_void;
        fn CFDictionaryCreate(
            alloc: *const c_void,
            keys: *const *const c_void,
            values: *const *const c_void,
            num_values: isize,
            key_callbacks: *const c_void,
            value_callbacks: *const c_void,
        ) -> *const c_void;
        fn CFArrayGetCount(the_array: *const c_void) -> isize;
        fn CFArrayGetValueAtIndex(the_array: *const c_void, idx: isize) -> *const c_void;
        fn CFRelease(cf: *const c_void);
    }

    #[link(name = "IOKit", kind = "framework")]
    extern "C" {
        fn IOHIDEventSystemClientCreate(allocator: *const c_void) -> *const c_void;
        fn IOHIDEventSystemClientSetMatching(client: *const c_void, matching: *const c_void);
        fn IOHIDEventSystemClientCopyServices(client: *const c_void) -> *const c_void;
        fn IOHIDServiceClientCopyProperty(service: *const c_void, key: *const c_void) -> *const c_void;
        fn IOHIDServiceClientCopyEvent(service: *const c_void, event_type: i64, options: i32, timestamp: i64) -> *const c_void;
        fn IOHIDEventGetFloatValue(event: *const c_void, field: u32) -> f64;

        fn IOServiceMatching(name: *const c_char) -> *const c_void;
        fn IOServiceGetMatchingService(main_port: u32, matching: *const c_void) -> u32;
        fn IOServiceOpen(service: u32, owning_task: u32, conn_type: u32, connect: *mut u32) -> i32;
        fn IOServiceClose(connect: u32) -> i32;
        fn IOObjectRelease(object: u32) -> i32;
        fn IOConnectCallStructMethod(
            connection: u32,
            selector: u32,
            input_struct: *const c_void,
            input_size: usize,
            output_struct: *mut c_void,
            output_size: *mut usize,
        ) -> i32;
    }

    extern "C" {
        static mach_task_self_: u32;
    }

    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    struct SmcVers {
        major: u8,
        minor: u8,
        build: u8,
        reserved: u8,
        release: u16,
    }

    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    struct SmcPLimitData {
        version: u16,
        length: u16,
        cpu_plimit: u32,
        gpu_plimit: u32,
        mem_plimit: u32,
    }

    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    struct SmcKeyInfo {
        data_size: u32,
        data_type: u32,
        data_attributes: u8,
    }

    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    struct SmcKeyData {
        key: u32,
        vers: SmcVers,
        p_limit_data: SmcPLimitData,
        key_info: SmcKeyInfo,
        result: u8,
        status: u8,
        data8: u8,
        _pad: u8,
        data32: u32,
        bytes: [u8; 32],
    }

    fn fourcc(k: &[u8; 4]) -> u32 {
        u32::from_be_bytes(*k)
    }

    fn open_smc() -> Option<u32> {
        unsafe {
            let matching = IOServiceMatching(c"AppleSMC".as_ptr());
            if matching.is_null() {
                return None;
            }
            let service = IOServiceGetMatchingService(0, matching);
            if service == 0 {
                return None;
            }
            let mut conn: u32 = 0;
            let res = IOServiceOpen(service, mach_task_self_, 0, &mut conn);
            IOObjectRelease(service);
            if res == 0 { Some(conn) } else { None }
        }
    }

    unsafe fn smc_read_with_size(conn: u32, key: &[u8; 4], data_size: u32) -> Option<[u8; 32]> {
        let mut input = SmcKeyData::default();
        let mut output = SmcKeyData::default();
        let size = std::mem::size_of::<SmcKeyData>();
        let mut out_size = size;

        input.key = fourcc(key);
        input.key_info.data_size = data_size;
        input.data8 = 5; // kSMCReadKey
        if IOConnectCallStructMethod(
            conn,
            2,
            &input as *const _ as *const c_void,
            size,
            &mut output as *mut _ as *mut c_void,
            &mut out_size,
        ) != 0
            || output.result != 0
        {
            return None;
        }
        Some(output.bytes)
    }

    unsafe fn smc_read(conn: u32, key: &[u8; 4]) -> Option<([u8; 32], u32, u32)> {
        let mut input = SmcKeyData::default();
        let mut output = SmcKeyData::default();
        let size = std::mem::size_of::<SmcKeyData>();
        let mut out_size = size;

        input.key = fourcc(key);
        input.data8 = 9; // kSMCGetKeyInfo
        if IOConnectCallStructMethod(conn, 2, &input as *const _ as *const c_void, size, &mut output as *mut _ as *mut c_void, &mut out_size) != 0
            || output.result != 0
        {
            return None;
        }
        let data_size = output.key_info.data_size;
        let data_type = output.key_info.data_type;

        let bytes = smc_read_with_size(conn, key, data_size)?;
        Some((bytes, data_size, data_type))
    }

    unsafe fn smc_key_at_index(conn: u32, index: u32) -> Option<[u8; 4]> {
        let mut input = SmcKeyData::default();
        let mut output = SmcKeyData::default();
        let size = std::mem::size_of::<SmcKeyData>();
        let mut out_size = size;
        input.data8 = 8; // kSMCGetKeyFromIndex
        input.data32 = index;
        if IOConnectCallStructMethod(conn, 2, &input as *const _ as *const c_void, size, &mut output as *mut _ as *mut c_void, &mut out_size) == 0
            && output.result == 0
        {
            Some(output.key.to_be_bytes())
        } else {
            None
        }
    }

    fn decode_temp(bytes: &[u8; 32], size: u32, dtype: u32) -> Option<f64> {
        let val = if dtype == fourcc(b"flt ") && size >= 4 {
            f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as f64
        } else if dtype == fourcc(b"sp78") && size >= 2 {
            (i16::from_be_bytes([bytes[0], bytes[1]]) as f64) / 256.0
        } else {
            return None;
        };
        if val.is_finite() && (12.0..=115.0).contains(&val) {
            Some((val * 10.0).round() / 10.0)
        } else {
            None
        }
    }

    fn decode_fan_rpm(bytes: &[u8; 32], size: u32, dtype: u32) -> u32 {
        if dtype == fourcc(b"flt ") && size >= 4 {
            let v = f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
            if v.is_finite() && v >= 0.0 {
                return v.round() as u32;
            }
        } else if dtype == fourcc(b"fpe2") && size >= 2 {
            return (u16::from_be_bytes([bytes[0], bytes[1]]) as f32 / 4.0).round() as u32;
        }
        0
    }

    fn ssd_display_name() -> &'static str {
        static SSD_NAME: OnceLock<String> = OnceLock::new();
        SSD_NAME.get_or_init(|| {
            if let Ok(out) = Command::new("/usr/sbin/diskutil").args(["info", "disk0"]).output() {
                let s = String::from_utf8_lossy(&out.stdout);
                for line in s.lines() {
                    if line.contains("Device / Media Name:") {
                        if let Some(name) = line.split(':').nth(1) {
                            let clean = name.trim();
                            if !clean.is_empty() {
                                return clean.to_string();
                            }
                        }
                    }
                }
            }
            "APPLE SSD".to_string()
        })
    }

    #[derive(Clone, Copy)]
    enum TempBucket {
        Airport,
        MemProx,
        Ssd,
        EffCore,
        PerfCore,
        GpuCluster,
        Pmu,
    }

    #[derive(Clone, Copy)]
    struct CachedSmcTempKey {
        key: [u8; 4],
        data_size: u32,
        data_type: u32,
        bucket: TempBucket,
    }

    fn classify_smc_temp_key(key: &[u8; 4]) -> Option<TempBucket> {
        match key {
            b"TW0P" | b"TW0p" => Some(TempBucket::Airport),
            b"Tm0P" | b"Tm0p" => Some(TempBucket::MemProx),
            [b'T', b'H', _, _] => Some(TempBucket::Ssd),
            [b'T', b'e', _, _] => Some(TempBucket::EffCore),
            [b'T', b'p', _, _] => Some(TempBucket::PerfCore),
            [b'T', b'g', _, _] => Some(TempBucket::GpuCluster),
            [b'T', b'P', _, _] | [b'T', b'V', _, _] => Some(TempBucket::Pmu),
            _ => None,
        }
    }

    // Discover valid, used SMC temperature keys + metadata once to cut IPC in half
    // and skip unused T* keys completely.
    fn cached_smc_temp_keys() -> &'static Vec<CachedSmcTempKey> {
        static KEYS: OnceLock<Vec<CachedSmcTempKey>> = OnceLock::new();
        KEYS.get_or_init(|| {
            let mut found = Vec::new();
            let Some(conn) = open_smc() else {
                return found;
            };
            unsafe {
                let total = smc_read(conn, b"#KEY")
                    .map(|(b, _, _)| u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
                    .unwrap_or(0)
                    .min(2500);
                for idx in 0..total {
                    if let Some(k) = smc_key_at_index(conn, idx) {
                        if let Some(bucket) = classify_smc_temp_key(&k) {
                            if let Some((b, s, t)) = smc_read(conn, &k) {
                                if decode_temp(&b, s, t).is_some() {
                                    found.push(CachedSmcTempKey {
                                        key: k,
                                        data_size: s,
                                        data_type: t,
                                        bucket,
                                    });
                                }
                            }
                        }
                    }
                }
                IOServiceClose(conn);
            }
            found.sort_by_key(|entry| entry.key);
            found
        })
    }

    type HidCacheEntry = (Instant, Option<f64>, Option<f64>);

    fn read_hid_die_and_nand_cached(ttl: Duration) -> (Option<f64>, Option<f64>) {
        static HID_CACHE: OnceLock<Mutex<Option<HidCacheEntry>>> = OnceLock::new();
        let cache = HID_CACHE.get_or_init(|| Mutex::new(None));
        {
            let guard = cache.lock().unwrap_or_else(|e| e.into_inner());
            if let Some((ts, pmu, nand)) = *guard {
                if ts.elapsed() < ttl {
                    return (pmu, nand);
                }
            }
        }
        let (pmu, nand) = read_hid_die_and_nand();
        *cache.lock().unwrap_or_else(|e| e.into_inner()) = Some((Instant::now(), pmu, nand));
        (pmu, nand)
    }

    // Fallback IOKit HID reader (filters out tcal calibration constants)
    fn read_hid_die_and_nand() -> (Option<f64>, Option<f64>) {
        const K_CF_STRING_ENCODING_UTF8: u32 = 0x0800_0100;
        const K_CF_NUMBER_SINT32_TYPE: isize = 3;
        const K_IOHID_EVENT_TYPE_TEMPERATURE: i64 = 15;

        let mut pmu_dies = Vec::new();
        let mut nand_temps = Vec::new();

        unsafe {
            let make_cf = |s: &CStr| {
                CFStringCreateWithCString(null(), s.as_ptr(), K_CF_STRING_ENCODING_UTF8)
            };
            let client = IOHIDEventSystemClientCreate(null());
            if client.is_null() {
                return (None, None);
            }
            let k_page = make_cf(c"PrimaryUsagePage");
            let k_usage = make_cf(c"PrimaryUsage");
            let page_val: i32 = 0xff00;
            let usage_val: i32 = 5;
            let v_page = CFNumberCreate(null(), K_CF_NUMBER_SINT32_TYPE, &page_val as *const _ as *const c_void);
            let v_usage = CFNumberCreate(null(), K_CF_NUMBER_SINT32_TYPE, &usage_val as *const _ as *const c_void);
            let dict = if !k_page.is_null() && !k_usage.is_null() && !v_page.is_null() && !v_usage.is_null() {
                let keys = [k_page, k_usage];
                let vals = [v_page, v_usage];
                CFDictionaryCreate(
                    null(),
                    keys.as_ptr(),
                    vals.as_ptr(),
                    2,
                    &kCFTypeDictionaryKeyCallBacks as *const CfOpaque as *const c_void,
                    &kCFTypeDictionaryValueCallBacks as *const CfOpaque as *const c_void,
                )
            } else {
                null()
            };
            if !dict.is_null() {
                IOHIDEventSystemClientSetMatching(client, dict);
                let services = IOHIDEventSystemClientCopyServices(client);
                if !services.is_null() {
                    let prod_key = make_cf(c"Product");
                    if !prod_key.is_null() {
                        let count = CFArrayGetCount(services);
                        for i in 0..count {
                            let svc = CFArrayGetValueAtIndex(services, i);
                            if svc.is_null() {
                                continue;
                            }
                            let event = IOHIDServiceClientCopyEvent(svc, K_IOHID_EVENT_TYPE_TEMPERATURE, 0, 0);
                            if event.is_null() {
                                continue;
                            }
                            let temp = IOHIDEventGetFloatValue(event, (K_IOHID_EVENT_TYPE_TEMPERATURE as u32) << 16);
                            CFRelease(event);
                            if !temp.is_finite() || !(12.0..=115.0).contains(&temp) {
                                continue;
                            }
                            let name_ref = IOHIDServiceClientCopyProperty(svc, prod_key);
                            if !name_ref.is_null() {
                                let mut buf = [0i8; 256];
                                if CFStringGetCString(name_ref, buf.as_mut_ptr(), buf.len() as isize, K_CF_STRING_ENCODING_UTF8) {
                                    let name = CStr::from_ptr(buf.as_ptr()).to_string_lossy().to_lowercase();
                                    if name.contains("tcal") {
                                        // Skip calibration constants!
                                    } else if name.contains("nand") {
                                        nand_temps.push(temp);
                                    } else if name.contains("tdie") {
                                        pmu_dies.push(temp);
                                    }
                                }
                                CFRelease(name_ref);
                            }
                        }
                        CFRelease(prod_key);
                    }
                    CFRelease(services);
                }
                CFRelease(dict);
            }
            if !v_usage.is_null() { CFRelease(v_usage); }
            if !v_page.is_null() { CFRelease(v_page); }
            if !k_usage.is_null() { CFRelease(k_usage); }
            if !k_page.is_null() { CFRelease(k_page); }
            CFRelease(client);
        }

        let avg = |v: &[f64]| {
            if v.is_empty() {
                None
            } else {
                Some(((v.iter().sum::<f64>() / v.len() as f64) * 10.0).round() / 10.0)
            }
        };
        (avg(&pmu_dies), avg(&nand_temps))
    }

    pub fn read_temp_sensors() -> Vec<TempSensor> {
        let mut airport: Option<f64> = None;
        let mut mem_prox: Option<f64> = None;
        let mut eff_cores: Vec<f64> = Vec::new();
        let mut perf_cores: Vec<f64> = Vec::new();
        let mut gpu_clusters: Vec<f64> = Vec::new();
        let mut ssd_temps: Vec<f64> = Vec::new();
        let mut pmu_temps: Vec<f64> = Vec::new();

        if let Some(conn) = open_smc() {
            unsafe {
                for entry in cached_smc_temp_keys() {
                    let Some(bytes) = smc_read_with_size(conn, &entry.key, entry.data_size) else {
                        continue;
                    };
                    let Some(temp) = decode_temp(&bytes, entry.data_size, entry.data_type) else {
                        continue;
                    };
                    match entry.bucket {
                        TempBucket::Airport => airport = Some(temp),
                        TempBucket::MemProx => mem_prox = Some(temp),
                        TempBucket::Ssd => ssd_temps.push(temp),
                        TempBucket::EffCore => eff_cores.push(temp),
                        TempBucket::PerfCore => perf_cores.push(temp),
                        TempBucket::GpuCluster => gpu_clusters.push(temp),
                        TempBucket::Pmu => pmu_temps.push(temp),
                    }
                }
                IOServiceClose(conn);
            }
        }

        // Only query IOKit HID when SMC did not already supply all needed categories.
        // Live HID read if CPU cores are missing (thermal safety); 5s TTL if only SSD/PMU fallback is needed.
        let need_cpu_hid = eff_cores.is_empty() && perf_cores.is_empty();
        let need_ssd_or_pmu_hid = ssd_temps.is_empty() || pmu_temps.is_empty();
        let (hid_pmu_avg, hid_nand_avg) = if need_cpu_hid {
            read_hid_die_and_nand()
        } else if need_ssd_or_pmu_hid {
            read_hid_die_and_nand_cached(Duration::from_secs(5))
        } else {
            (None, None)
        };
        if ssd_temps.is_empty() {
            if let Some(n) = hid_nand_avg {
                ssd_temps.push(n);
            }
        }

        let round1 = |v: f64| (v * 10.0).round() / 10.0;
        let avg_opt = |v: &[f64]| -> Option<f64> {
            if v.is_empty() { None } else { Some(round1(v.iter().sum::<f64>() / v.len() as f64)) }
        };

        let mut list: Vec<TempSensor> = Vec::new();

        // 1. Airport Proximity (Wi-Fi)
        if let Some(t) = airport {
            list.push(TempSensor {
                name: "Airport Proximity".into(),
                category: "Sistem".into(),
                icon: "wifi".into(),
                temp_c: t,
            });
        }

        // 2. CPU Core Average + Efficiency Cores + Performance Cores (clean natural numbering!)
        let mut all_cpu = Vec::new();
        all_cpu.extend_from_slice(&eff_cores);
        all_cpu.extend_from_slice(&perf_cores);
        if let Some(avg_c) = avg_opt(&all_cpu).or(hid_pmu_avg) {
            list.push(TempSensor {
                name: "CPU Core Average".into(),
                category: "CPU".into(),
                icon: "cpu".into(),
                temp_c: avg_c,
            });
        }
        for (i, t) in eff_cores.iter().take(8).enumerate() {
            list.push(TempSensor {
                name: format!("CPU Efficiency Core {}", i + 1),
                category: "CPU".into(),
                icon: "cpu".into(),
                temp_c: *t,
            });
        }
        for (i, t) in perf_cores.iter().take(12).enumerate() {
            list.push(TempSensor {
                name: format!("CPU Performance Core {}", i + 1),
                category: "CPU".into(),
                icon: "cpu".into(),
                temp_c: *t,
            });
        }

        // 3. GPU Clusters + GPU Cluster Average
        for (i, t) in gpu_clusters.iter().take(8).enumerate() {
            list.push(TempSensor {
                name: format!("GPU Cluster {}", i + 1),
                category: "GPU".into(),
                icon: "gpu".into(),
                temp_c: *t,
            });
        }
        if let Some(avg_g) = avg_opt(&gpu_clusters) {
            list.push(TempSensor {
                name: "GPU Cluster Average".into(),
                category: "GPU".into(),
                icon: "gpu".into(),
                temp_c: avg_g,
            });
        }

        // 4. Memory Proximity & Power Manager Die Average
        if let Some(t) = mem_prox {
            list.push(TempSensor {
                name: "Memory Proximity".into(),
                category: "Sistem".into(),
                icon: "mem".into(),
                temp_c: t,
            });
        }
        if let Some(t) = avg_opt(&pmu_temps).or(hid_pmu_avg) {
            list.push(TempSensor {
                name: "Power Manager Die Average".into(),
                category: "Sistem".into(),
                icon: "power".into(),
                temp_c: t,
            });
        }

        // 5. Disk Drive (APPLE SSD)
        if let Some(t) = avg_opt(&ssd_temps) {
            list.push(TempSensor {
                name: ssd_display_name().to_string(),
                category: "Disk Sürücüleri".into(),
                icon: "ssd".into(),
                temp_c: t,
            });
        }

        list
    }

    pub fn read_fans() -> Vec<FanInfo> {
        let mut fans = Vec::new();
        let Some(conn) = open_smc() else {
            return fans;
        };
        unsafe {
            let count = smc_read(conn, b"FNum")
                .map(|(b, _, _)| b[0] as usize)
                .unwrap_or(0)
                .min(4);
            for idx in 0..count {
                let d = b'0' + idx as u8;
                let current_rpm = smc_read(conn, &[b'F', d, b'A', b'c'])
                    .map(|(b, s, t)| decode_fan_rpm(&b, s, t))
                    .unwrap_or(0);
                let min_rpm = smc_read(conn, &[b'F', d, b'M', b'n'])
                    .map(|(b, s, t)| decode_fan_rpm(&b, s, t))
                    .unwrap_or(1000);
                let max_rpm = smc_read(conn, &[b'F', d, b'M', b'x'])
                    .map(|(b, s, t)| decode_fan_rpm(&b, s, t))
                    .unwrap_or(4900);
                let name = if count == 1 {
                    "Exhaust".into()
                } else if idx == 0 {
                    "Left Fan".into()
                } else {
                    format!("Fan {}", idx + 1)
                };
                fans.push(FanInfo {
                    name,
                    current_rpm,
                    min_rpm,
                    max_rpm,
                });
            }
            IOServiceClose(conn);
        }
        fans
    }
}

#[cfg(not(target_os = "macos"))]
mod inner {
    use crate::{FanInfo, TempSensor};
    pub fn read_temp_sensors() -> Vec<TempSensor> { Vec::new() }
    pub fn read_fans() -> Vec<FanInfo> { Vec::new() }
}

pub(crate) use inner::*;

use crate::{FanInfo, TempSensor};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

type HwCacheEntry = (Instant, Vec<TempSensor>, Vec<FanInfo>);

static HW_TELEMETRY_CACHE: OnceLock<Mutex<Option<HwCacheEntry>>> = OnceLock::new();

pub(crate) fn refresh_and_cache_hw() -> (Vec<TempSensor>, Vec<FanInfo>) {
    let sensors = read_temp_sensors();
    let fans = read_fans();
    let cache = HW_TELEMETRY_CACHE.get_or_init(|| Mutex::new(None));
    *cache.lock().unwrap_or_else(|e| e.into_inner()) =
        Some((Instant::now(), sensors.clone(), fans.clone()));
    (sensors, fans)
}

pub(crate) fn read_cached_hw_or_live(max_age: Duration) -> (Vec<TempSensor>, Vec<FanInfo>) {
    let cache = HW_TELEMETRY_CACHE.get_or_init(|| Mutex::new(None));
    {
        let guard = cache.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((ts, ref sensors, ref fans)) = *guard {
            if ts.elapsed() < max_age {
                return (sensors.clone(), fans.clone());
            }
        }
    }
    refresh_and_cache_hw()
}
