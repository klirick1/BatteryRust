#[derive(Clone)]
struct Sample {
    time: u64,
    pct: i64,
    current: Option<i64>,
    voltage: Option<i64>,
    temp: Option<i64>,
    counter: Option<i64>,
    status: String,
    screen: String,
}

#[derive(Clone, Default)]
pub struct Sessions { samples: Vec<Sample> }

impl Sessions {
    pub fn dashboard_json(&self, now: u64) -> String {
        let start = now.saturating_sub(86400);
        let mut rows: Vec<&Sample> = Vec::new();
        for s in self.samples.iter().filter(|s| s.time >= start && s.time <= now) {
            if rows.last().map_or(false, |p| (p.time-start)/120 == (s.time-start)/120 && p.status == s.status) {
                *rows.last_mut().unwrap() = s;
            } else {
                rows.push(s);
            }
        }
        let n = |v: Option<f64>| v.map_or_else(|| "null".into(), |x| format!("{x:.4}"));
        let values: Vec<_> = rows.iter().map(|s| {
            let current = s.current.filter(|v| (-20_000_000..=20_000_000).contains(v)).map(|v| (v as f64).abs());
            let voltage = s.voltage.filter(|v| (1_000_000..=6_000_000).contains(v)).map(|v| v as f64);
            let status = match s.status.as_str() {
                "Charging" => "Charging", "Discharging" => "Discharging",
                "Full" => "Full", "Not charging" => "Not charging", _ => "Unknown",
            };
            format!("{{\"time\":{},\"pct\":{},\"temp\":{},\"counter\":{},\"voltage\":{},\"screen\":\"{}\",\"current\":{},\"power\":{},\"status\":\"{}\"}}",
                s.time, s.pct, n(s.temp.map(|v| v as f64)), n(s.counter.map(|v| v as f64)),
                n(voltage.map(|v| v/1e6)), match s.screen.as_str() { "On" => "On", "Off" => "Off", _ => "Unknown" },
                n(current.map(|v| v/1000.0)), n(current.zip(voltage).filter(|(i,_)| *i > 0.0).map(|(i,v)| i*v/1e12)), status)
        }).collect();
        format!("[{}]", values.join(","))
    }
    pub fn record_counter(&mut self, time: u64, counter: Option<i64>) {
        if let Some(s)=self.samples.last_mut().filter(|s| s.time==time) { s.counter=counter; }
    }
    pub fn groups_json(&self, gap: u64) -> String {
        let mut groups: Vec<Vec<&Sample>>=Vec::new();
        let mut active=false;
        for s in &self.samples {
            if !matches!(s.status.as_str(), "Charging"|"Discharging") { active=false; continue; }
            let same=active && groups.last().and_then(|g| g.last()).map_or(false, |p|
                p.status==s.status && s.time-p.time<=gap);
            if !same { groups.push(Vec::new()); }
            groups.last_mut().unwrap().push(s); active=true;
        }
        let n=|v: Option<f64>| v.map_or_else(|| "null".into(), |x| format!("{x:.4}"));
        let result: Vec<_>=groups.iter().rev().take(100).map(|g| {
            let first=g[0]; let last=g[g.len()-1];
            let average=|get: fn(&Sample)->Option<f64>| {
                let values: Vec<_>=g.iter().filter_map(|s| get(s)).collect();
                if values.is_empty() { None } else { Some(values.iter().sum::<f64>()/values.len() as f64) }
            };
            let power=|s: &Sample| s.current.zip(s.voltage).filter(|(i,v)|
                (-20_000_000..=20_000_000).contains(i) && (1_000_000..=6_000_000).contains(v))
                .map(|(i,v)| (i as f64*v as f64).abs()/1e12);
            let max_power=g.iter().filter_map(|s| power(s)).reduce(f64::max);
            let max_temp=g.iter().filter_map(|s| s.temp).max().map(|v| v as f64/10.0);
            let mut mah=0.0; let mut seconds=0u64;
            let mut bands=[(0u64,0i64);10];
            for pair in g.windows(2) {
                let (a,b)=(pair[0],pair[1]); let dt=b.time-a.time;
                if dt>180 { continue; }
                if let (Some(i),Some(j))=(a.current,b.current) {
                    if (-20_000_000..=20_000_000).contains(&i) && (-20_000_000..=20_000_000).contains(&j) {
                        mah+=( (i as f64).abs()+(j as f64).abs())*0.5*dt as f64/3_600_000.0;
                        seconds+=dt;
                        let band=(a.pct as usize/10).min(9);
                        bands[band].0+=dt; bands[band].1+=(b.pct-a.pct).abs();
                    }
                }
            }
            let ranges: Vec<_>=bands.iter().enumerate().filter(|(_, (t,d))| *t>=60 && *d>0)
                .map(|(i,(t,d))| format!("{{\"low\":{},\"rate\":{:.3}}}",i*10,*d as f64*3600.0/ *t as f64)).collect();
            // Bound chart payload for very long sessions, retaining endpoints.
            let stride=(g.len()/240).max(1);
            let mut chart: Vec<_>=g.iter().step_by(stride).map(|s| format!("{{\"time\":{},\"pct\":{}}}",s.time,s.pct)).collect();
            if (g.len()-1)%stride!=0 { chart.push(format!("{{\"time\":{},\"pct\":{}}}",last.time,last.pct)); }
            let counter=first.counter.zip(last.counter).map(|(a,b)| (b as f64-a as f64).abs()/1000.0);
            format!("{{\"status\":\"{}\",\"start\":{},\"end\":{},\"first_pct\":{},\"last_pct\":{},\"count\":{},\"avg_current\":{},\"avg_power\":{},\"avg_temp\":{},\"peak_power\":{},\"peak_temp\":{},\"mah\":{},\"counter\":{},\"bands\":[{}],\"chart\":[{}]}}",
                first.status,first.time,last.time,first.pct,last.pct,g.len(),
                n(average(|s| s.current.filter(|i| (-20_000_000..=20_000_000).contains(i)).map(|i| (i as f64).abs()/1000.0))),
                n(average(power)),n(average(|s| s.temp.map(|t| t as f64/10.0))),n(max_power),n(max_temp),
                n((seconds>0).then_some(mah)),n(counter),ranges.join(","),chart.join(","))
        }).collect();
        format!("[{}]",result.join(","))
    }
    // Bucket longer ranges to keep chart responses small. Keep the latest
    // observation in each bucket and preserve invalid readings as null.
    pub fn series_json(&self, now: u64, range: u64) -> String {
        let start=now.saturating_sub(range);
        let width=(range / 120).max(1);
        let mut buckets: Vec<&Sample>=Vec::new();
        for s in self.samples.iter().filter(|s| s.time>=start && s.time<=now) {
            if buckets.last().map_or(false, |p| (p.time-start)/width == (s.time-start)/width) {
                *buckets.last_mut().unwrap()=s;
            } else { buckets.push(s); }
        }
        let n=|v: Option<f64>| v.map_or_else(|| "null".into(), |x| format!("{x:.4}"));
        let rows: Vec<_>=buckets.iter().map(|s| {
            let i=s.current.filter(|v| (-20_000_000..=20_000_000).contains(v)).map(|v| v.abs() as f64);
            let v=s.voltage.filter(|v| (1_000_000..=6_000_000).contains(v)).map(|v| v as f64);
            let t=s.temp.filter(|v| (-400..=1000).contains(v)).map(|v| v as f64/10.0);
            format!("{{\"time\":{},\"temperature\":{},\"current\":{},\"voltage\":{},\"power\":{}}}",
                s.time,n(t),n(i.map(|x| x/1000.0)),n(v.map(|x| x/1e6)),n(i.zip(v).map(|(a,b)| a*b/1e12)))
        }).collect();
        format!("[{}]",rows.join(","))
    }
    pub fn daily_json(&self, now: u64) -> String {
        let (mut charged, mut used, mut on, mut off, mut charging) = (0i64,0i64,0u64,0u64,0u64);
        for pair in self.samples.windows(2) {
            let (a,b) = (&pair[0], &pair[1]);
            if a.time < now.saturating_sub(86400) || b.time > now { continue; }
            let dt = b.time-a.time;
            if dt > 180 { continue; }
            let delta = b.pct-a.pct;
            if delta.abs() <= 5 {
                if delta>0 && b.status=="Charging" { charged+=delta; }
                if delta<0 && b.status=="Discharging" { used-=delta; }
            }
            if a.screen=="On" { on+=dt; }
            if a.screen=="Off" { off+=dt; }
            if a.status=="Charging" { charging+=dt; }
        }
        format!("{{\"charged\":{charged},\"used\":{used},\"screen_on_seconds\":{on},\"screen_off_seconds\":{off},\"charging_seconds\":{charging}}}")
    }
    pub fn metric_json(&self, now: u64, range: u64) -> String {
        let mut result=Vec::new();
        for metric in 0..4 {
            let values: Vec<f64> = self.samples.iter().filter(|s| s.time >= now.saturating_sub(range) && s.time <= now)
                .filter_map(|s| match metric {
                    0 => s.temp.filter(|v| (-400..=1000).contains(v)).map(|v| v as f64 / 10.0),
                    1 => s.current.filter(|v| (-20_000_000..=20_000_000).contains(v)).map(|v| v.abs() as f64 / 1000.0),
                    2 => s.voltage.filter(|v| (1_000_000..=6_000_000).contains(v)).map(|v| v as f64 / 1e6),
                    _ => s.current.zip(s.voltage).filter(|(i,v)| (-20_000_000..=20_000_000).contains(i)
                        && (1_000_000..=6_000_000).contains(v)).map(|(i,v)| (i as f64*v as f64).abs()/1e12),
                }).collect();
            if values.is_empty() { result.push("null".to_owned()); continue; }
            let min=values.iter().copied().fold(f64::INFINITY,f64::min);
            let max=values.iter().copied().fold(f64::NEG_INFINITY,f64::max);
            let avg=values.iter().sum::<f64>()/values.len() as f64;
            result.push(format!("{{\"min\":{min:.4},\"max\":{max:.4},\"average\":{avg:.4}}}"));
        }
        format!("{{\"temperature\":{},\"current\":{},\"voltage\":{},\"power\":{}}}",result[0],result[1],result[2],result[3])
    }
    pub fn load(previous: &str, current: &str) -> Self {
        let mut s = Self::default();
        for path in [previous, current] {
            if let Ok(text) = std::fs::read_to_string(path) {
                for line in text.lines() {
                    let f: Vec<_> = line.split(',').collect();
                    if f.len() < 6 { continue; }
                    s.record(f[0].parse().unwrap_or(0), f[1].parse().ok(), f[3].parse().ok(),
                        f[4].parse().ok(), f[2].parse().ok(), f[5], f.get(6).copied().unwrap_or("Unknown"));
                    if let Some(last)=s.samples.last_mut() {
                        if last.time==f[0].parse::<u64>().unwrap_or(0) { last.counter=f.get(7).and_then(|v| v.parse().ok()); }
                    }
                }
            }
        }
        s
    }
    pub fn record(&mut self, time: u64, pct: Option<i64>, current: Option<i64>, voltage: Option<i64>, temp: Option<i64>, status: &str, screen: &str) {
        let Some(pct) = pct.filter(|v| (0..=100).contains(v)) else { return };
        if time == 0 || self.samples.last().map_or(false, |s| time <= s.time) { return; }
        self.samples.push(Sample { time, pct, current, voltage, temp, counter:None, status: status.into(), screen: screen.into() });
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
