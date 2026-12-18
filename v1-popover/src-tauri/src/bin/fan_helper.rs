use std::env;
use std::ffi::{c_char, c_void, CString};
use std::process;
use std::thread;
use std::time::Duration;

#[link(name = "IOKit", kind = "framework")]
extern "C" {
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

unsafe fn smc_key_info(conn: u32, key: &[u8; 4]) -> Option<(u32, u32)> {
    let mut input = SmcKeyData::default();
    let mut output = SmcKeyData::default();
    let size = std::mem::size_of::<SmcKeyData>();
    let mut out_size = size;
    input.key = fourcc(key);
    input.data8 = 9; // kSMCGetKeyInfo
    let r = IOConnectCallStructMethod(
        conn,
        2,
        &input as *const _ as *const c_void,
        size,
        &mut output as *mut _ as *mut c_void,
        &mut out_size,
    );
    if r == 0 && output.result == 0 {
        Some((output.key_info.data_size, output.key_info.data_type))
    } else {
        None
    }
}

unsafe fn smc_read(conn: u32, key: &[u8; 4]) -> Option<([u8; 32], u32, u32)> {
    let (data_size, data_type) = smc_key_info(conn, key)?;
    let mut input = SmcKeyData::default();
    let mut output = SmcKeyData::default();
    let size = std::mem::size_of::<SmcKeyData>();
    let mut out_size = size;
    input.key = fourcc(key);
    input.key_info.data_size = data_size;
    input.data8 = 5; // kSMCReadKey
    let r = IOConnectCallStructMethod(
        conn,
        2,
        &input as *const _ as *const c_void,
        size,
        &mut output as *mut _ as *mut c_void,
        &mut out_size,
    );
    if r == 0 && output.result == 0 {
        Some((output.bytes, data_size, data_type))
    } else {
        None
    }
}

unsafe fn smc_write(conn: u32, key: &[u8; 4], data: &[u8]) -> bool {
    let Some((data_size, _)) = smc_key_info(conn, key) else {
        return false;
    };
    let mut input = SmcKeyData::default();
    let mut output = SmcKeyData::default();
    let size = std::mem::size_of::<SmcKeyData>();
    let mut out_size = size;
    input.key = fourcc(key);
    input.key_info.data_size = data_size;
    input.data8 = 6; // kSMCWriteKey
    let copy_len = data.len().min(data_size as usize).min(32);
    input.bytes[..copy_len].copy_from_slice(&data[..copy_len]);
    let r = IOConnectCallStructMethod(
        conn,
        2,
        &input as *const _ as *const c_void,
        size,
        &mut output as *mut _ as *mut c_void,
        &mut out_size,
    );
    r == 0 && output.result == 0
}

fn decode_rpm(bytes: &[u8; 32], size: u32, dtype: u32) -> u32 {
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

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 3 {
        eprintln!("Usage: localai-fan-helper <auto|set> <fan_index> [rpm]");
        process::exit(2);
    }
    let cmd = args[1].as_str();
    let fan_idx: u8 = args[2].parse().unwrap_or(0).min(3);
    let d = b'0' + fan_idx;
    let k_md = [b'F', d, b'M', b'd'];
    let k_tg = [b'F', d, b'T', b'g'];
    let k_mn = [b'F', d, b'M', b'n'];
    let k_mx = [b'F', d, b'M', b'x'];

    unsafe {
        let cname = CString::new("AppleSMC").unwrap();
        let matching = IOServiceMatching(cname.as_ptr());
        if matching.is_null() {
            eprintln!("AppleSMC not found");
            process::exit(1);
        }
        let svc = IOServiceGetMatchingService(0, matching);
        if svc == 0 {
            eprintln!("AppleSMC service unavailable");
            process::exit(1);
        }
        let mut conn: u32 = 0;
        let open_res = IOServiceOpen(svc, mach_task_self_, 0, &mut conn);
        IOObjectRelease(svc);
        if open_res != 0 {
            eprintln!("Failed to open AppleSMC (code {})", open_res);
            process::exit(1);
        }

        let ok = match cmd {
            "auto" => {
                let m = smc_write(conn, &k_md, &[0u8]);
                let _ = smc_write(conn, b"FS! ", &[0u8, 0u8]);
                let _ = smc_write(conn, b"Ftst", &[0u8]);
                m
            }
            "set" => {
                if args.len() < 4 {
                    eprintln!("Missing rpm value");
                    IOServiceClose(conn);
                    process::exit(2);
                }
                let req_rpm: u32 = args[3].parse().unwrap_or(2000);
                let min_rpm = smc_read(conn, &k_mn)
                    .map(|(b, s, t)| decode_rpm(&b, s, t))
                    .unwrap_or(1000)
                    .max(800);
                let max_rpm = smc_read(conn, &k_mx)
                    .map(|(b, s, t)| decode_rpm(&b, s, t))
                    .unwrap_or(4900)
                    .max(min_rpm);
                let clamped = req_rpm.clamp(min_rpm, max_rpm);

                // Unlock thermalmonitord on Apple Silicon if Ftst exists
                if smc_key_info(conn, b"Ftst").is_some() {
                    let _ = smc_write(conn, b"Ftst", &[1u8]);
                    thread::sleep(Duration::from_millis(60));
                }

                // Enable manual mode on fan
                if !smc_write(conn, &k_md, &[1u8]) {
                    let mask = 1u16 << fan_idx;
                    let _ = smc_write(conn, b"FS! ", &mask.to_be_bytes());
                }

                // Write target RPM using native key format (flt on Apple Silicon, fpe2 on Intel)
                if let Some((size, dtype)) = smc_key_info(conn, &k_tg) {
                    if dtype == fourcc(b"flt ") && size >= 4 {
                        smc_write(conn, &k_tg, &(clamped as f32).to_le_bytes())
                    } else {
                        let enc = ((clamped.min(16000) as u16) << 2).to_be_bytes();
                        smc_write(conn, &k_tg, &enc)
                    }
                } else {
                    false
                }
            }
            _ => false,
        };

        IOServiceClose(conn);
        if !ok {
            eprintln!("SMC write rejected (run with root privileges)");
            process::exit(1);
        }
    }
}
