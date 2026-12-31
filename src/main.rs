use std::{fs, io::{Read, Write}, net::{IpAddr, TcpListener}, path::Path, process::{Command, Stdio}, thread, time::{Duration, Instant, SystemTime, UNIX_EPOCH}};
use ed25519_dalek::{Signature, VerifyingKey};
use sha2::{Digest, Sha256};
mod forecast;
mod session_stats;
mod sensor_smoothing;
mod sensor_history;

const DATA: &str = "/data/adb/battery-rust";
const BAT: &str = "/sys/class/power_supply/battery";
const ENABLE: &str = "/sys/class/power_supply/battery/charging_enabled";
const UPDATE_METADATA: &str = "https://raw.githubusercontent.com/klirick1/BatteryRust/main/update.json";

fn update_field<'a>(json: &'a str, key: &str) -> Option<&'a str> {
    json.split_once(&format!("\"{key}\""))?.1.trim_start().strip_prefix(':')
        .map(str::trim_start)
}

fn update_info(json: &str) -> Option<(String, u32)> {
    let version = update_field(json, "version")?.strip_prefix('"')?.split_once('"')?.0;
    if version.len() > 32 || version.split('.').count() != 3 ||
        !version.split('.').all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit())) { return None; }
    let code = update_field(json, "versionCode")?.split(|c: char| !c.is_ascii_digit()).next()?.parse::<u32>().ok()?;
    Some((version.to_owned(), code))
}

fn installed_code() -> u32 {
    let prop = read("/data/adb/modules/battery_rust/module.prop");
    prop.lines().find_map(|l| l.strip_prefix("versionCode=")?.parse().ok()).unwrap_or(0)
}

fn installed_version() -> String {
    let prop = read("/data/adb/modules/battery_rust/module.prop");
    prop.lines().find_map(|l| l.strip_prefix("version="))
        .filter(|v| v.len() <= 32 && v.bytes().all(|b| b.is_ascii_digit() || b == b'.'))
        .unwrap_or("Unknown").to_owned()
}

fn local_version_json() -> String {
    // Report the running daemon's version, including during a staged update.
    format!("{{\"version\":\"{}\"}}", env!("CARGO_PKG_VERSION"))
}

fn latest_update() -> Option<(String, u32)> {
    let output = Command::new("curl").args(["--fail", "--silent", "--show-error", "--proto", "=https",
        "--connect-timeout", "8", "--max-time", "15", UPDATE_METADATA]).output();
    output.ok().filter(|o| o.status.success() && o.stdout.len() < 8192)
        .and_then(|o| String::from_utf8(o.stdout).ok()).and_then(|s| update_info(&s))
}

fn update_check() -> String {
    match latest_update() {
        Some((version, code)) => format!("{{\"version\":\"{version}\",\"versionCode\":{code},\"installedVersion\":\"{}\",\"installedCode\":{},\"available\":{}}}",
            installed_version(), installed_code(), installed_code() > 0 && code > installed_code()),
        None => "{\"error\":\"Unable to check GitHub release\"}".into(),
    }
}

fn start_web_update(req: &str) -> bool {
    let Some((headers, body)) = req.split_once("\r\n\r\n") else { return false };
    let header = |name: &str| headers.lines().skip(1).find_map(|line| {
        let (key, value) = line.split_once(':')?;
        key.eq_ignore_ascii_case(name).then_some(value.trim())
    });
    if !headers.starts_with("POST /web-update ") || header("Host") != Some("127.0.0.1:8765")
        || header("Origin") != Some("http://127.0.0.1:8765")
        || !header("Content-Type").map_or(false, form_content_type)
        || header("Content-Length").and_then(|v| v.parse::<usize>().ok()) != Some(body.len())
        || body != "install=1" || installed_code() == 0 { return false; }
    let script = "/data/adb/modules/battery_rust/web-update.sh";
    Path::new(script).exists() && Command::new("sh")
        .args(["-c", "nohup /data/adb/modules/battery_rust/battery-rust --web-update-worker </dev/null >/dev/null 2>&1 &"])
        .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().map_or(false, |s| s.success())
}

fn web_update_worker() {
    let status = format!("{DATA}/web-update-status");
    let _ = fs::write(&status, "Checking release");
    let Some((version, code)) = latest_update() else {
        let _ = fs::write(status, "Update failed: cannot check GitHub"); return;
    };
    if installed_code() == 0 || code <= installed_code() {
        let _ = fs::write(status, "No newer version available"); return;
    }
    let base = format!("https://github.com/klirick1/BatteryRust/releases/download/v{version}");
    let name = format!("BatteryRust-X00TD-v{version}.zip");
    let dir = format!("{DATA}/verified-update");
    if fs::create_dir(&dir).is_err() {
        let _ = fs::write(&status, "Update failed: another update is running or staging needs inspection"); return;
    }
    let result = (|| -> Result<(), &'static str> {
        fs::write(&status, "Downloading update").map_err(|_| "status")?;
        for asset in ["SHA256SUMS.txt", "SHA256SUMS.txt.sig", name.as_str()] {
            let ok = Command::new("curl").args(["--fail", "--location", "--silent", "--show-error",
                "--proto", "=https", "--proto-redir", "=https", "--connect-timeout", "15", "--max-time", "180",
                "--max-filesize", "100000000",
                "--output", &format!("{dir}/{asset}"), &format!("{base}/{asset}")]).status()
                .map_or(false, |s| s.success());
            if !ok { return Err("download signed release"); }
        }
        fs::write(&status, "Verifying update").map_err(|_| "status")?;
        let sums = fs::read(format!("{dir}/SHA256SUMS.txt")).map_err(|_| "checksum file")?;
        let sig = fs::read(format!("{dir}/SHA256SUMS.txt.sig")).map_err(|_| "signature file")?;
        if sums.len() > 65536 || !verify_release(&sums, &sig, &name, &format!("{dir}/{name}")) {
            return Err("signature or checksum");
        }
        fs::write(&status, "Installing update through Magisk").map_err(|_| "status")?;
        let result = Command::new("sh").arg("/data/adb/modules/battery_rust/web-update.sh")
            .args([version, code.to_string(), format!("{dir}/{name}")]).status().map_err(|_| "installer")?;
        if !result.success() { return Err("Magisk install"); }
        Ok(())
    })();
    if let Err(error) = result { let _ = fs::write(&status, format!("Update failed: {error}")); }
    let _ = fs::remove_dir_all(dir);
}

fn verify_release(sums: &[u8], signature: &[u8], name: &str, zip: &str) -> bool {
    let Ok(key) = VerifyingKey::from_bytes(include_bytes!("release-public-key.bin")) else { return false };
    let Ok(sig) = Signature::from_slice(signature) else { return false };
    if key.verify_strict(sums, &sig).is_err() { return false; }
    let Ok(text) = std::str::from_utf8(sums) else { return false };
    let expected = text.lines().find_map(|line| {
        let mut parts = line.split_whitespace();
        let hash = parts.next()?;
        let file = parts.next()?.trim_start_matches('*');
        (file == name && hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()) && parts.next().is_none()).then_some(hash)
    });
    let Some(expected) = expected else { return false };
    let Ok(mut file) = fs::File::open(zip) else { return false };
    let mut hash = Sha256::new();
    if std::io::copy(&mut file, &mut hash).is_err() { return false; }
    format!("{:x}", hash.finalize()).eq_ignore_ascii_case(expected)
}

fn web_update_check_async() -> String {
    use std::sync::{Mutex, OnceLock};
    static STATE: OnceLock<Mutex<Option<(Instant, String)>>> = OnceLock::new();
    let state = STATE.get_or_init(|| Mutex::new(None));
    let mut guard = state.lock().unwrap();
    if let Some((at, result)) = guard.as_ref() {
        if at.elapsed() < Duration::from_secs(30) { return result.clone(); }
    }
    *guard = Some((Instant::now(), "{\"checking\":true}".into()));
    thread::spawn(move || {
        let result = update_check();
        *state.lock().unwrap() = Some((Instant::now(), result));
    });
    "{\"checking\":true}".into()
}

fn refresh_seconds() -> u32 {
    read(format!("{DATA}/refresh-seconds")).parse::<u32>().ok()
        .filter(|v| matches!(v, 1 | 5 | 10 | 15 | 30 | 60 | 300 | 600 | 1200 | 1800 | 3600)).unwrap_or(5)
}

fn save_refresh_request(req: &str) -> bool {
    let Some((headers, body)) = req.split_once("\r\n\r\n") else { return false };
    let header = |name: &str| headers.lines().skip(1).find_map(|line| {
        let (key, value) = line.split_once(':')?;
        key.eq_ignore_ascii_case(name).then_some(value.trim())
    });
    if !headers.starts_with("POST /refresh ") || header("Host") != Some("127.0.0.1:8765")
        || header("Origin") != Some("http://127.0.0.1:8765")
        || !header("Content-Type").map_or(false, form_content_type)
        || header("Content-Length").and_then(|v| v.parse::<usize>().ok()) != Some(body.len()) { return false; }
    let Some(value) = body.strip_prefix("seconds=").and_then(|v| v.parse::<u32>().ok())
        .filter(|v| matches!(v, 1 | 5 | 10 | 15 | 30 | 60 | 300 | 600 | 1200 | 1800 | 3600)) else { return false };
    let tmp = format!("{DATA}/refresh-seconds.tmp");
    fs::write(&tmp, value.to_string()).is_ok() && fs::rename(tmp, format!("{DATA}/refresh-seconds")).is_ok()
}

