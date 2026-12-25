#[derive(Clone)]
struct Sample {
    time: u64,
    pct: i64,
    current: Option<i64>,
    voltage: Option<i64>,
    temp: Option<i64>,
    status: String,
    screen: String,
}

#[derive(Default)]
pub struct Sessions { samples: Vec<Sample> }

impl Sessions {
    pub fn load(previous: &str, current: &str) -> Self {
        let mut s = Self::default();
        for path in [previous, current] {
            if let Ok(text) = std::fs::read_to_string(path) {
                for line in text.lines() {
                    let f: Vec<_> = line.split(',').collect();
                    if f.len() < 6 { continue; }
                    s.record(f[0].parse().unwrap_or(0), f[1].parse().ok(), f[3].parse().ok(),
                        f[4].parse().ok(), f[2].parse().ok(), f[5], f.get(6).copied().unwrap_or("Unknown"));
                }
            }
        }
        s
    }
    pub fn record(&mut self, time: u64, pct: Option<i64>, current: Option<i64>, voltage: Option<i64>, temp: Option<i64>, status: &str, screen: &str) {
        let Some(pct) = pct.filter(|v| (0..=100).contains(v)) else { return };
        if time == 0 || self.samples.last().map_or(false, |s| time <= s.time) { return; }
        self.samples.push(Sample { time, pct, current, voltage, temp, status: status.into(), screen: screen.into() });
        if self.samples.len() > 16000 { self.samples.drain(..1000); }
    }
    pub fn json(&self, gap: u64) -> String {
        let Some(last) = self.samples.last().filter(|s| matches!(s.status.as_str(), "Charging"|"Discharging")) else {
            return "{\"available\":false}".into();
        };
        let mut start = self.samples.len()-1;
        while start > 0 {
            let (a,b) = (&self.samples[start-1], &self.samples[start]);
            if a.status != last.status || b.time-a.time > gap { break; }
            start -= 1;
        }
        let rows = &self.samples[start..];
        let first = &rows[0];
        let seconds = last.time-first.time;
        let delta = last.pct-first.pct;
        let (mut mah, mut charge_secs, mut watt_secs, mut power_secs) = (0.0,0u64,0.0,0u64);
        let mut peak_w: Option<f64> = None;
        let peak_temp = rows.iter().filter_map(|s| s.temp).filter(|t| (-400..=1000).contains(t)).max();
        let (mut on,mut off,mut unknown) = (0u64,0u64,0u64);
        let (mut on_delta,mut off_delta) = (0i64,0i64);
        let (mut on_mah,mut off_mah,mut on_cov,mut off_cov) = (0.0,0.0,0u64,0u64);
        for pair in rows.windows(2) {
            let (a,b) = (&pair[0],&pair[1]);
            let dt = b.time-a.time;
            // Match the dashboard's 3-minute integration limit.
            if dt > 180 { continue; }
            match a.screen.as_str() {
                "On" => { on+=dt; on_delta+=(b.pct-a.pct).abs(); },
                "Off" => { off+=dt; off_delta+=(b.pct-a.pct).abs(); },
                _ => unknown+=dt,
            }
            let valid_i = |v: Option<i64>| v.filter(|i| (-20_000_000..=20_000_000).contains(i) && *i != 0).map(|i| i.abs() as f64);
            if let (Some(i),Some(j)) = (valid_i(a.current),valid_i(b.current)) {
                let amount = (i+j)*0.5*dt as f64/3_600_000.0;
                mah+=amount; charge_secs+=dt;
                if a.screen=="On" { on_mah+=amount; on_cov+=dt; }
                if a.screen=="Off" { off_mah+=amount; off_cov+=dt; }
                let volts = |v: Option<i64>| v.filter(|v| (1_000_000..=6_000_000).contains(v)).map(|v| v as f64);
                if let (Some(v),Some(w)) = (volts(a.voltage),volts(b.voltage)) {
                    let (p,q) = (i*v/1e12,j*w/1e12);
                    watt_secs+=(p+q)*0.5*dt as f64; power_secs+=dt;
                    peak_w=Some(peak_w.unwrap_or(0.0).max(p).max(q));
                }
            }
        }
        let num = |v: Option<f64>| v.map_or_else(|| "null".into(), |v| format!("{v:.3}"));
        let rate = |d: i64, t: u64| if t>=60 { Some(d as f64*3600.0/t as f64) } else { None };
        format!("{{\"available\":true,\"charging\":{},\"first_pct\":{},\"last_pct\":{},\"seconds\":{seconds},\"delta\":{delta},\"peak_temp_deci_c\":{},\"rate\":{},\"mah\":{},\"average_watts\":{},\"peak_watts\":{},\"on\":{on},\"off\":{off},\"unknown\":{unknown},\"on_rate\":{},\"off_rate\":{},\"on_mah\":{},\"off_mah\":{},\"on_coverage\":{on_cov},\"off_coverage\":{off_cov}}}",
            last.status=="Charging",first.pct,last.pct,peak_temp.map_or_else(|| "null".into(), |t| t.to_string()),num(rate(delta.abs(),seconds)),
            num((charge_secs>0).then_some(mah)),num((power_secs>0).then(|| watt_secs/power_secs as f64)),
            num(peak_w),num(rate(on_delta,on)),num(rate(off_delta,off)),
            num((on_cov>0).then_some(on_mah)),num((off_cov>0).then_some(off_mah)))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn aggregates_current_session_and_splits_status() {
        let mut s=Sessions::default();
        s.record(100,Some(80),Some(1_000_000),Some(4_000_000),Some(320),"Charging","On");
        s.record(160,Some(81),Some(1_000_000),Some(4_000_000),Some(330),"Charging","Off");
        let json=s.json(180);
        assert!(json.contains("\"average_watts\":4.000"));
        assert!(json.contains("\"on\":60"));
        s.record(200,Some(81),None,None,None,"Discharging","Off");
        assert!(s.json(180).contains("\"seconds\":0"));
    }
}
