// Forecasts use the same sampled history that is persisted to history.csv.
#[derive(Clone, Debug)]
struct Point {
    time: u64,
    pct: i64,
    status: String,
    screen: String,
}

#[derive(Clone, Default)]
pub struct Forecasts {
    points: Vec<Point>,
}

impl Forecasts {
    pub fn load(previous: &str, current: &str) -> Self {
        let mut result = Self::default();
        for path in [previous, current] {
            if let Ok(contents) = std::fs::read_to_string(path) {
                for line in contents.lines() {
                    let fields: Vec<_> = line.split(',').collect();
                    if fields.len() < 6 { continue; }
                    result.record(fields[0].parse().unwrap_or(0), fields[1].parse().ok(),
                        fields[5], fields.get(6).copied().unwrap_or("Unknown"));
                }
            }
        }
        result
    }

    pub fn record(&mut self, time: u64, pct: Option<i64>, status: &str, screen: &str) {
        let Some(pct) = pct.filter(|v| (0..=100).contains(v)) else { return };
        if time == 0 || self.points.last().map_or(false, |p| time <= p.time) { return; }
        self.points.push(Point { time, pct, status: status.to_owned(), screen: screen.to_owned() });
        // Retain at most 48 hours of 15-second samples, including status transitions.
        let cutoff = time.saturating_sub(172_800);
        let first = self.points.partition_point(|p| p.time < cutoff).max(self.points.len().saturating_sub(16_000));
        if first > 0 { self.points.drain(..first); }
    }

    pub fn json(&self, now: u64) -> String {
        let Some(last) = self.points.last() else { return unavailable("Learning") };
        if now.saturating_sub(last.time) > 180 || last.time > now { return unavailable("Unavailable"); }
        if last.status == "Full" || (last.status == "Charging" && last.pct == 100) { return unavailable("Full"); }
        let charging = last.status == "Charging";
        if !charging && last.status != "Discharging" { return unavailable("Unavailable"); }
        let mut start = self.points.len() - 1;
        while start > 0 {
            let (a, b) = (&self.points[start-1], &self.points[start]);
            if a.time < now.saturating_sub(21_600) || b.time-a.time > 180 || a.status != last.status
                || (charging && a.pct > b.pct) || (!charging && a.pct < b.pct) { break; }
            start -= 1;
        }
        let first = &self.points[start];
        let elapsed = last.time - first.time;
        let change = (last.pct - first.pct).abs();
        let stable = change >= 2 && elapsed >= 900;
        // Use completed, continuous runs of the same status while the current
        // run is too short. Do not bridge recording gaps or reversed levels.
        let historical_rate = || {
            let mut rates=Vec::new();
            let mut end=start;
            while end>0 {
                let mut i=end-1;
                let last=&self.points[i];
                if last.status != last_status(charging) { end=i; continue; }
                while i>0 {
                    let (a,b)=(&self.points[i-1],&self.points[i]);
                    if a.status!=last.status || b.time-a.time>180
                        || (charging && a.pct>b.pct) || (!charging && a.pct<b.pct) { break; }
                    i-=1;
                }
                let dt=last.time-self.points[i].time;
                let dp=(last.pct-self.points[i].pct).abs();
                if dt>=900 && dp>=2 { rates.push(dt as f64/dp as f64); }
                end=i;
            }
            if rates.is_empty() { None } else {
                rates.sort_by(|a,b| a.total_cmp(b));
                Some(rates[rates.len()/2])
            }
        };
        let (rate,confidence,source)=if stable {
            (elapsed as f64/change as f64,"Estimated","Current session")
        } else if let Some(rate)=historical_rate() {
            (rate,"Low","Previous sessions")
        } else if change>=1 && elapsed>=60 {
            (elapsed as f64/change as f64,"Low","Recent trend")
        } else { return unavailable("Learning"); };
        let mut remaining = if charging { (100-last.pct) as f64 * rate } else { last.pct as f64 * rate };
        if charging {
            let mut seconds = 0;
            let mut delta = 0;
            for pair in self.points[start..].windows(2) {
                if pair[0].pct >= 80 && pair[1].pct > pair[0].pct {
                    seconds += pair[1].time-pair[0].time;
                    delta += pair[1].pct-pair[0].pct;
                }
            }
            let high = if delta >= 2 && seconds >= 900 {
                (seconds as f64 / delta as f64).clamp(rate, rate*3.0)
            } else { rate*1.5 };
            remaining = (80-last.pct).max(0) as f64 * rate + (100-last.pct.max(80)) as f64 * high;
        }
        let screen = |name: &str| {
            let (mut seconds, mut delta) = (0u64, 0i64);
            for pair in self.points[start..].windows(2) {
                if pair[0].screen == name && pair[1].screen == name {
                    seconds += pair[1].time-pair[0].time;
                    delta += (pair[1].pct-pair[0].pct).abs();
                }
            }
            let remaining = (if charging {100-last.pct} else {last.pct}) as f64;
            if seconds >= 300 && delta >= 2 {
                return (format!("{:.0}", remaining * seconds as f64 / delta as f64), "Current session");
            }
            // Pool only continuous, same-status historical intervals in the
            // requested screen state. Ignore transitions and reversed levels.
            let (mut past_seconds, mut past_delta) = (0u64, 0i64);
            for pair in self.points[..=start].windows(2) {
                let (a,b)=(&pair[0],&pair[1]);
                let change=if charging { b.pct-a.pct } else { a.pct-b.pct };
                if a.status == last.status && b.status == last.status
                    && a.screen == name && b.screen == name && b.time-a.time <= 180
                    && (0..=5).contains(&change) {
                    past_seconds += b.time-a.time;
                    past_delta += change;
                }
            }
            if past_seconds >= 300 && past_delta >= 2 {
                (format!("{:.0}", remaining * past_seconds as f64 / past_delta as f64), "Previous sessions")
            } else { ("null".into(), "Learning") }
        };
        let (on,on_source)=screen("On");
        let (off,off_source)=screen("Off");
        format!("{{\"state\":\"Ready\",\"confidence\":\"{confidence}\",\"source\":\"{source}\",\"charging\":{charging},\"remaining_seconds\":{remaining:.0},\"screen_on_seconds\":{on},\"screen_off_seconds\":{off},\"screen_on_source\":\"{on_source}\",\"screen_off_source\":\"{off_source}\",\"time\":{now},\"percent\":{},\"projected_percent\":{:.3}}}",
            last.pct,
            if charging { last.pct as f64 + (100-last.pct) as f64 * (remaining.min(21600.0)/remaining) }
            else { last.pct as f64 * (1.0-remaining.min(21600.0)/remaining) })
    }
}