fn valid_history_csv(body: &str) -> bool {
    !body.is_empty() && body.len() <= 2_000_000 && body.lines().all(|line| {
        let fields: Vec<_> = line.split(',').collect();
        (6..=8).contains(&fields.len())
            && fields[0].parse::<u64>().map_or(false, |v| v > 0)
            && fields[1].parse::<u8>().map_or(false, |v| v <= 100)
            && fields[2..5].iter().all(|v| *v == "null" || v.parse::<i64>().is_ok())
            && matches!(fields[5], "Charging" | "Discharging" | "Full" | "Not charging" | "Unknown")
            && fields.get(6).map_or(true, |v| matches!(*v, "On" | "Off" | "Unknown"))
            && fields.get(7).map_or(true, |v| *v == "null" || v.parse::<i64>().is_ok())
    })
}

fn restore_history_request(req: &str) -> bool {
    let Some((headers, body)) = req.split_once("\r\n\r\n") else { return false };
    let header = |name: &str| headers.lines().skip(1).find_map(|line| {
        let (key, value) = line.split_once(':')?;
        key.eq_ignore_ascii_case(name).then_some(value.trim())
    });
    if !headers.starts_with("POST /restore-history ") || !header("Content-Type").map_or(false, |v| v.starts_with("text/plain"))
        || header("Host") != Some("127.0.0.1:8765")
        || header("Origin") != Some("http://127.0.0.1:8765")
        || header("Content-Length").and_then(|v| v.parse::<usize>().ok()) != Some(body.len())
        || !valid_history_csv(body) { return false; }
    let tmp = format!("{DATA}/history-restore.tmp");
    if fs::write(&tmp, body).is_err() { return false; }
    let current = format!("{DATA}/history.csv");
    if Path::new(&current).exists() && fs::copy(&current, format!("{DATA}/history.before-restore.csv")).is_err() {
        let _ = fs::remove_file(tmp); return false;
    }
    fs::rename(tmp, current).is_ok()
}

fn read(path: impl AsRef<Path>) -> String {
    fs::read_to_string(path).unwrap_or_default().trim().to_owned()
}
fn sensor(name: &str) -> String { read(format!("{BAT}/{name}")) }
fn number(name: &str) -> Option<i64> { sensor(name).parse().ok() }

fn usb_input() -> (Option<bool>, Option<i64>, Option<i64>, Option<f64>) {
    let usb = |name: &str| read(format!("/sys/class/power_supply/usb/{name}")).parse::<i64>().ok();
    let online = usb("online").and_then(|v| match v { 0 => Some(false), 1 => Some(true), _ => None });
    if online != Some(true) { return (online, None, None, None); }
    let current = usb("input_current_now").filter(|v| (0..=20_000_000).contains(v));
    let voltage = usb("voltage_now").filter(|v| (1_000_000..=30_000_000).contains(v));
    let watts = current.zip(voltage).map(|(a, v)| a as f64 * v as f64 / 1e12);
    (online, current, voltage, watts)
}

#[derive(Default)]
struct ChargingSpeed {
    samples: std::collections::VecDeque<f64>,
}

impl ChargingSpeed {
    fn update(&mut self, status: &str, current: Option<i64>, voltage: Option<i64>) -> (&'static str, Option<f64>) {
        if status != "Charging" {
            self.samples.clear();
            return ("Not charging", None);
        }
        let Some((watts, _, _)) = power_values(current, voltage) else {
            self.samples.clear();
            return ("Unknown", None);
        };
        if watts <= 0.0 || watts > 100.0 {
            self.samples.clear();
            return ("Unknown", None);
        }
        self.samples.push_back(watts);
        if self.samples.len() > 10 { self.samples.pop_front(); }
        let average = self.samples.iter().sum::<f64>() / self.samples.len() as f64;
        (if average >= 7.5 { "Fast" } else if average >= 3.0 { "Normal" } else { "Slow" }, Some(average))
    }
}

fn charging_phase(raw: &str) -> &'static str {
    match raw.trim().to_ascii_lowercase().as_str() {
        "fast" => "Fast",
        "trickle" => "Trickle",
        "taper" => "Taper",
        "standard" | "normal" => "Normal",
        "none" => "None",
        _ => "Unknown",
    }
}

fn android_speed_from_dump(text: &str) -> Option<&'static str> {
    text.lines().find_map(|line| {
        match line.trim().strip_prefix("mChargingSpeed:")?.trim() {
            "0" => Some("Slow"),
            "1" => Some("Normal"),
            "2" => Some("Fast"),
            _ => None,
        }
    })
}

fn android_watts_from_dump(text: &str) -> Option<f64> {
    text.lines().find_map(|line| {
        let value = line.trim().strip_prefix("mChargingWattage:")?.trim().parse::<u64>().ok()?;
        (value > 0 && value <= 100_000_000).then_some(value as f64 / 1_000_000.0)
    })
}

fn android_charger_limits(text: &str) -> (Option<f64>, Option<f64>) {
    let read_limit = |prefix: &str| text.lines().find_map(|line| {
        let value = line.trim().strip_prefix(prefix)?.trim().parse::<u64>().ok()?;
        (value > 0 && value <= 100_000_000).then_some(value as f64 / 1_000_000.0)
    });
    (read_limit("Max charging current:"), read_limit("Max charging voltage:"))
}

fn start_android_speed_reader() -> std::sync::Arc<std::sync::Mutex<Option<(&'static str, Option<f64>, Option<f64>, Option<f64>, Instant)>>> {
    use std::sync::{Arc, Mutex};
    let cache = Arc::new(Mutex::new(None));
    let reader = Arc::clone(&cache);
    thread::spawn(move || loop {
        let speed = if sensor("status") == "Charging" {
            Command::new("/system/bin/dumpsys")
                .args(["activity", "service", "com.android.systemui/.SystemUIService"])
                .stdin(Stdio::null()).stderr(Stdio::null()).output().ok()
                .filter(|out| out.status.success())
                .and_then(|out| {
                    let text = String::from_utf8_lossy(&out.stdout);
                    let limits = Command::new("/system/bin/dumpsys").arg("battery")
                        .stdin(Stdio::null()).stderr(Stdio::null()).output().ok()
                        .filter(|out| out.status.success())
                        .map(|out| android_charger_limits(&String::from_utf8_lossy(&out.stdout)))
                        .unwrap_or((None, None));
                    android_speed_from_dump(&text).map(|speed| (speed, android_watts_from_dump(&text), limits.0, limits.1))
                })
        } else { None };
        *reader.lock().unwrap() = speed.map(|(s, watts, current, voltage)| (s, watts, current, voltage, Instant::now()));
        thread::sleep(Duration::from_secs(60));
    });
    cache
}

fn screen_state() -> &'static str {
    // Android reports the interactive display state through PowerManager.
    let output = Command::new("/system/bin/dumpsys").args(["power"])
        .stdin(Stdio::null()).stderr(Stdio::null()).output();
    let Ok(output) = output else { return "Unknown" };
    let text = String::from_utf8_lossy(&output.stdout);
    parse_screen_state(&text)
}

fn parse_screen_state(text: &str) -> &'static str {
    for line in text.lines().map(str::trim) {
        match line {
            "mWakefulness=Awake" => return "On",
            "mWakefulness=Asleep" | "mWakefulness=Dozing" | "mWakefulness=Dreaming" => return "Off",
            _ => (),
        }
    }
    "Unknown"
}

fn valid_design(value: &str) -> Option<u32> {
    value.trim().parse::<u32>().ok().filter(|v| (100..=30000).contains(v))
}

fn design_capacity() -> Option<u32> {
    valid_design(&read(format!("{DATA}/design_mAh")))
}

#[derive(Clone, Copy)]
struct Sample {
    at: Instant,
    pct: i64,
    ua: i64,
    counter: Option<i64>,
    watts: Option<f64>,
    temp: Option<i64>,
}

#[derive(Clone, Copy)]
struct Session {
    first_pct: i64,
    last: Sample,
    mah: f64,
    seconds: f64,
    first_counter: Option<i64>,
    watt_seconds: f64,
    power_seconds: f64,
    peak_watts: Option<f64>,
    peak_temp: Option<i64>,
    bands: [f64; 10],
    band_delta: [i64; 10],
    pending_gap: bool,
}

#[derive(Clone, Copy)]
struct Estimate {
    delta: i64,
    mah: f64,
    timestamp: Option<u64>,
    seconds: Option<u64>,
    counter_mah: Option<f64>,
    end_pct: Option<i64>,
    quality_flags: u8,
}

const COUNTER_MISMATCH: u8 = 1;
const INTERRUPTED: u8 = 2;
const COUNTER_STAGNANT: u8 = 4;
const EXCLUSION_FLAGS: u8 = COUNTER_MISMATCH | INTERRUPTED | COUNTER_STAGNANT;

fn quality_label(e: &Estimate) -> &'static str {
    if e.quality_flags & COUNTER_STAGNANT != 0 { "Counter stagnant" }
    else if e.quality_flags & COUNTER_MISMATCH != 0 { "Sensor mismatch" }
    else if e.quality_flags & INTERRUPTED != 0 { "Interrupted" }
    else if e.end_pct.is_some_and(|p| p >= 90) { "Near full" }
    else if e.delta >= 30 { "Extended" } else { "Partial" }
}

