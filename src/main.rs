use std::{fs, io::{Read, Write}, net::TcpListener, path::Path, thread, time::{Duration, SystemTime, UNIX_EPOCH}};

const DATA: &str = "/data/adb/battery-rust";
const BAT: &str = "/sys/class/power_supply/battery";
const ENABLE: &str = "/sys/class/power_supply/battery/charging_enabled";

fn read(path: impl AsRef<Path>) -> String {
    fs::read_to_string(path).unwrap_or_default().trim().to_owned()
}
fn sensor(name: &str) -> String { read(format!("{BAT}/{name}")) }
fn number(name: &str) -> Option<i64> { sensor(name).parse().ok() }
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
    use super::opt;
    #[test]
    fn missing_sensor_is_null() {
        assert_eq!(opt(None), "null");
        assert_eq!(opt(Some(-123)), "-123");
    }
}