fn last_status(charging: bool) -> &'static str {
    if charging { "Charging" } else { "Discharging" }
}

fn unavailable(state: &str) -> String {
    format!("{{\"state\":\"{state}\",\"remaining_seconds\":null,\"screen_on_seconds\":null,\"screen_off_seconds\":null}}")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn forecast_requires_continuous_samples() {
        let mut f = Forecasts::default();
        f.record(1000, Some(80), "Discharging", "On");
        f.record(1900, Some(77), "Discharging", "On");
        assert!(f.json(1900).contains("Learning"));
    }
    #[test]
    fn forecast_from_recorded_history() {
        let mut f = Forecasts::default();
        for i in 0..=60 { f.record(1000+i*15, Some(80-(i/20) as i64), "Discharging", "On"); }
        let json = f.json(1900);
        assert!(json.contains("Ready"));
        let timestamp = json.split_once("\"time\":").unwrap().1.split(',').next().unwrap();
        assert_eq!(timestamp.parse::<u64>().unwrap(), 1900);
        assert!(f.json(2200).contains("Unavailable"));
    }
    #[test]
    fn early_forecast_uses_previous_session() {
        let mut f=Forecasts::default();
        for i in 0..=60 { f.record(1000+i*15,Some(40+(i/10) as i64),"Charging","On"); }
        f.record(1915,Some(46),"Discharging","On");
        f.record(1930,Some(45),"Charging","On");
        let json=f.json(1930);
        assert!(json.contains("Previous sessions"));
        assert!(json.contains("Low"));
    }
    #[test]
    fn screen_forecast_uses_matching_history() {
        let mut f=Forecasts::default();
        for i in 0..=60 { f.record(1000+i*15,Some(80-(i/20) as i64),"Discharging","Off"); }
        f.record(1915,Some(77),"Charging","On");
        f.record(1930,Some(77),"Discharging","On");
        let json=f.json(1930);
        assert!(json.contains("\"screen_off_source\":\"Previous sessions\""));
        assert!(json.contains("\"screen_on_seconds\":null"));
    }
}