impl Session {
    fn finish(self, interrupted: bool) -> Option<Estimate> {
        let delta = self.last.pct - self.first_pct;
        if delta < 20 || self.seconds < 300.0 { return None; }
        let capacity = self.mah * 100.0 / delta as f64;
        let raw_counter = self.first_counter.zip(self.last.counter)
            .map(|(a, b)| (b - a) as f64 / 1000.0);
        let counter_mah = raw_counter
            .filter(|v| *v > 0.0 && self.mah > 0.0 && (*v - self.mah).abs() <= self.mah * 0.20);
        let quality_flags = (if interrupted { INTERRUPTED } else { 0 })
            | (if raw_counter == Some(0.0) { COUNTER_STAGNANT }
               else if raw_counter.is_some() && counter_mah.is_none() { COUNTER_MISMATCH } else { 0 });
        (100.0..=30000.0).contains(&capacity).then_some(Estimate {
            delta, mah: self.mah, timestamp: Some(SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs()),
            seconds: Some(self.seconds as u64),
            counter_mah,
            end_pct: Some(self.last.pct),
            quality_flags,
        })
    }
}

#[derive(Clone, Default)]
struct ChargeTracker {
    active: Option<Session>,
    estimates: Vec<Estimate>,
}

fn median(values: &[f64]) -> f64 {
    let mut sorted = values.to_vec();
    sorted.sort_by(|a, b| a.total_cmp(b));
    if sorted.is_empty() { return 0.0; }
    let n = sorted.len();
    (sorted[(n - 1) / 2] + sorted[n / 2]) / 2.0
}

fn consistent_estimates(estimates: &[Estimate]) -> Vec<Estimate> {
    let clean: Vec<_> = estimates.iter().copied().filter(|e| e.quality_flags & EXCLUSION_FLAGS == 0).collect();
    let estimates = clean.as_slice();
    if estimates.len() < 3 { return estimates.to_vec(); }
    let values: Vec<_> = estimates.iter().map(|e| e.mah * 100.0 / e.delta as f64).collect();
    let center = median(&values);
    let deviations: Vec<_> = values.iter().map(|v| (v - center).abs()).collect();
    let limit = (3.0 * median(&deviations)).max(center * 0.10);
    estimates.iter().zip(deviations).filter_map(|(e, d)| (d <= limit).then_some(*e)).collect()
}

// Longer gains reduce the effect of integer percentage rounding. A near-full
// endpoint is useful context, but is never required for a partial session.
fn estimate_weight(e: &Estimate) -> f64 {
    let gain = e.delta.clamp(20, 60) as f64 / 20.0;
    let endpoint = if e.end_pct.is_some_and(|p| p >= 90) { 1.15 } else { 1.0 };
    let counter = if e.counter_mah.is_some() { 1.0 } else { 0.85 };
    gain * gain * endpoint * counter
}

fn weighted_capacity(estimates: &[Estimate]) -> Option<f64> {
    let weight: f64 = estimates.iter().map(estimate_weight).sum();
    if weight <= 0.0 { return None; }
    Some(estimates.iter().map(|e| e.mah * 100.0 / e.delta as f64 * estimate_weight(e)).sum::<f64>() / weight)
}

impl ChargeTracker {
    // Re-evaluate completed charging runs from the sampled history. For
    // intervals over the normal logging cadence use the observed counter
    // difference only when it is consistent with adjacent current readings.
    fn recover_completed(&mut self, history: &str) -> bool {
        let mut run: Vec<(u64, i64, i64, Option<i64>)> = Vec::new();
        let mut changed = false;
        let mut commit = |run: &mut Vec<(u64, i64, i64, Option<i64>)>, completed: bool| {
            if completed && run.len() >= 2 {
                let first = run[0];
                let last = *run.last().unwrap();
                let delta = last.1 - first.1;
                let duration = last.0.saturating_sub(first.0);
                let mut mah = 0.0;
                let mut valid = delta >= 20 && duration >= 300;
                for pair in run.windows(2) {
                    let (a,b) = (pair[0], pair[1]);
                    let dt = b.0.saturating_sub(a.0);
                    if dt == 0 || dt > 60 || b.1 < a.1 || b.1-a.1 > 5 {
                        valid = false; break;
                    }
                    let expected = (a.2.abs() as f64 + b.2.abs() as f64) * 0.5 * dt as f64 / 3_600_000.0;
                    if dt > 25 || a.2.signum() != b.2.signum() {
                        let Some((x,y)) = a.3.zip(b.3) else { valid = false; break };
                        let observed = (y-x) as f64 / 1000.0;
                        let reference = if a.2.signum() != b.2.signum() {
                            a.2.abs().max(b.2.abs()) as f64 * dt as f64 / 3_600_000.0
                        } else { expected };
                        if observed <= 0.0 || (observed-reference).abs() > (reference*0.50).max(2.0) {
                            valid = false; break;
                        }
                        mah += observed;
                    } else { mah += expected; }
                }
                let counter = first.3.zip(last.3).map(|(a,b)| (b-a) as f64 / 1000.0);
                let verified = counter.filter(|v| *v > 0.0 && mah > 0.0 && (*v-mah).abs() <= mah*0.20);
                let capacity = if delta > 0 { mah*100.0/delta as f64 } else { 0.0 };
                if valid && verified.is_some() && (100.0..=30000.0).contains(&capacity) {
                    let overlaps = |e: &Estimate| e.timestamp.zip(e.seconds).is_some_and(|(end,secs)|
                        end >= first.0 && end.saturating_sub(secs) <= last.0);
                    // Replace only overlapping interrupted candidates, preserving
                    // any already accepted estimate for the same run.
                    if !self.estimates.iter().any(|e| overlaps(e) && e.quality_flags == 0) {
                        self.estimates.retain(|e| !(overlaps(e) && e.quality_flags & INTERRUPTED != 0));
                        self.estimates.push(Estimate { delta, mah, timestamp: Some(last.0),
                            seconds: Some(duration), counter_mah: verified, end_pct: Some(last.1), quality_flags: 0 });
                        if self.estimates.len() > 20 { self.estimates.remove(0); }
                        changed = true;
                    }
                }
            }
            run.clear();
        };
        for line in history.lines() {
            let f: Vec<_> = line.split(',').collect();
            if f.len() < 6 { commit(&mut run, false); continue; }
            if f[5] != "Charging" {
                commit(&mut run, matches!(f[5], "Full" | "Discharging" | "Not charging"));
                continue;
            }
            let (Ok(t),Ok(p),Ok(i)) = (f[0].parse::<u64>(),f[1].parse::<i64>(),f[3].parse::<i64>()) else {
                commit(&mut run, false); continue;
            };
            if !(0..=100).contains(&p) || i == 0 || !(-10_000_000..=10_000_000).contains(&i) {
                commit(&mut run, false); continue;
            }
            let counter = f.get(7).and_then(|v| v.parse::<i64>().ok()).filter(|v| (1..=30_000_000).contains(v));
            if let Some(&(prev,pp,_,_)) = run.last() {
                if t <= prev || t-prev > 60 || p < pp || p-pp > 5 { commit(&mut run, false); }
            }
            run.push((t,p,i,counter));
        }
        // An unfinished run may still be charging. Leave it to the live tracker.
        changed
    }

    // Restore the most recent continuous charging run from the sampled log.
    // The log is normally written every 15 seconds; map wall times onto the
    // current monotonic clock only after validating the entire suffix.
    fn restore_active(&mut self, history: &str, now: u64, current: Sample) {
        if self.active.is_some() { return; }
        let mut rows: Vec<(u64, i64, i64, Option<i64>, Option<i64>, Option<i64>)> = Vec::new();
        for line in history.lines().rev() {
            let f: Vec<_> = line.split(',').collect();
            if f.len() < 6 { break; }
            let (Ok(time), Ok(pct), Ok(ua)) = (f[0].parse::<u64>(), f[1].parse::<i64>(), f[3].parse::<i64>()) else { break };
            let valid = f[5] == "Charging" && (0..=100).contains(&pct)
                && ua != 0 && (-10_000_000..=10_000_000).contains(&ua)
                && time <= now && now - time <= 21_600;
            if !valid { break; }
            let next = rows.last().map(|r| (r.0, r.1, r.2));
            let (next_time, next_pct, next_ua) = next.unwrap_or((now, current.pct, current.ua));
            if time > next_time || next_time - time > 60 || pct > next_pct
                || next_pct - pct > 5 || ua.signum() != next_ua.signum() { break; }
            rows.push((time, pct, ua, f.get(4).and_then(|v| v.parse().ok()),
                f.get(7).and_then(|v| v.parse::<i64>().ok()).filter(|v| (1..=30_000_000).contains(v)),
                f.get(2).and_then(|v| v.parse().ok())));
        }
        if rows.len() < 2 { return; }
        rows.reverse();
        let Some(anchor) = current.at.checked_sub(Duration::from_secs(now - rows[0].0)) else { return };
        let make = |r: &(u64, i64, i64, Option<i64>, Option<i64>, Option<i64>)| Sample {
            at: anchor + Duration::from_secs(r.0 - rows[0].0), pct: r.1, ua: r.2,
            counter: r.4, watts: power_values(Some(r.2), r.3).map(|p| p.0), temp: r.5,
        };
        let first = make(&rows[0]);
        let mut session = Session { first_pct: first.pct, last: first, mah: 0.0, seconds: 0.0,
            first_counter: first.counter, watt_seconds: 0.0, power_seconds: 0.0,
            peak_watts: first.watts, peak_temp: first.temp, bands: [0.0; 10],
            band_delta: [0; 10], pending_gap: false };
        for row in rows.iter().skip(1) {
            let sample = make(row);
            let dt = sample.at.duration_since(session.last.at).as_secs_f64();
            if dt == 0.0 { continue; }
            let band = (session.last.pct as usize / 10).min(9);
            session.bands[band] += dt;
            session.band_delta[band] += sample.pct - session.last.pct;
            session.mah += (sample.ua.abs() as f64 + session.last.ua.abs() as f64) * 0.5 * dt / 3_600_000.0;
            if let (Some(a), Some(b)) = (session.last.watts, sample.watts) {
                session.watt_seconds += (a + b) * 0.5 * dt;
                session.power_seconds += dt;
            }
            if let Some(w) = sample.watts { session.peak_watts = Some(session.peak_watts.map_or(w, |v| v.max(w))); }
            if let Some(t) = sample.temp { session.peak_temp = Some(session.peak_temp.map_or(t, |v| v.max(t))); }
            session.seconds += dt;
            session.last = sample;
        }
        // Do not infer current during the restart gap. Resume at the live sample.
        if current.pct != session.last.pct { return; }
        session.last = current;
        self.active = Some(session);
    }

