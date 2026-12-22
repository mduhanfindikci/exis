use std::env;
use std::ffi::{c_char, c_void};
use std::process;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

const MAX_FANS: u8 = 4;
const HARD_MIN_RPM: u32 = 800;
const HARD_MAX_RPM: u32 = 10_000;
const MAX_REQUESTED_RPM: u32 = 20_000;
const WATCHDOG_POLL_MS: u64 = 500;
const MIN_HEARTBEAT_TIMEOUT_MS: u64 = 1_000;
const MAX_HEARTBEAT_TIMEOUT_MS: u64 = 60_000;
const POLLIN: i16 = 0x0001;
const POLLERR: i16 = 0x0008;
const POLLHUP: i16 = 0x0010;
const POLLNVAL: i16 = 0x0020;

const SIGHUP: i32 = 1;
const SIGINT: i32 = 2;
const SIGTERM: i32 = 15;

static TERMINATE_REQUESTED: AtomicBool = AtomicBool::new(false);

extern "C" fn handle_termination_signal(_sig: i32) {
    TERMINATE_REQUESTED.store(true, Ordering::SeqCst);
}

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

#[repr(C)]
struct PollFd {
    fd: i32,
    events: i16,
    revents: i16,
}

extern "C" {
    static mach_task_self_: u32;
    fn getppid() -> i32;
    fn signal(sig: i32, handler: extern "C" fn(i32)) -> usize;
    fn poll(fds: *mut PollFd, nfds: u32, timeout: i32) -> i32;
    fn read(fd: i32, buf: *mut c_void, count: usize) -> isize;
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

#[derive(Debug, PartialEq, Eq)]
enum HelperCommand {
    Auto { fan_idx: u8 },
    AutoAll,
    Set { fan_idx: u8, req_rpm: u32 },
    Watch {
        expected_ppid: i32,
        heartbeat_timeout_ms: Option<u64>,
    },
}

fn fourcc(k: &[u8; 4]) -> u32 {
    u32::from_be_bytes(*k)
}

/// Strict allowlist of AppleSMC keys that this privileged helper may ever write.
/// Any write attempt outside fan control keys is rejected unconditionally.
fn is_allowed_write_key(key: &[u8; 4]) -> bool {
    if key == b"FS! " || key == b"Ftst" {
        return true;
    }
    key[0] == b'F'
        && (b'0'..(b'0' + MAX_FANS)).contains(&key[1])
        && ((key[2] == b'M' && key[3] == b'd') || (key[2] == b'T' && key[3] == b'g'))
}

fn parse_fan_index(raw: &str) -> Result<u8, String> {
    let idx: u8 = raw
        .parse()
        .map_err(|_| format!("Invalid fan index: '{raw}'"))?;
    if idx >= MAX_FANS {
        return Err(format!(
            "Fan index {idx} out of supported range (0..{})",
            MAX_FANS - 1
        ));
    }
    Ok(idx)
}

fn parse_requested_rpm(raw: &str) -> Result<u32, String> {
    let rpm: u32 = raw
        .parse()
        .map_err(|_| format!("Invalid RPM value: '{raw}'"))?;
    if rpm == 0 || rpm > MAX_REQUESTED_RPM {
        return Err(format!(
            "Requested RPM {rpm} out of accepted input range (1..={MAX_REQUESTED_RPM})"
        ));
    }
    Ok(rpm)
}

fn parse_ppid(raw: &str) -> Result<i32, String> {
    let pid: i32 = raw
        .parse()
        .map_err(|_| format!("Invalid parent PID: '{raw}'"))?;
    if pid <= 1 {
        return Err(format!("Refusing invalid parent PID: {pid}"));
    }
    Ok(pid)
}

fn parse_heartbeat_timeout_ms(raw: &str) -> Result<u64, String> {
    let ms: u64 = raw
        .parse()
        .map_err(|_| format!("Invalid heartbeat timeout (ms): '{raw}'"))?;
    if !(MIN_HEARTBEAT_TIMEOUT_MS..=MAX_HEARTBEAT_TIMEOUT_MS).contains(&ms) {
        return Err(format!(
            "Heartbeat timeout {ms}ms out of range ({MIN_HEARTBEAT_TIMEOUT_MS}..={MAX_HEARTBEAT_TIMEOUT_MS})"
        ));
    }
    Ok(ms)
}

fn is_heartbeat_expired(elapsed: Duration, timeout_ms: u64) -> bool {
    elapsed >= Duration::from_millis(timeout_ms)
}

fn parse_cli_args(args: &[String]) -> Result<HelperCommand, String> {
    if args.len() < 2 {
        return Err(
            "Usage: exis-fan-helper <auto <fan_index> | auto-all | set <fan_index> <rpm> | watch <ppid>>"
                .into(),
        );
    }

    match args[1].as_str() {
        "auto" => {
            if args.len() != 3 {
                return Err("Usage: exis-fan-helper auto <fan_index>".into());
            }
            Ok(HelperCommand::Auto {
                fan_idx: parse_fan_index(&args[2])?,
            })
        }
        "auto-all" => {
            if args.len() != 2 {
                return Err("Usage: exis-fan-helper auto-all".into());
            }
            Ok(HelperCommand::AutoAll)
        }
        "set" => {
            if args.len() != 4 {
                return Err("Usage: exis-fan-helper set <fan_index> <rpm>".into());
            }
            Ok(HelperCommand::Set {
                fan_idx: parse_fan_index(&args[2])?,
                req_rpm: parse_requested_rpm(&args[3])?,
            })
        }
        "watch" => {
            if args.len() == 3 {
                Ok(HelperCommand::Watch {
                    expected_ppid: parse_ppid(&args[2])?,
                    heartbeat_timeout_ms: None,
                })
            } else if args.len() == 4 {
                Ok(HelperCommand::Watch {
                    expected_ppid: parse_ppid(&args[2])?,
                    heartbeat_timeout_ms: Some(parse_heartbeat_timeout_ms(&args[3])?),
                })
            } else {
                Err("Usage: exis-fan-helper watch <ppid> [heartbeat_timeout_ms]".into())
            }
        }
        other => Err(format!("Unknown command: '{other}'")),
    }
}

fn validate_watch_ppid(expected_ppid: i32, actual_ppid: i32) -> Result<(), String> {
    if expected_ppid <= 1 || actual_ppid <= 1 {
        return Err("Watchdog rejected: invalid parent PID".into());
    }
    if expected_ppid != actual_ppid {
        return Err(format!(
            "Watchdog rejected: expected parent PID {expected_ppid}, actual is {actual_ppid}"
        ));
    }
    Ok(())
}

/// Fail-closed hardware RPM bounds validator.
/// Refuses manual control if SMC cannot report sane model-specific min/max RPM bounds.
fn resolve_safe_rpm_bounds(
    hw_min: Option<u32>,
    hw_max: Option<u32>,
) -> Result<(u32, u32), String> {
    let min_raw = hw_min.ok_or_else(|| "Unable to read hardware minimum RPM from AppleSMC".to_string())?;
    let max_raw = hw_max.ok_or_else(|| "Unable to read hardware maximum RPM from AppleSMC".to_string())?;

    if min_raw == 0 || max_raw == 0 {
        return Err(format!(
            "Hardware reported zero RPM limit (min={min_raw}, max={max_raw})"
        ));
    }
    if max_raw <= min_raw || max_raw > HARD_MAX_RPM {
        return Err(format!(
            "Inconsistent hardware RPM bounds (min={min_raw}, max={max_raw})"
        ));
    }

    let safe_min = min_raw.max(HARD_MIN_RPM).min(max_raw);
    Ok((safe_min, max_raw))
}

fn clamp_target_rpm(
    req_rpm: u32,
    hw_min: Option<u32>,
    hw_max: Option<u32>,
) -> Result<u32, String> {
    let (safe_min, safe_max) = resolve_safe_rpm_bounds(hw_min, hw_max)?;
    Ok(req_rpm.clamp(safe_min, safe_max))
}

fn decode_rpm(bytes: &[u8; 32], size: u32, dtype: u32) -> Option<u32> {
    if dtype == fourcc(b"flt ") && size >= 4 {
        let v = f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
        if v.is_finite() && v >= 0.0 && v <= (HARD_MAX_RPM as f32) {
            return Some(v.round() as u32);
        }
    } else if dtype == fourcc(b"fpe2") && size >= 2 {
        let v = (u16::from_be_bytes([bytes[0], bytes[1]]) as f32 / 4.0).round() as u32;
        if v <= HARD_MAX_RPM {
            return Some(v);
        }
    }
    None
}

fn encode_rpm_payload(clamped_rpm: u32, size: u32, dtype: u32) -> Result<Vec<u8>, String> {
    if dtype == fourcc(b"flt ") && size >= 4 {
        Ok((clamped_rpm as f32).to_le_bytes().to_vec())
    } else if dtype == fourcc(b"fpe2") && size >= 2 {
        let enc = ((clamped_rpm.min(16_000) as u16) << 2).to_be_bytes();
        Ok(enc.to_vec())
    } else {
        Err(format!(
            "Unsupported AppleSMC target RPM format (dtype=0x{dtype:08x}, size={size})"
        ))
    }
}

struct SmcConn(u32);

impl Drop for SmcConn {
    fn drop(&mut self) {
        unsafe {
            IOServiceClose(self.0);
        }
    }
}

fn validate_fan_index_against_count(fan_idx: u8, fan_count: Option<u8>) -> Result<u8, String> {
    let count = fan_count.ok_or_else(|| {
        "Unable to read FNum (fan count unknown); refusing unverified fan control".to_string()
    })?;
    if count == 0 {
        return Err("No hardware fans detected on this Mac".into());
    }
    if fan_idx >= count {
        return Err(format!(
            "Fan index {fan_idx} unavailable (detected {count} fan(s))"
        ));
    }
    Ok(count)
}

fn set_manual_fan_bit(current_mask: u16, fan_idx: u8) -> u16 {
    current_mask | (1u16 << fan_idx)
}

fn clear_manual_fan_bit(current_mask: u16, fan_idx: u8) -> u16 {
    current_mask & !(1u16 << fan_idx)
}

unsafe fn open_smc() -> Result<SmcConn, String> {
    let matching = IOServiceMatching(c"AppleSMC".as_ptr());
    if matching.is_null() {
        return Err("AppleSMC not found".into());
    }
    let svc = IOServiceGetMatchingService(0, matching);
    if svc == 0 {
        return Err("AppleSMC service unavailable".into());
    }
    let mut conn: u32 = 0;
    let open_res = IOServiceOpen(svc, mach_task_self_, 0, &mut conn);
    IOObjectRelease(svc);
    if open_res != 0 {
        return Err(format!("Failed to open AppleSMC (code {open_res})"));
    }
    Ok(SmcConn(conn))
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
    if !is_allowed_write_key(key) {
        return false;
    }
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

unsafe fn read_fan_count(conn: u32) -> Option<u8> {
    let (bytes, size, _) = smc_read(conn, b"FNum")?;
    if size >= 1 {
        Some(bytes[0].min(MAX_FANS))
    } else {
        None
    }
}

#[derive(Debug, PartialEq, Eq)]
struct FanRestoreReport {
    fan_count: Option<u8>,
    failed_fans: Vec<u8>,
}

fn format_restore_report(report: &FanRestoreReport) -> Result<(), String> {
    match report.fan_count {
        None => Err(
            "Unable to read FNum (fan count unknown); automatic fan restoration could not be verified."
                .into(),
        ),
        Some(_) if report.failed_fans.is_empty() => Ok(()),
        Some(count) => Err(format!(
            "Partial fan restoration failure: automatic mode unverified for fan(s) {:?} out of {count}.",
            report.failed_fans
        )),
    }
}

unsafe fn verify_fan_auto_state(conn: u32, fan_idx: u8) -> bool {
    let d = b'0' + fan_idx;
    let k_md = [b'F', d, b'M', b'd'];
    if smc_key_info(conn, &k_md).is_some() {
        return matches!(
            smc_read(conn, &k_md),
            Some((bytes, size, _)) if size >= 1 && bytes[0] == 0
        );
    }
    if smc_key_info(conn, b"FS! ").is_some() {
        return matches!(
            smc_read(conn, b"FS! "),
            Some((bytes, size, _))
                if size >= 2 && (u16::from_be_bytes([bytes[0], bytes[1]]) & (1u16 << fan_idx)) == 0
        );
    }
    false
}

unsafe fn read_fs_mask(conn: u32) -> u16 {
    smc_read(conn, b"FS! ")
        .and_then(|(bytes, size, _)| {
            if size >= 2 {
                Some(u16::from_be_bytes([bytes[0], bytes[1]]))
            } else {
                None
            }
        })
        .unwrap_or(0)
}

unsafe fn restore_single_fan_auto(conn: u32, fan_idx: u8) -> Result<(), String> {
    let d = b'0' + fan_idx;
    let k_md = [b'F', d, b'M', b'd'];
    for _ in 0..3 {
        let _ = smc_write(conn, &k_md, &[0u8]);
        let next_mask = clear_manual_fan_bit(read_fs_mask(conn), fan_idx);
        let _ = smc_write(conn, b"FS! ", &next_mask.to_be_bytes());
        if next_mask == 0 && smc_key_info(conn, b"Ftst").is_some() {
            let _ = smc_write(conn, b"Ftst", &[0u8]);
        }
        if verify_fan_auto_state(conn, fan_idx) {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(50));
    }
    Err(format!(
        "Failed to verify macOS Automatic restoration for fan {fan_idx} (check root privileges / SMC access)"
    ))
}

unsafe fn restore_all_fans_auto(conn: u32) -> Result<(), String> {
    let fan_count = read_fan_count(conn);
    let target_count = fan_count.unwrap_or(MAX_FANS);
    let mut failed_fans = Vec::new();

    if target_count > 0 {
        for idx in 0..target_count {
            if restore_single_fan_auto(conn, idx).is_err() {
                failed_fans.push(idx);
            }
        }
        let _ = smc_write(conn, b"FS! ", &[0u8, 0u8]);
        if smc_key_info(conn, b"Ftst").is_some() {
            let _ = smc_write(conn, b"Ftst", &[0u8]);
        }
    }

    format_restore_report(&FanRestoreReport {
        fan_count,
        failed_fans,
    })
}

fn run_watchdog(expected_ppid: i32, heartbeat_timeout_ms: Option<u64>) -> Result<(), String> {
    let actual_ppid = unsafe { getppid() };
    validate_watch_ppid(expected_ppid, actual_ppid)?;

    unsafe {
        signal(SIGHUP, handle_termination_signal);
        signal(SIGINT, handle_termination_signal);
        signal(SIGTERM, handle_termination_signal);
    }

    let mut last_heartbeat = Instant::now();

    while !TERMINATE_REQUESTED.load(Ordering::SeqCst) {
        if unsafe { getppid() } != expected_ppid {
            break;
        }

        if let Some(timeout_ms) = heartbeat_timeout_ms {
            let mut pfd = PollFd {
                fd: 0,
                events: POLLIN,
                revents: 0,
            };
            let pr = unsafe { poll(&mut pfd, 1, WATCHDOG_POLL_MS as i32) };
            if pr > 0 {
                if (pfd.revents & POLLIN) != 0 {
                    let mut buf = [0u8; 64];
                    let n = unsafe { read(0, buf.as_mut_ptr() as *mut c_void, buf.len()) };
                    if n <= 0 {
                        break;
                    }
                    last_heartbeat = Instant::now();
                }
                if (pfd.revents & (POLLHUP | POLLERR | POLLNVAL)) != 0 {
                    break;
                }
            }
            if is_heartbeat_expired(last_heartbeat.elapsed(), timeout_ms) {
                break;
            }
        } else {
            thread::sleep(Duration::from_millis(WATCHDOG_POLL_MS));
        }
    }

    // Parent exited/crashed (SIGKILL), thermal heartbeat stalled, or termination signal received.
    // Restore all fans to macOS Automatic immediately with bounded retries.
    unsafe {
        if let Ok(conn) = open_smc() {
            let mut last_err = None;
            for _ in 0..3 {
                match restore_all_fans_auto(conn.0) {
                    Ok(()) => {
                        last_err = None;
                        break;
                    }
                    Err(e) => {
                        last_err = Some(e);
                        thread::sleep(Duration::from_millis(100));
                    }
                }
            }
            if let Some(err) = last_err {
                eprintln!("exis-fan-helper watchdog restore failed: {err}");
            }
        } else {
            eprintln!("exis-fan-helper watchdog failed to open AppleSMC");
        }
    }
    Ok(())
}

fn execute_smc_command(cmd: HelperCommand) -> Result<(), String> {
    if let HelperCommand::Watch {
        expected_ppid,
        heartbeat_timeout_ms,
    } = cmd
    {
        return run_watchdog(expected_ppid, heartbeat_timeout_ms);
    }

    unsafe {
        let conn = open_smc()?;
        match cmd {
            HelperCommand::Auto { fan_idx } => {
                validate_fan_index_against_count(fan_idx, read_fan_count(conn.0))?;
                restore_single_fan_auto(conn.0, fan_idx)
            }
            HelperCommand::AutoAll => restore_all_fans_auto(conn.0),
            HelperCommand::Set { fan_idx, req_rpm } => {
                validate_fan_index_against_count(fan_idx, read_fan_count(conn.0))?;

                let d = b'0' + fan_idx;
                let k_md = [b'F', d, b'M', b'd'];
                let k_tg = [b'F', d, b'T', b'g'];
                let k_mn = [b'F', d, b'M', b'n'];
                let k_mx = [b'F', d, b'M', b'x'];

                let hw_min = smc_read(conn.0, &k_mn).and_then(|(b, s, t)| decode_rpm(&b, s, t));
                let hw_max = smc_read(conn.0, &k_mx).and_then(|(b, s, t)| decode_rpm(&b, s, t));
                let clamped = clamp_target_rpm(req_rpm, hw_min, hw_max)?;

                // Unlock thermalmonitord on Apple Silicon if Ftst exists
                if smc_key_info(conn.0, b"Ftst").is_some() {
                    let _ = smc_write(conn.0, b"Ftst", &[1u8]);
                    thread::sleep(Duration::from_millis(60));
                }

                // Enable manual mode on target fan without clearing other fans' FS! bits
                if !smc_write(conn.0, &k_md, &[1u8]) {
                    let mask = set_manual_fan_bit(read_fs_mask(conn.0), fan_idx);
                    let _ = smc_write(conn.0, b"FS! ", &mask.to_be_bytes());
                }

                match smc_key_info(conn.0, &k_tg) {
                    Some((size, dtype)) => {
                        let payload = encode_rpm_payload(clamped, size, dtype)?;
                        if smc_write(conn.0, &k_tg, &payload) {
                            Ok(())
                        } else {
                            Err("SMC write rejected (run with root privileges)".into())
                        }
                    }
                    None => Err("Target fan RPM SMC key not found".into()),
                }
            }
            HelperCommand::Watch { .. } => unreachable!(),
        }
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let cmd = match parse_cli_args(&args) {
        Ok(c) => c,
        Err(msg) => {
            eprintln!("{msg}");
            process::exit(2);
        }
    };

    if let Err(msg) = execute_smc_command(cmd) {
        eprintln!("{msg}");
        process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(items: &[&str]) -> Vec<String> {
        items.iter().map(|x| (*x).to_string()).collect()
    }

    #[test]
    fn allowlist_permits_only_fan_control_keys() {
        for idx in 0..MAX_FANS {
            let d = b'0' + idx;
            assert!(is_allowed_write_key(&[b'F', d, b'M', b'd']));
            assert!(is_allowed_write_key(&[b'F', d, b'T', b'g']));
        }
        assert!(is_allowed_write_key(b"FS! "));
        assert!(is_allowed_write_key(b"Ftst"));
    }

    #[test]
    fn allowlist_rejects_arbitrary_and_out_of_range_keys() {
        let forbidden: [&[u8; 4]; 8] = [
            b"F4Md", b"F4Tg", b"F0Mn", b"F0Mx", b"FNum", b"TC0P", b"CH0B", b"B0PS",
        ];
        for key in forbidden {
            assert!(
                !is_allowed_write_key(key),
                "Key {:?} must not be writable",
                std::str::from_utf8(key)
            );
        }
    }

    #[test]
    fn cli_rejects_invalid_and_extra_arguments_fail_closed() {
        assert!(parse_cli_args(&s(&["bin"])).is_err());
        assert!(parse_cli_args(&s(&["bin", "auto"])).is_err());
        assert!(parse_cli_args(&s(&["bin", "auto", "abc"])).is_err());
        assert!(parse_cli_args(&s(&["bin", "auto", "-1"])).is_err());
        assert!(parse_cli_args(&s(&["bin", "auto", "4"])).is_err());
        assert!(parse_cli_args(&s(&["bin", "auto", "0", "extra"])).is_err());
        assert!(parse_cli_args(&s(&["bin", "auto-all", "0"])).is_err());
        assert!(parse_cli_args(&s(&["bin", "set", "0"])).is_err());
        assert!(parse_cli_args(&s(&["bin", "set", "0", "abc"])).is_err());
        assert!(parse_cli_args(&s(&["bin", "set", "0", "0"])).is_err());
        assert!(parse_cli_args(&s(&["bin", "set", "0", "99999"])).is_err());
        assert!(parse_cli_args(&s(&["bin", "set", "0", "2000", "extra"])).is_err());
        assert!(parse_cli_args(&s(&["bin", "watch", "1"])).is_err());
        assert!(parse_cli_args(&s(&["bin", "watch", "-5"])).is_err());
        assert!(parse_cli_args(&s(&["bin", "watch", "4242", "0"])).is_err());
        assert!(parse_cli_args(&s(&["bin", "watch", "4242", "500"])).is_err());
        assert!(parse_cli_args(&s(&["bin", "watch", "4242", "999999"])).is_err());
        assert!(parse_cli_args(&s(&["bin", "watch", "4242", "abc"])).is_err());
        assert!(parse_cli_args(&s(&["bin", "watch", "4242", "10000", "extra"])).is_err());
        assert!(parse_cli_args(&s(&["bin", "shell", "whoami"])).is_err());
    }

    #[test]
    fn cli_parses_valid_commands_strictly() {
        assert_eq!(
            parse_cli_args(&s(&["bin", "auto", "0"])).unwrap(),
            HelperCommand::Auto { fan_idx: 0 }
        );
        assert_eq!(
            parse_cli_args(&s(&["bin", "auto-all"])).unwrap(),
            HelperCommand::AutoAll
        );
        assert_eq!(
            parse_cli_args(&s(&["bin", "set", "1", "2200"])).unwrap(),
            HelperCommand::Set {
                fan_idx: 1,
                req_rpm: 2200
            }
        );
        assert_eq!(
            parse_cli_args(&s(&["bin", "watch", "4242"])).unwrap(),
            HelperCommand::Watch {
                expected_ppid: 4242,
                heartbeat_timeout_ms: None
            }
        );
        assert_eq!(
            parse_cli_args(&s(&["bin", "watch", "4242", "10000"])).unwrap(),
            HelperCommand::Watch {
                expected_ppid: 4242,
                heartbeat_timeout_ms: Some(10_000)
            }
        );
    }

    #[test]
    fn watchdog_rejects_mismatched_or_init_ppid() {
        assert!(validate_watch_ppid(1, 1).is_err());
        assert!(validate_watch_ppid(500, 1).is_err());
        assert!(validate_watch_ppid(500, 501).is_err());
        assert!(validate_watch_ppid(-10, -10).is_err());
        assert!(validate_watch_ppid(1234, 1234).is_ok());
    }

    #[test]
    fn rpm_bounds_enforce_model_limits_and_fail_closed() {
        // Missing or corrupted SMC hardware limits must fail closed
        assert!(clamp_target_rpm(2000, None, Some(4900)).is_err());
        assert!(clamp_target_rpm(2000, Some(1000), None).is_err());
        assert!(clamp_target_rpm(2000, Some(0), Some(4900)).is_err());
        assert!(clamp_target_rpm(2000, Some(5000), Some(4900)).is_err());
        assert!(clamp_target_rpm(2000, Some(1000), Some(25_000)).is_err());

        // M4 Mac mini typical bounds (1000..=4900)
        assert_eq!(clamp_target_rpm(500, Some(1000), Some(4900)).unwrap(), 1000);
        assert_eq!(clamp_target_rpm(2000, Some(1000), Some(4900)).unwrap(), 2000);
        assert_eq!(clamp_target_rpm(9000, Some(1000), Some(4900)).unwrap(), 4900);

        // Hard safety floor (800 RPM) even if hardware reports lower minimum
        assert_eq!(clamp_target_rpm(600, Some(500), Some(4000)).unwrap(), 800);
    }

    #[test]
    fn rpm_decode_and_encode_handle_flt_fpe2_and_invalid_values() {
        let mut flt_bytes = [0u8; 32];
        flt_bytes[..4].copy_from_slice(&2150.4f32.to_le_bytes());
        assert_eq!(decode_rpm(&flt_bytes, 4, fourcc(b"flt ")), Some(2150));

        // Reject NaN / negative / runaway float
        flt_bytes[..4].copy_from_slice(&f32::NAN.to_le_bytes());
        assert_eq!(decode_rpm(&flt_bytes, 4, fourcc(b"flt ")), None);
        flt_bytes[..4].copy_from_slice(&(-10.0f32).to_le_bytes());
        assert_eq!(decode_rpm(&flt_bytes, 4, fourcc(b"flt ")), None);
        flt_bytes[..4].copy_from_slice(&50_000.0f32.to_le_bytes());
        assert_eq!(decode_rpm(&flt_bytes, 4, fourcc(b"flt ")), None);

        // fpe2 (14.2 fixed point, big endian)
        let mut fpe2_bytes = [0u8; 32];
        fpe2_bytes[..2].copy_from_slice(&(2000u16 << 2).to_be_bytes());
        assert_eq!(decode_rpm(&fpe2_bytes, 2, fourcc(b"fpe2")), Some(2000));

        // Encoding
        let enc_flt = encode_rpm_payload(2000, 4, fourcc(b"flt ")).unwrap();
        assert_eq!(enc_flt, 2000.0f32.to_le_bytes());
        let enc_fpe2 = encode_rpm_payload(2000, 2, fourcc(b"fpe2")).unwrap();
        assert_eq!(enc_fpe2, (2000u16 << 2).to_be_bytes());
        assert!(encode_rpm_payload(2000, 2, fourcc(b"ui16")).is_err());
    }

    #[test]
    fn restore_report_rejects_unknown_count_and_partial_failures() {
        assert!(format_restore_report(&FanRestoreReport {
            fan_count: Some(0),
            failed_fans: vec![],
        })
        .is_ok());
        assert!(format_restore_report(&FanRestoreReport {
            fan_count: Some(2),
            failed_fans: vec![],
        })
        .is_ok());
        assert!(format_restore_report(&FanRestoreReport {
            fan_count: Some(4),
            failed_fans: vec![2],
        })
        .is_err());
        assert!(format_restore_report(&FanRestoreReport {
            fan_count: None,
            failed_fans: vec![],
        })
        .is_err());
    }

    #[test]
    fn watchdog_heartbeat_expiry_enforces_deadline() {
        assert!(!is_heartbeat_expired(Duration::from_millis(9_999), 10_000));
        assert!(is_heartbeat_expired(Duration::from_millis(10_000), 10_000));
        assert!(is_heartbeat_expired(Duration::from_millis(15_000), 10_000));
    }

    #[test]
    fn fan_index_validation_fails_closed_when_fnum_missing_or_out_of_bounds() {
        assert!(validate_fan_index_against_count(0, None).is_err());
        assert!(validate_fan_index_against_count(0, Some(0)).is_err());
        assert!(validate_fan_index_against_count(2, Some(2)).is_err());
        assert_eq!(validate_fan_index_against_count(0, Some(2)), Ok(2));
        assert_eq!(validate_fan_index_against_count(1, Some(2)), Ok(2));
    }

    #[test]
    fn fs_manual_bitmask_preserves_other_fans_state() {
        let m1 = set_manual_fan_bit(0b0000, 0);
        assert_eq!(m1, 0b0001);
        let m2 = set_manual_fan_bit(m1, 1);
        assert_eq!(m2, 0b0011);
        let m3 = clear_manual_fan_bit(m2, 0);
        assert_eq!(m3, 0b0010);
        let m4 = clear_manual_fan_bit(m3, 1);
        assert_eq!(m4, 0b0000);
    }

    #[test]
    fn fs_bitmask_operations_are_idempotent() {
        assert_eq!(set_manual_fan_bit(0b0010, 1), 0b0010);
        assert_eq!(clear_manual_fan_bit(0b0010, 0), 0b0010);
    }
}
