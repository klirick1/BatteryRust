use std::{fs, io::{Read, Write}, net::TcpListener, path::Path, process::{Command, Stdio}, thread, time::{Duration, SystemTime, UNIX_EPOCH}};

const DATA: &str = "/data/adb/battery-rust";
const BAT: &str = "/sys/class/power_supply/battery";
const ENABLE: &str = "/sys/class/power_supply/battery/charging_enabled";

fn read(path: impl AsRef<Path>) -> String {
    fs::read_to_string(path).unwrap_or_default().trim().to_owned()
}
fn sensor(name: &str) -> String { read(format!("{BAT}/{name}")) }
fn number(name: &str) -> Option<i64> { sensor(name).parse().ok() }

fn mem_kib(text: &str, key: &str) -> Option<u64> {
    text.lines().find_map(|line| {
        let (name, value) = line.split_once(':')?;
        if name != key { return None; }
        value.split_whitespace().next()?.parse().ok()
    })
}

fn ram_json() -> String {
    let info = read("/proc/meminfo");
    let total = mem_kib(&info, "MemTotal");
    let available = mem_kib(&info, "MemAvailable");
    let used = total.zip(available).map(|(t, a)| t.saturating_sub(a));
    let swap_total = mem_kib(&info, "SwapTotal");
    let swap_free = mem_kib(&info, "SwapFree");
    let swap_used = swap_total.zip(swap_free).map(|(t, f)| t.saturating_sub(f));
    let rss = mem_kib(&read("/proc/self/status"), "VmRSS");
    let n = |v: Option<u64>| v.map_or_else(|| "null".into(), |x| x.to_string());
    format!("{{\"total_kib\":{},\"available_kib\":{},\"used_kib\":{},\"swap_total_kib\":{},\"swap_used_kib\":{},\"daemon_rss_kib\":{}}}",
        n(total), n(available), n(used), n(swap_total), n(swap_used), n(rss))
}

#[derive(Default)]
struct Alerts {
    initialized: bool,
    low: bool,
    high: bool,
    hot: bool,
    plugged: Option<bool>,
}

// The companion owns Android notification permission and channels.
fn notify(tag: &str, message: &str) -> bool {
    Command::new("/system/bin/am")
        .args(["broadcast", "--include-stopped-packages", "-n",
            "org.batteryrust.companion/.AlertReceiver", "-a",
            "org.batteryrust.companion.ALERT", "--es", "tag", tag, "--es", "message", message])
        .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
        .status().map_or(false, |s| s.success())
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

fn publish_power(current: Option<i64>, voltage: Option<i64>, status: &str) {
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
                "org.batteryrust.companion.POWER", "--es", "watts", &label, "--es", "detail", &detail])
            .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
    }
}

impl Alerts {
    fn update(&mut self, pct: Option<i64>, temp: Option<i64>, plugged: Option<bool>) {
        if !self.initialized {
            self.low = pct.map_or(false, |p| p <= 20);
            self.high = pct.map_or(false, |p| p >= 80);
            self.hot = temp.map_or(false, |t| t >= 450);
            self.plugged = plugged;
            self.initialized = true;
            return;
        }
        if let Some(p) = pct {
            if p > 25 { self.low = false; }
            if p < 75 { self.high = false; }
            if p <= 20 && !self.low {
                self.low = notify("battery-rust-low", "Baterai tersisa 20% atau kurang.");
            }
            if p >= 80 && !self.high {
                self.high = notify("battery-rust-high", "Baterai mencapai 80% atau lebih.");
            }
        }
        if let Some(t) = temp {
            if t <= 420 { self.hot = false; }
            if t >= 450 && !self.hot {
                self.hot = notify("battery-rust-temp", "Suhu baterai mencapai 45°C atau lebih.");
            }
        }
        if let Some(connected) = plugged {
            if self.plugged.is_some() && self.plugged != Some(connected) {
                let message = if connected { "Charger tersambung." } else { "Charger dilepas." };
                if notify("battery-rust-charger", message) { self.plugged = Some(connected); }
            } else { self.plugged = Some(connected); }
        }
    }
}