    fn load() -> Self {
        let estimates = read(format!("{DATA}/charge-sessions.csv")).lines().filter_map(|line| {
            let mut fields = line.split(',');
            let delta: i64 = fields.next()?.parse().ok()?;
            let mah: f64 = fields.next()?.parse().ok()?;
            let timestamp = fields.next().and_then(|s| s.parse().ok()).filter(|v| *v > 0);
            let seconds = fields.next().and_then(|s| s.parse().ok());
            let counter_mah = fields.next().and_then(|s| s.parse::<f64>().ok())
                .filter(|v| v.is_finite() && *v > 0.0 && (*v - mah).abs() <= mah * 0.20);
            if !(10..=100).contains(&delta) || !(100.0..=30000.0).contains(&(mah * 100.0 / delta as f64)) {
                return None;
            }
            let end_pct = fields.next().and_then(|s| s.parse::<i64>().ok())
                .filter(|p| (delta..=100).contains(p));
            let quality_flags = fields.next().and_then(|s| s.parse::<u8>().ok()).unwrap_or(0)
                & EXCLUSION_FLAGS;
            Some(Estimate { delta, mah, timestamp, seconds, counter_mah, end_pct, quality_flags })
        }).collect::<Vec<_>>();
        Self { active: None, estimates: estimates.into_iter().rev().take(20).collect::<Vec<_>>().into_iter().rev().collect() }
    }

    fn finish(&mut self) -> bool {
        self.finish_with_gap(false)
    }

    fn finish_with_gap(&mut self, interrupted: bool) -> bool {
        let Some(estimate) = self.active.take().and_then(|s| s.finish(interrupted)) else { return false };
        self.estimates.push(estimate);
        if self.estimates.len() > 20 { self.estimates.remove(0); }
        true
    }

    fn update(&mut self, sample: Option<Sample>) -> bool {
        let Some(sample) = sample else { return self.finish() };
        if let Some(mut session) = self.active {
            let seconds = sample.at.saturating_duration_since(session.last.at).as_secs_f64();
            // Restoration already installed the current sample. Replaying it
            // must not end the session or add charge a second time.
            if sample.at == session.last.at {
                return false;
            }
            // A transient sign reversal or missing reading is not a new charge.
            // Keep the original anchor briefly and never integrate across it.
            if sample.ua.signum() != session.last.ua.signum() && seconds <= 5.0 {
                session.pending_gap = true;
                self.active = Some(session);
                return false;
            }
            // A delayed loop can still be bridged by the observed counter.
            // Never extrapolate current over a missing interval.
            if seconds > 5.0 && seconds <= 60.0 && sample.pct >= session.last.pct
                && sample.pct - session.last.pct <= 5
                && sample.ua.signum() == session.last.ua.signum() {
                if let Some((a,b)) = session.last.counter.zip(sample.counter) {
                    let observed = (b-a) as f64 / 1000.0;
                    let expected = (sample.ua.abs() as f64 + session.last.ua.abs() as f64) * 0.5 * seconds / 3_600_000.0;
                    if observed > 0.0 && (observed-expected).abs() <= (expected*0.50).max(2.0) {
                        session.mah += observed;
                        session.seconds += seconds;
                        session.last = sample;
                        session.pending_gap = false;
                        self.active = Some(session);
                        return false;
                    }
                }
            }
            let valid = seconds > 0.0 && seconds <= 5.0
                && sample.pct >= session.last.pct && sample.pct - session.last.pct <= 5
                && sample.ua.signum() == session.last.ua.signum();
            if valid {
                if session.pending_gap {
                    session.last = sample;
                    session.pending_gap = false;
                    self.active = Some(session);
                    return false;
                }
                let band = (session.last.pct as usize / 10).min(9);
                session.bands[band] += seconds;
                session.band_delta[band] += sample.pct - session.last.pct;
                if let (Some(a), Some(b)) = (session.last.watts, sample.watts) {
                    session.watt_seconds += (a + b) * 0.5 * seconds;
                    session.power_seconds += seconds;
                }
                if let Some(w) = sample.watts { session.peak_watts = Some(session.peak_watts.map_or(w, |v| v.max(w))); }
                if let Some(t) = sample.temp { session.peak_temp = Some(session.peak_temp.map_or(t, |v| v.max(t))); }
                session.mah += (sample.ua.abs() as f64 + session.last.ua.abs() as f64) * 0.5 * seconds / 3_600_000.0;
                session.seconds += seconds;
                session.last = sample;
                self.active = Some(session);
                return false;
            }
            eprintln!("charge tracker reset: {}", if seconds > 5.0 { "sample gap" }
                else if sample.pct < session.last.pct || sample.pct - session.last.pct > 5 { "percentage jump" }
                else if sample.ua.signum() != session.last.ua.signum() { "persistent current reversal" }
                else { "invalid sample interval" });
        }
        let saved = self.finish_with_gap(true);
        self.active = Some(Session { first_pct: sample.pct, last: sample, mah: 0.0, seconds: 0.0,
            first_counter: sample.counter, watt_seconds: 0.0, power_seconds: 0.0,
            peak_watts: sample.watts, peak_temp: sample.temp, bands: [0.0; 10], band_delta: [0; 10], pending_gap: false });
        saved
    }

    fn missing_charging_sample(&mut self) -> bool {
        let Some(mut session) = self.active else { return false };
        if session.last.at.elapsed() > Duration::from_secs(60) {
            eprintln!("charge tracker reset: charging sensor unavailable");
            return self.finish_with_gap(true);
        }
        session.pending_gap = true;
        self.active = Some(session);
        false
    }

    fn persist(&self) {
        let data: String = self.estimates.iter().map(|e| format!("{},{:.6},{},{},{},{},{}\n", e.delta, e.mah,
            e.timestamp.unwrap_or(0), e.seconds.unwrap_or(0), e.counter_mah.map_or_else(String::new, |v| format!("{v:.6}")),
            e.end_pct.map_or_else(String::new, |v| v.to_string()), e.quality_flags)).collect();
        let tmp = format!("{DATA}/charge-sessions.tmp");
        if fs::write(&tmp, data).is_ok() {
            let _ = fs::rename(tmp, format!("{DATA}/charge-sessions.csv"));
        }
    }

    fn json(&self) -> String {
        let accepted = consistent_estimates(&self.estimates);
        let coverage: i64 = accepted.iter().map(|e| e.delta).sum();
        let mean = weighted_capacity(&accepted).unwrap_or(0.0);
        let capacity = if mean > 0.0 { format!("{mean:.0}") } else { "null".into() };
        let spread = if mean > 0.0 {
            accepted.iter().map(|e| (e.mah * 100.0 / e.delta as f64 - mean).abs() / mean)
                .fold(0.0_f64, f64::max)
        } else { 1.0 };
        let verified_coverage: i64 = accepted.iter().filter(|e| e.counter_mah.is_some()).map(|e| e.delta).sum();
        let confidence = if accepted.len() >= 5 && coverage >= 200 && spread <= 0.10
            && verified_coverage * 2 >= coverage { "Higher" }
            else if accepted.len() >= 3 && coverage >= 100 && spread <= 0.15 { "Moderate" }
            else if coverage > 0 { "Low" } else { "Collecting" };
        let progress = self.active.map_or(0, |s| s.last.pct - s.first_pct);
        let learning = ((accepted.len() * 100 / 5).min(100)).min((coverage as usize * 100 / 200).min(100));
        let samples = self.estimates.iter().map(|e|
            format!("{{\"delta\":{},\"capacity_mah\":{:.0},\"time\":{},\"seconds\":{},\"end_pct\":{},\"quality\":\"{}\",\"accepted\":{},\"counter_mismatch\":{},\"interrupted\":{},\"counter_stagnant\":{}}}",
                e.delta, e.mah * 100.0 / e.delta as f64, opt_u64(e.timestamp), opt_u64(e.seconds),
                opt(e.end_pct), quality_label(e),
                accepted.iter().any(|a| a.timestamp == e.timestamp && a.delta == e.delta && a.mah == e.mah),
                e.quality_flags & COUNTER_MISMATCH != 0, e.quality_flags & INTERRUPTED != 0,
                e.quality_flags & COUNTER_STAGNANT != 0)
        ).collect::<Vec<_>>().join(",");
        let reason = if coverage == 0 {
            "Complete a continuous charge of at least 20 percentage points over 5 minutes."
        } else if accepted.len() < 3 {
            "More consistent charging sessions are needed."
        } else if coverage < 100 {
            "More total charge coverage is needed."
        } else if spread > 0.15 {
            "Session estimates still vary substantially."
        } else if verified_coverage * 2 < coverage {
            "Charge counter cross-check is unavailable for most accepted coverage."
        } else if confidence != "Higher" {
            "Estimate available; more consistent sessions can improve confidence."
        } else {
            "Several sessions agree closely."
        };
        let counter_coverage: i64 = accepted.iter().filter(|e| e.counter_mah.is_some()).map(|e| e.delta).sum();
        let counter_total: f64 = accepted.iter().filter_map(|e| e.counter_mah).sum();
        let counter_capacity = if counter_coverage > 0 { format!("{:.0}", counter_total * 100.0 / counter_coverage as f64) } else { "null".into() };
        let live = self.active.map_or_else(|| "null".into(), |s| {
            let avg = if s.power_seconds > 0.0 { format!("{:.2}", s.watt_seconds / s.power_seconds) } else { "null".into() };
            let peak = s.peak_watts.map_or_else(|| "null".into(), |v| format!("{v:.2}"));
            let bands = (0..10).filter(|&i| s.bands[i] >= 60.0 && s.band_delta[i] > 0)
                .map(|i| format!("{{\"start\":{},\"rate_per_hour\":{:.2}}}", i * 10, s.band_delta[i] as f64 * 3600.0 / s.bands[i]))
                .collect::<Vec<_>>().join(",");
            format!("{{\"seconds\":{:.0},\"charge_mah\":{:.1},\"average_watts\":{avg},\"peak_watts\":{peak},\"peak_temp_deci_c\":{},\"bands\":[{bands}]}}", s.seconds, s.mah, opt(s.peak_temp))
        });
        format!("\"confidence_reason\":\"{reason}\",\"counter_capacity_mah\":{counter_capacity},\"live_session\":{live},\"session_capacity_mah\":{capacity},\"session_count\":{},\"session_coverage\":{coverage},\"session_confidence\":\"{confidence}\",\"session_progress\":{progress},\"learning_percent\":{learning},\"excluded_samples\":{},\"session_samples\":[{samples}]",
            accepted.len(), self.estimates.len() - accepted.len())
    }
}
fn opt_u64(n: Option<u64>) -> String { n.map_or_else(|| "null".into(), |v| v.to_string()) }

fn form_content_type(value: &str) -> bool {
    value.split(';').next().map_or(false, |media| media.trim().eq_ignore_ascii_case("application/x-www-form-urlencoded"))
}

// Preserve the live power notification preference from older installations.
fn notification_mask() -> u8 {
    read(format!("{DATA}/notification-mask")).parse::<u8>().ok()
        .filter(|v| *v <= 31).map_or(1, |v| v & 1)
}

fn save_notifications_request(req: &str) -> bool {
    let Some((headers, body)) = req.split_once("\r\n\r\n") else { return false };
    let header = |name: &str| headers.lines().skip(1).find_map(|line| {
        let (key, value) = line.split_once(':')?;
        key.eq_ignore_ascii_case(name).then_some(value.trim())
    });
    if !headers.starts_with("POST /notifications ") ||
        header("Host") != Some("127.0.0.1:8765") ||
        header("Origin") != Some("http://127.0.0.1:8765") ||
        !header("Content-Type").map_or(false, form_content_type) ||
        header("Content-Length").and_then(|v| v.parse::<usize>().ok()) != Some(body.len()) {
        return false;
    }
    let Some(mask) = body.strip_prefix("mask=").and_then(|v| v.parse::<u8>().ok())
        .filter(|v| *v <= 1) else { return false };
    let tmp = format!("{DATA}/notification-mask.tmp");
    fs::write(&tmp, mask.to_string()).is_ok() &&
        fs::rename(&tmp, format!("{DATA}/notification-mask")).is_ok()
}

fn cancel_power() {
    let _ = Command::new("/system/bin/am")
        .args(["broadcast", "--include-stopped-packages", "-n",
            "org.batteryrust.companion/.AlertReceiver", "-a",
            "org.batteryrust.companion.CANCEL_POWER"])
        .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
}

// Only same-origin JSON-like form posts from the local dashboard may change settings.
fn save_design_request(req: &str) -> bool {
    let Some((headers, body)) = req.split_once("\r\n\r\n") else { return false };
    let header = |name: &str| headers.lines().skip(1).find_map(|line| {
        let (key, value) = line.split_once(':')?;
        key.eq_ignore_ascii_case(name).then_some(value.trim())
    });
    if !headers.starts_with("POST /design ") ||
        header("Host") != Some("127.0.0.1:8765") ||
        header("Origin") != Some("http://127.0.0.1:8765") ||
        !header("Content-Type").map_or(false, form_content_type) ||
        header("Content-Length").and_then(|s| s.parse::<usize>().ok()) != Some(body.len()) {
        return false;
    }
    let Some(value) = body.strip_prefix("mah=").and_then(valid_design) else { return false };
    let tmp = format!("{DATA}/design_mAh.tmp");
    fs::write(&tmp, value.to_string()).is_ok() &&
        fs::rename(&tmp, format!("{DATA}/design_mAh")).is_ok()
}

fn health_json(tracker: &ChargeTracker) -> String {
    let health = match sensor("health").as_str() {
        "Good" => "Good", "Overheat" => "Overheat", "Dead" => "Dead",
        "Over voltage" | "Over Voltage" => "Over voltage",
        "Cold" => "Cold", "Unspecified failure" => "Unspecified failure",
        _ => "Unknown",
    };
    let full = number("charge_full").filter(|v| *v > 0);
    let design = design_capacity().map(|v| i64::from(v) * 1000)
        .or_else(|| number("charge_full_design").filter(|v| *v > 0));
    let percent = full.zip(design).map(|(f, d)| f as f64 / d as f64 * 100.0);
    let percent = percent.map_or_else(|| "null".into(), |v| format!("{v:.1}"));
    let custom = design_capacity().map(|v| i64::from(v));
    let sessions = tracker.json();
    format!("{{\"health\":\"{health}\",\"cycles\":{},\"full_uah\":{},\"design_uah\":{},\"custom_design_mah\":{},\"health_percent\":{percent},{sessions}}}",
        opt(number("cycle_count").filter(|v| *v >= 0)), opt(full), opt(design), opt(custom))
}

fn mem_kib(text: &str, key: &str) -> Option<u64> {
    text.lines().find_map(|line| {
        let (name, value) = line.split_once(':')?;
        if name != key { return None; }
        value.split_whitespace().next()?.parse().ok()
    })
}

fn ram_json() -> String {
    let status = read("/proc/self/status");
    let rss = mem_kib(&status, "VmRSS");
    let peak = mem_kib(&status, "VmHWM");
    let pss = mem_kib(&read("/proc/self/smaps_rollup"), "Pss");
    let n = |v: Option<u64>| v.map_or_else(|| "null".into(), |x| x.to_string());
    format!("{{\"daemon_rss_kib\":{},\"daemon_pss_kib\":{},\"daemon_peak_kib\":{}}}", n(rss), n(pss), n(peak))
}

fn power_values(current: Option<i64>, voltage: Option<i64>) -> Option<(f64, f64, f64)> {
    let (i, v) = (current?, voltage?);
    // Linux power_supply reports microamps and microvolts.
    if i == i64::MIN || i.abs() > 20_000_000 || !(1_000_000..=6_000_000).contains(&v) {
        return None;
    }
    let amps = i.abs() as f64 / 1_000_000.0;
    let volts = v as f64 / 1_000_000.0;
    Some((amps * volts, amps, volts))
}

fn publish_power(current: Option<i64>, voltage: Option<i64>, status: &str, percent: Option<i64>) {
    if let Some((watts, amps, volts)) = power_values(current, voltage) {
        let mode = match status {
            "Charging" => "Charging",
            "Discharging" => "Discharging",
            "Full" => "Full",
            _ => "Unknown",
        };
        let label = format!("{watts:.1}");
        let detail = format!("{mode} · {amps:.2} A · {volts:.2} V · {watts:.1} W (battery)");
        let _ = Command::new("/system/bin/am")
            .args(["broadcast", "--include-stopped-packages", "-n",
                "org.batteryrust.companion/.AlertReceiver", "-a",
                "org.batteryrust.companion.POWER", "--es", "watts", &label, "--es", "detail", &detail,
                "--es", "percent", &opt(percent)])
            .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
    }
}

// Restore only a charge pause owned by an older Battery Rust version.
fn restore_legacy_pause() {
    let marker = format!("{DATA}/paused");
    if Path::new(&marker).exists() && fs::write(ENABLE, "1").is_ok() {
        let _ = fs::remove_file(marker);
    }
}
fn lan_peer(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => ip.is_loopback() || ip.is_private() || ip.is_link_local(),
        IpAddr::V6(ip) => ip.is_loopback() || ip.to_ipv4_mapped().is_some_and(|v| lan_peer(IpAddr::V4(v))),
    }
}