fn plugged(status: &str) -> Option<bool> {
    let mut found = false;
    let mut connected = false;
    if let Ok(entries) = fs::read_dir("/sys/class/power_supply") {
        for entry in entries.flatten() {
            let path = entry.path();
            if matches!(read(path.join("type")).as_str(), "USB" | "USB_DCP" | "USB_CDP" | "USB_PD" | "Mains" | "Wireless") {
                match read(path.join("online")).as_str() {
                    "1" => { found = true; connected = true; }
                    "0" => found = true,
                    _ => (),
                }
            }
        }
    }
    if found { Some(connected) } else {
        match status {
            "Charging" | "Full" => Some(true),
            "Discharging" => Some(false),
            _ => None,
        }
    }
}
fn restore() {
    let marker = format!("{DATA}/paused");
    if Path::new(&marker).exists() && fs::write(ENABLE, "1").is_ok() {
        let _ = fs::remove_file(marker);
    }
}
fn run() {
    let _ = fs::create_dir_all(DATA);
    restore();
    let listener = TcpListener::bind("127.0.0.1:8765").ok();
    if let Some(l) = &listener { let _ = l.set_nonblocking(true); }
    let mut tick = 0u32;
    let mut alerts = Alerts::default();
    loop {
        if Path::new(&format!("{DATA}/stop")).exists() {
            restore();
            break;
        }
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
        let pct = number("capacity");
        let temp = number("temp");
        let current = number("current_now");
        let voltage = number("voltage_now");
        let status = sensor("status");
        if tick % 15 == 0 {
            alerts.update(pct, temp, plugged(&status));
            publish_power(current, voltage, &status);
        }
        let config = read(format!("{DATA}/config"));
        // Charging control requires explicit enable=1 and valid thresholds.
        let mut enabled = false;
        let (mut high, mut low) = (80, 75);
        for line in config.lines() {
            if let Some((k,v)) = line.split_once('=') {
                match k.trim() {
                    "control" => enabled = v.trim() == "1",
                    "high" => high = v.trim().parse().unwrap_or(0),
                    "low" => low = v.trim().parse().unwrap_or(0),
                    _ => (),
                }
            }
        }
        let marker = format!("{DATA}/paused");
        let valid = enabled && low >= 20 && high <= 95 && low < high && pct.is_some() && temp.is_some();
        if !valid || temp.map_or(true, |v| v >= 450 || v < 0) {
            restore();
        } else if let Some(p) = pct {
            if p <= low { restore(); }
            else if p >= high && sensor("charging_enabled") == "1" && matches!(status.as_str(), "Charging" | "Full") && !Path::new(&marker).exists() {
                // Record ownership before changing the driver, so a restart can restore it.
                if fs::write(&marker, "1").is_ok() && fs::write(ENABLE, "0").is_err() { restore(); }
            }
        }
        let paused = Path::new(&marker).exists();
        let json = format!("{{\"time\":{now},\"percent\":{},\"temp_deci_c\":{},\"current_ua\":{},\"voltage_uv\":{},\"status\":\"{}\",\"paused\":{paused}}}",
            opt(pct), opt(temp), opt(current), opt(voltage),
            if matches!(status.as_str(), "Charging"|"Discharging"|"Full"|"Not charging"|"Unknown") { &status } else { "Unknown" });
        if tick % 60 == 0 {
            if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(format!("{DATA}/history.csv")) {
                let _ = writeln!(f, "{now},{},{},{},{},{status}", opt(pct), opt(temp), opt(current), opt(voltage));
            }
            if fs::metadata(format!("{DATA}/history.csv")).map_or(false, |m| m.len() > 2_000_000) {
                let _ = fs::rename(format!("{DATA}/history.csv"), format!("{DATA}/history.prev.csv"));
            }
        }
        if let Some(l) = &listener {
            for _ in 0..4 {
                let Ok((mut stream, _)) = l.accept() else { break };
                let _ = stream.set_read_timeout(Some(Duration::from_millis(200)));
                let _ = stream.set_write_timeout(Some(Duration::from_millis(200)));
                let mut buf = [0u8; 1024];
                let n = stream.read(&mut buf).unwrap_or(0);
                let req = std::str::from_utf8(&buf[..n]).unwrap_or("");
                let (typ, body) = if req.starts_with("GET /api ") {
                    ("application/json", json.clone())
                } else if req.starts_with("GET /ram ") {
                    ("application/json", ram_json())
                } else if req.starts_with("GET /history ") {
                    ("text/plain", read(format!("{DATA}/history.csv")))
                } else if req.starts_with("GET / ") {
                    ("text/html", include_str!("../dashboard.html").to_owned())
                } else { continue };
                let _ = write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: {typ}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{body}", body.len());
            }
        }
        tick = tick.wrapping_add(1);
        thread::sleep(Duration::from_secs(1));
    }
}
fn opt(n: Option<i64>) -> String { n.map_or_else(|| "null".into(), |v| v.to_string()) }
fn main() {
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
    use super::{mem_kib, opt, power_values};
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