fn run() {
    let _ = fs::create_dir_all(DATA);
    restore_legacy_pause();
    let listener = TcpListener::bind("0.0.0.0:8765").ok();
    if let Some(l) = &listener { let _ = l.set_nonblocking(true); }
    let mut tick = 0u32;
    let mut power_enabled = true;
    let mut previous_status = String::new();
    let mut tracker = ChargeTracker::load();
    let history = read(format!("{DATA}/history.csv"));
    if tracker.recover_completed(&history) { tracker.persist(); }
    let mut restore_pending = true;
    let mut forecasts = forecast::Forecasts::load(&format!("{DATA}/history.prev.csv"), &format!("{DATA}/history.csv"));
    let mut sessions = session_stats::Sessions::load(&format!("{DATA}/history.prev.csv"), &format!("{DATA}/history.csv"));
    let mut charging_speed = ChargingSpeed::default();
    let mut sensor_smoothing = sensor_smoothing::Smoothing::default();
    let mut live_history = sensor_history::LiveHistory::default();
    let mut efficiency = sensor_smoothing::Efficiency::default();
    let mut phase_trend = sensor_smoothing::PhaseTrend::default();
    let shared = listener.map(|listener| {
        let state = std::sync::Arc::new(std::sync::RwLock::new((
            0u64, String::from("{}"), tracker.clone(), forecasts.clone(), sessions.clone(), live_history.clone()
        )));
        let shared = state.clone();
        thread::spawn(move || {
        {
            loop {
                let (mut stream, peer) = match listener.accept() {
                    Ok(v) => v,
                    Err(_) => { thread::sleep(Duration::from_millis(20)); continue; }
                };
                if !lan_peer(peer.ip()) { continue; }
                let _ = stream.set_read_timeout(Some(Duration::from_millis(200)));
                let _ = stream.set_write_timeout(Some(Duration::from_millis(200)));
                let mut buf = Vec::with_capacity(1024);
                let mut chunk = [0u8; 512];
                while buf.len() < 2_002_048 {
                    let Ok(n) = stream.read(&mut chunk) else { break };
                    if n == 0 { break; }
                    buf.extend_from_slice(&chunk[..n]);
                    if let Ok(text) = std::str::from_utf8(&buf) {
                        if let Some((headers, body)) = text.split_once("\r\n\r\n") {
                            let length = headers.lines().find_map(|line| {
                                let (key, value) = line.split_once(':')?;
                                key.eq_ignore_ascii_case("Content-Length").then(|| value.trim().parse::<usize>().ok()).flatten()
                            }).unwrap_or(0);
                            if body.len() >= length { break; }
                        }
                    }
                }
                let req = std::str::from_utf8(&buf).unwrap_or("");
                let snapshot = shared.read().unwrap();
                let now = snapshot.0;
                let json = &snapshot.1;
                let tracker = &snapshot.2;
                let forecasts = &snapshot.3;
                let sessions = &snapshot.4;
                let live_history = &snapshot.5;
                let (typ, body) = if req.starts_with("POST /web-update ") {
                    ("application/json", format!("{{\"started\":{}}}", start_web_update(req)))
                } else if req.starts_with("GET /web-update-status ") {
                    let status = read(format!("{DATA}/web-update-status"));
                    let safe: &str = if status.starts_with("Checking") { "Checking release" }
                        else if status.starts_with("Downloading") { "Downloading update" }
                        else if status.starts_with("Verifying") { "Verifying signature and checksum" }
                        else if status.starts_with("Installing") { "Installing update" }
                        else if status.starts_with("Installed") { "Installed through Magisk; live activation pending or reboot required" }
                        else if status.starts_with("No newer") { "No newer version available" }
                        else if status.is_empty() { "Idle" } else { "Update failed; inspect web-update-status on device" };
                    ("application/json", format!("{{\"status\":\"{safe}\"}}"))
                } else if req.starts_with("GET /web-update-version ") {
                    ("application/json", local_version_json())
                } else if req.starts_with("GET /web-update-check ") {
                    ("application/json", web_update_check_async())
                } else if req.starts_with("POST /restore-history ") {
                    ("application/json", format!("{{\"saved\":{}}}", restore_history_request(req)))
                } else if req.starts_with("POST /refresh ") {
                    ("application/json", format!("{{\"saved\":{}}}", save_refresh_request(req)))
                } else if req.starts_with("GET /refresh ") {
                    ("application/json", format!("{{\"seconds\":{}}}", refresh_seconds()))
                } else if req.starts_with("POST /notifications ") {
                    ("application/json", format!("{{\"saved\":{}}}", save_notifications_request(req)))
                } else if req.starts_with("GET /notifications ") {
                    ("application/json", format!("{{\"mask\":{}}}", notification_mask()))
                } else if req.starts_with("POST /design ") {
                    ("application/json", format!("{{\"saved\":{}}}", save_design_request(req)))
                } else if req.starts_with("GET /api ") {
                    ("application/json", json.to_string())
                } else if req.starts_with("GET /ram ") {
                    ("application/json", ram_json())
                } else if req.starts_with("GET /health ") {
                    ("application/json", health_json(tracker))
                } else if req.starts_with("GET /forecast ") {
                    ("application/json", forecasts.json(now))
                } else if req.starts_with("GET /live-history ") {
                    ("application/json", live_history.json(now))
                } else if req.starts_with("GET /metric-series?") {
                    let range = req.split_whitespace().nth(1).and_then(|p| p.split_once("?range="))
                        .and_then(|(_, v)| v.parse::<u64>().ok()).filter(|v| matches!(v, 60|600|3600|21600)).unwrap_or(600);
                    ("application/json", sessions.series_json(now, range))
                } else if req.starts_with("GET /activity ") {
                    ("application/json", sessions.daily_json(now))
                } else if req.starts_with("GET /dashboard-history ") {
                    ("application/json", sessions.dashboard_json(now))
                } else if req.starts_with("GET /history-groups?") {
                    let gap=req.split_whitespace().nth(1).and_then(|p| p.split_once("?gap="))
                        .and_then(|(_,v)| v.parse::<u64>().ok()).filter(|v| matches!(v,180|600|1800)).unwrap_or(180);
                    ("application/json", sessions.groups_json(gap))
                } else if req.starts_with("GET /metric-stats?") {
                    let range = req.split_whitespace().nth(1).and_then(|p| p.split_once("?range="))
                        .and_then(|(_, v)| v.parse::<u64>().ok()).filter(|v| matches!(v, 60|600|3600|21600)).unwrap_or(600);
                    ("application/json", sessions.metric_json(now, range))
                } else if req.starts_with("GET /session?") || req.starts_with("GET /session ") {
                    let gap = req.split_whitespace().nth(1).and_then(|p| p.split_once("?gap="))
                        .and_then(|(_, v)| v.parse::<u64>().ok()).filter(|v| matches!(v, 180|600|1800)).unwrap_or(180);
                    ("application/json", sessions.json(gap))
                } else if req.starts_with("GET /dashboard.css ") {
                    ("text/css", include_str!("../dashboard.css").to_owned())
                } else if req.starts_with("GET /history ") {
                    let previous = read(format!("{DATA}/history.prev.csv"));
                    let current = read(format!("{DATA}/history.csv"));
                    ("text/plain", format!("{previous}\n{current}"))
                } else if req.starts_with("GET / ") {
                    ("text/html", include_str!("../dashboard.html").to_owned())
                } else { continue };
                drop(snapshot);
                let _ = write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: {typ}; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{body}", body.len());
            }
        }
        });
        state
    });
    let android_speed = start_android_speed_reader();
    loop {
        if Path::new(&format!("{DATA}/stop")).exists() {
            restore_legacy_pause();
            break;
        }
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
        let pct = number("capacity");
        let temp = number("temp");
        let current = number("current_now");
        let voltage = number("voltage_now");
        let status = sensor("status");
        let smoothed = sensor_smoothing.update(current, voltage, status == "Charging");
        let (usb_online, usb_current, usb_voltage, usb_watts) = usb_input();
        live_history.record(now, current, voltage, temp, usb_online, usb_watts);
        let efficiency_percent = efficiency.update(status == "Charging" && usb_online == Some(true),
            current, voltage, usb_watts);
        let usb_online = usb_online.map_or("null", |v| if v { "true" } else { "false" });
        let usb_watts = usb_watts.map_or_else(|| "null".to_owned(), |w| format!("{w:.2}"));
        let (estimated_speed, speed_watts) = charging_speed.update(&status, current, voltage);
        let system_reading = android_speed.lock().unwrap().as_ref()
            .filter(|(_, _, _, _, at)| status == "Charging" && at.elapsed() < Duration::from_secs(90))
            .map(|(speed, watts, current, voltage, _)| (*speed, *watts, *current, *voltage));
        let system_speed = system_reading.map(|(speed, _, _, _)| speed);
        let charger_current = system_reading.and_then(|(_, _, current, _)| current)
            .map_or_else(|| "null".to_owned(), |a| format!("{:.0}", a * 1000.0));
        let charger_voltage = system_reading.and_then(|(_, _, _, voltage)| voltage)
            .map_or_else(|| "null".to_owned(), |v| format!("{v:.2}"));
        let charger_watts = system_reading.and_then(|(_, watts, _, _)| watts)
            .map_or_else(|| "null".to_owned(), |w| format!("{w:.2}"));
        let speed = system_speed.unwrap_or(estimated_speed);
        let speed_source = if system_speed.is_some() { "Android" } else { "Estimated" };
        let (phase, phase_source) = phase_trend.update(status == "Charging",
            charging_phase(&sensor("charge_type")), pct, current);
        let speed_watts = speed_watts.map_or_else(|| "null".to_owned(), |w| format!("{w:.2}"));
        let sample = match (pct, current) {
            (Some(pct), Some(ua)) if status == "Charging" && (0..=100).contains(&pct)
                && ua != 0 && (-10_000_000..=10_000_000).contains(&ua) =>
                Some(Sample { at: Instant::now(), pct, ua,
                    counter: number("charge_counter").filter(|v| *v > 0 && *v <= 30_000_000),
                    watts: power_values(Some(ua), voltage).map(|p| p.0), temp: temp.filter(|v| (-400..=1000).contains(v)) }),
            _ => None,
        };
        if restore_pending {
            if let Some(live) = sample {
                let history = read(format!("{DATA}/history.csv"));
                tracker.restore_active(&history, now, live);
                restore_pending = false;
            } else if status != "Charging" {
                restore_pending = false;
            }
        }
        let saved = if sample.is_none() && status == "Charging" {
            tracker.missing_charging_sample()
        } else { tracker.update(sample) };
        if saved { tracker.persist(); }
        if tick % refresh_seconds() == 0 {
            let mask = notification_mask();
            if mask & 1 != 0 { publish_power(current, voltage, &status, pct); }
            else if power_enabled { cancel_power(); }
            power_enabled = mask & 1 != 0;
        }
        let json = format!("{{\"time\":{now},\"percent\":{},\"temp_deci_c\":{},\"current_ua\":{},\"voltage_uv\":{},\"usb_online\":{usb_online},\"usb_current_ua\":{},\"usb_voltage_uv\":{},\"usb_watts\":{usb_watts},\"charging_speed\":\"{speed}\",\"charging_speed_source\":\"{speed_source}\",\"charging_speed_watts\":{speed_watts},\"charger_max_watts\":{charger_watts},\"charger_max_ma\":{charger_current},\"charger_max_v\":{charger_voltage},\"charging_phase\":\"{phase}\",\"smoothed_current_ua\":{},\"smoothed_battery_watts\":{},\"status\":\"{}\"}}",
            opt(pct), opt(temp), opt(current), opt(voltage), opt(usb_current), opt(usb_voltage),
            smoothed.0.map_or_else(|| "null".into(), |v| format!("{v:.1}")),
            smoothed.1.map_or_else(|| "null".into(), |v| format!("{v:.3}")),
            if matches!(status.as_str(), "Charging"|"Discharging"|"Full"|"Not charging"|"Unknown") { &status } else { "Unknown" });
        let json = format!("{},\"charging_phase_source\":\"{phase_source}\",\"efficiency_percent\":{}}}", json.trim_end_matches('}'),
            efficiency_percent.map_or_else(|| "null".into(), |v| format!("{v:.2}")));
        if tick % 15 == 0 || (!previous_status.is_empty() && previous_status != status) {
            if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(format!("{DATA}/history.csv")) {
                let screen = screen_state();
                let counter = number("charge_counter").filter(|v| *v > 0 && *v <= 30_000_000);
                forecasts.record(now, pct, &status, &screen);
                sessions.record(now, pct, current, voltage, temp, &status, &screen);
                sessions.record_counter(now, counter);
                let _ = writeln!(f, "{now},{},{},{},{},{status},{screen},{}", opt(pct), opt(temp), opt(current), opt(voltage), opt(counter));
            }
            if fs::metadata(format!("{DATA}/history.csv")).map_or(false, |m| m.len() > 2_000_000) {
                let _ = fs::rename(format!("{DATA}/history.csv"), format!("{DATA}/history.prev.csv"));
            }
        }
        let status_changed = previous_status != status;
        previous_status = status.clone();
        if let Some(shared) = &shared {
            let mut state = shared.write().unwrap();
            state.0 = now;
            state.1 = json.clone();
            state.2 = tracker.clone();
            state.5 = live_history.clone();
            if tick % 15 == 0 || status_changed {
                state.3 = forecasts.clone();
                state.4 = sessions.clone();
            }
        }
        tick = tick.wrapping_add(1);
        thread::sleep(Duration::from_secs(1));
    }
}
fn opt(n: Option<i64>) -> String { n.map_or_else(|| "null".into(), |v| v.to_string()) }
fn main() {
    if std::env::args().any(|arg| arg == "--web-update-worker") {
        web_update_worker();
        return;
    }
    if std::env::args().any(|arg| arg == "--sample") {
        for name in ["capacity", "status", "temp", "current_now", "voltage_now"] {
            println!("{name}={}", sensor(name));
        }
        return;
    }
    run();
}

#[cfg(test)]
mod tests {
    #[test]
    fn accepts_private_lan_and_rejects_public_peers() {
        assert!(super::lan_peer("192.168.1.10".parse().unwrap()));
        assert!(super::lan_peer("10.0.0.2".parse().unwrap()));
        assert!(super::lan_peer("127.0.0.1".parse().unwrap()));
        assert!(!super::lan_peer("8.8.8.8".parse().unwrap()));
    }
    #[test]
    fn rejects_invalid_update_metadata() {
        use super::update_info;
        assert_eq!(update_info(r#"{"version":"0.21.14","versionCode":66}"#), Some(("0.21.14".into(), 66)));
        assert!(update_info(r#"{"version":"../../bad","versionCode":66}"#).is_none());
        assert!(update_info(r#"{"version":"0.21.14","versionCode":"66"}"#).is_none());
    }
    #[test]
    fn rejects_unsigned_or_tampered_release() {
        assert!(!super::verify_release(b"invalid checksum", &[0; 64], "test.zip", "test.zip"));
        assert!(!super::verify_release(b"", &[], "test.zip", "test.zip"));
    }
    #[test]
    fn validates_history_restore_rows() {
        use super::valid_history_csv;
        assert!(valid_history_csv("1700000000,50,350,1000000,4000000,Charging,On\n"));
        assert!(valid_history_csv("1700000000,50,null,null,null,Unknown\n"));
        assert!(!valid_history_csv("1700000000,101,350,1,2,Charging,On\n"));
        assert!(!valid_history_csv("1700000000,50,350,1,2,Charging,Invalid\n"));
        assert!(!valid_history_csv(""));
    }
    #[test]
    fn parses_android_charging_speed() {
        use super::android_speed_from_dump;
        assert_eq!(super::android_charger_limits("  Max charging current: 1725000\n  Max charging voltage: 5000000"), (Some(1.725), Some(5.0)));
        assert_eq!(super::android_charger_limits("Max charging current: 0"), (None, None));
        assert_eq!(super::android_watts_from_dump("mChargingWattage: 8625000"), Some(8.625));
        assert_eq!(super::android_watts_from_dump("mChargingWattage: -1"), None);
        assert_eq!(android_speed_from_dump("  mChargingSpeed: 2\n"), Some("Fast"));
        assert_eq!(android_speed_from_dump("mChargingSpeed: 1"), Some("Normal"));
        assert_eq!(android_speed_from_dump("mChargingSpeed: 0"), Some("Slow"));
        assert_eq!(android_speed_from_dump("mChargingSpeed: -1"), None);
        assert_eq!(android_speed_from_dump("unavailable"), None);
    }
    #[test]
    fn charging_speed_uses_smoothed_battery_power() {
        use super::{charging_phase, ChargingSpeed};
        let mut speed = ChargingSpeed::default();
        assert_eq!(charging_phase("Fast"), "Fast");
        assert_eq!(speed.update("Charging", Some(500_000), Some(4_000_000)), ("Slow", Some(2.0)));
        assert_eq!(speed.update("Charging", Some(2_000_000), Some(4_000_000)), ("Normal", Some(5.0)));
        assert_eq!(speed.update("Discharging", None, None), ("Not charging", None));
        assert_eq!(speed.update("Charging", Some(2_000_000), Some(4_000_000)), ("Fast", Some(8.0)));
        assert_eq!(speed.update("Charging", None, None), ("Unknown", None));
    }
    #[test]
    fn recognizes_screen_states() {
        assert_eq!(super::parse_screen_state("  mWakefulness=Awake\n"), "On");
        assert_eq!(super::parse_screen_state("  mWakefulness=Asleep\n"), "Off");
        assert_eq!(super::parse_screen_state("  mWakefulness=Dozing\n"), "Off");
        assert_eq!(super::parse_screen_state("permission denied"), "Unknown");
    }
    use super::{mem_kib, opt, power_values, valid_design, save_design_request, save_notifications_request, form_content_type, ChargeTracker, Sample, Instant, Duration, Estimate, consistent_estimates};
    #[test]
    fn rejects_invalid_notification_settings() {
        assert!(!save_notifications_request("POST /notifications HTTP/1.1\r\nHost: evil.example\r\nOrigin: https://evil.example\r\nContent-Type: application/x-www-form-urlencoded\r\nContent-Length: 7\r\n\r\nmask=31"));
        assert!(!save_notifications_request("POST /notifications HTTP/1.1\r\nHost: 127.0.0.1:8765\r\nOrigin: http://127.0.0.1:8765\r\nContent-Type: application/x-www-form-urlencoded\r\nContent-Length: 7\r\n\r\nmask=32"));
    }
    #[test]
    fn rejects_outliers_after_three_samples() {
        let estimates = [4000.0, 4020.0, 3980.0, 9000.0].map(|capacity| Estimate {
            delta: 40, mah: capacity * 0.4, timestamp: None, seconds: None, counter_mah: None, end_pct: None, quality_flags: 0
        });
        assert_eq!(consistent_estimates(&estimates).len(), 3);
    }
    #[test]
    fn weights_longer_sessions_and_near_full_endpoints() {
        let short = Estimate { delta: 20, mah: 800.0, timestamp: None, seconds: None,
            counter_mah: None, end_pct: None, quality_flags: 0 };
        let long = Estimate { delta: 40, mah: 1680.0, end_pct: Some(95), ..short };
        let result = super::weighted_capacity(&[short, long]).unwrap();
        assert!(result > 4080.0 && result < 4200.0);
        assert_eq!(super::weighted_capacity(&[]), None);
    }
    #[test]
    fn excludes_flagged_sessions_from_health_estimate() {
        let clean = Estimate { delta: 40, mah: 1600.0, timestamp: None, seconds: None,
            counter_mah: None, end_pct: None, quality_flags: 0 };
        let flagged = Estimate { quality_flags: super::COUNTER_MISMATCH | super::INTERRUPTED, ..clean };
        assert_eq!(consistent_estimates(&[clean, flagged]).len(), 1);
        assert_eq!(super::quality_label(&flagged), "Sensor mismatch");
    }
    #[test]
    fn stagnant_counter_is_excluded_but_missing_counter_is_not() {
        let start = Instant::now();
        let mut tracker = ChargeTracker::default();
        for second in 0..=360 {
            tracker.update(Some(Sample { at: start + Duration::from_secs(second),
                pct: 20 + (second / 18) as i64, ua: 3_600_000, counter: Some(1_000_000),
                watts: None, temp: None }));
        }
        assert!(tracker.update(None));
        let flagged = tracker.estimates[0];
        assert_eq!(flagged.quality_flags, super::COUNTER_STAGNANT);
        assert!(consistent_estimates(&[flagged]).is_empty());
        let missing = Estimate { quality_flags: 0, counter_mah: None, ..flagged };
        assert_eq!(consistent_estimates(&[missing]).len(), 1);
    }
    #[test]
    fn transient_reversal_preserves_start_without_integrating_gap() {
        let start = Instant::now();
        let sample = Sample { at: start, pct: 41, ua: 1_500_000,
            counter: None, watts: None, temp: None };
        let mut tracker = ChargeTracker::default();
        tracker.update(Some(sample));
        tracker.update(Some(Sample { at: start + Duration::from_secs(1), ..sample }));
        tracker.update(Some(Sample { at: start + Duration::from_secs(2), ua: -100, ..sample }));
        tracker.update(Some(Sample { at: start + Duration::from_secs(3), ..sample }));
        let active = tracker.active.unwrap();
        assert_eq!(active.first_pct, 41);
        assert_eq!(active.seconds, 1.0);
        assert!(!active.pending_gap);
    }
    #[test]
    fn long_gap_starts_new_session() {
        let start = Instant::now();
        let sample = Sample { at: start, pct: 41, ua: 1_500_000,
            counter: None, watts: None, temp: None };
        let mut tracker = ChargeTracker::default();
        tracker.update(Some(sample));
        tracker.update(Some(Sample { at: start + Duration::from_secs(10), pct: 42, ..sample }));
        assert_eq!(tracker.active.unwrap().first_pct, 42);
    }
    #[test]
    fn restores_continuous_charging_history_after_restart() {
        let start = Instant::now();
        let live = Sample { at: start, pct: 44, ua: 1_500_000, counter: Some(2_000_000),
            watts: None, temp: None };
        let history = "900,41,350,1500000,4000000,Charging,Off,1500000\n915,42,350,1500000,4000000,Charging,Off,1520000\n930,44,350,1500000,4000000,Charging,Off,1540000\n";
        let mut tracker = ChargeTracker::default();
        tracker.restore_active(history, 940, live);
        let session = tracker.active.unwrap();
        assert_eq!(session.first_pct, 41);
        assert_eq!(session.seconds, 30.0);
        assert!((session.mah - 12.5).abs() < 0.001);
        assert!(!tracker.update(Some(live)));
        assert_eq!(tracker.active.unwrap().first_pct, 41);
        assert_eq!(tracker.active.unwrap().seconds, 30.0);
        assert!(!tracker.update(Some(Sample { at: start + Duration::from_secs(1), pct: 45, ..live })));
        assert_eq!(tracker.active.unwrap().first_pct, 41);
    }
    #[test]
    fn does_not_restore_stale_or_disconnected_history() {
        let live = Sample { at: Instant::now(), pct: 44, ua: 1_500_000,
            counter: None, watts: None, temp: None };
        let mut tracker = ChargeTracker::default();
        tracker.restore_active("900,41,350,1500000,4000000,Charging\n915,44,350,1500000,4000000,Discharging\n", 1000, live);
        assert!(tracker.active.is_none());
        tracker.restore_active("800,41,350,1500000,4000000,Charging\n815,44,350,1500000,4000000,Charging\n", 1000, live);
        assert!(tracker.active.is_none());
    }
    #[test]
    fn recovers_completed_run_using_verified_counter_across_gap() {
        let mut history=String::new();
        for i in 0..=40 {
            let t=1000+i*15+if i>=20 { 20 } else { 0 };
            let pct=40+i/2;
            let counter=1_000_000+i*15_000+if i>=20 { 20_000 } else { 0 };
            history.push_str(&format!("{t},{pct},350,3600000,4000000,Charging,Off,{counter}\n"));
        }
        history.push_str("1621,60,350,0,4000000,Full,Off,1620000\n");
        let mut tracker=ChargeTracker::default();
        assert!(tracker.recover_completed(&history));
        assert_eq!(tracker.estimates.len(),1);
        assert_eq!(tracker.estimates[0].delta,20);
        assert!(!tracker.recover_completed(&history));
        assert_eq!(tracker.estimates.len(),1);
    }
    #[test]
    fn recovery_accepts_brief_current_reversal_only_with_counter() {
        let mut history=String::new();
        for i in 0..=40 {
            let current=if i==20 { -1000 } else { 3_600_000 };
            let counter=1_000_000+i*15_000;
            history.push_str(&format!("{},{},350,{current},4000000,Charging,Off,{counter}\n",1000+i*15,40+i/2));
        }
        history.push_str("1601,60,350,0,4000000,Full,Off,1600000\n");
        let mut tracker=ChargeTracker::default();
        assert!(tracker.recover_completed(&history));
        assert_eq!(tracker.estimates[0].delta,20);
        assert!(!tracker.recover_completed(&history));
    }
    #[test]
    fn integrates_partial_charging_and_rejects_gaps() {
        let mut tracker = ChargeTracker::default();
        let start = Instant::now();
        for second in 0..=360 {
            let sample = Sample { at: start + Duration::from_secs(second), pct: 20 + (second / 18) as i64, ua: -3_600_000,
                counter: Some(1_000_000 + second as i64 * 1000), watts: Some(4.0), temp: Some(350) };
            assert!(!tracker.update(Some(sample)));
        }
        assert!(tracker.update(None));
        assert_eq!(tracker.estimates.len(), 1);
        let estimate = tracker.estimates[0];
        assert_eq!(estimate.delta, 20);
        assert!((estimate.mah - 360.0).abs() < 0.01);
        assert_eq!(estimate.counter_mah, Some(360.0));
        assert!(tracker.json().contains("\"session_capacity_mah\":1800"));
        let sample = Sample { at: start, pct: 20, ua: 1000000, counter: None, watts: None, temp: None };
        tracker.update(Some(sample));
        assert!(!tracker.update(Some(Sample { at: start + Duration::from_secs(60), pct: 40, ..sample })));
        assert!(!tracker.update(None));
        assert_eq!(tracker.estimates.len(), 1);
    }
    #[test]
    fn accepts_browser_form_charset() {
        assert!(form_content_type("application/x-www-form-urlencoded;charset=UTF-8"));
        assert!(!form_content_type("text/plain"));
    }
    #[test]
    fn validates_design_capacity_and_rejects_cross_origin() {
        assert_eq!(valid_design("5000"), Some(5000));
        assert_eq!(valid_design("0"), None);
        assert_eq!(valid_design("30001"), None);
        assert!(!save_design_request("POST /design HTTP/1.1\r\nHost: evil.example\r\nOrigin: https://evil.example\r\nContent-Type: application/x-www-form-urlencoded\r\nContent-Length: 8\r\n\r\nmah=5000"));
    }
    #[test]
    fn parses_memory_fields() {
        let info = "MemTotal: 3000000 kB\nMemAvailable: 12345 kB\n";
        assert_eq!(mem_kib(info, "MemAvailable"), Some(12345));
        assert_eq!(mem_kib(info, "MemFree"), None);
    }
    #[test]
    fn battery_power_uses_micro_units() {
        let (w, a, v) = power_values(Some(-1_000_000), Some(4_000_000)).unwrap();
        assert_eq!((w, a, v), (4.0, 1.0, 4.0));
        assert!(power_values(None, Some(4_000_000)).is_none());
        assert!(power_values(Some(i64::MIN), Some(4_000_000)).is_none());
    }
    #[test]
    fn missing_sensor_is_null() {
        assert_eq!(opt(None), "null");
        assert_eq!(opt(Some(-123)), "-123");
    }
}
