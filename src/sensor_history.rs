use std::collections::VecDeque;

#[derive(Clone)]
struct Reading { time: u64, battery: Option<f64>, usb: Option<f64> }

#[derive(Clone, Default)]
pub struct LiveHistory { readings: VecDeque<Reading> }

impl LiveHistory {
    pub fn record(&mut self, time: u64, current: Option<i64>, voltage: Option<i64>, _temp: Option<i64>,
        online: Option<bool>, usb: Option<f64>) {
        if self.readings.back().map_or(false, |r| time <= r.time) { return; }
        let battery = current.zip(voltage).filter(|(i,v)| (-20_000_000..=20_000_000).contains(i)
            && (1_000_000..=6_000_000).contains(v)).map(|(i,v)| (i as f64*v as f64).abs()/1e12);
        let usb = match online {
            Some(false) => Some(0.0),
            Some(true) => usb.filter(|v| v.is_finite() && *v >= 0.0 && *v <= 200.0),
            None => None,
        };
        self.readings.push_back(Reading { time, battery, usb });
        while self.readings.front().map_or(false, |r| time.saturating_sub(r.time)>120) {
            self.readings.pop_front();
        }
    }
    pub fn json(&self, now: u64) -> String {
        let n = |v: Option<f64>| v.map_or_else(|| "null".into(), |x| format!("{x:.3}"));
        let rows: Vec<_> = self.readings.iter().filter(|r| r.time <= now && now-r.time < 60)
            .map(|r| format!("{{\"time\":{},\"battery\":{},\"usb\":{}}}",r.time,n(r.battery),n(r.usb))).collect();
        format!("[{}]",rows.join(","))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_history_preserves_missing_usb() {
        let mut h=LiveHistory::default();
        h.record(100,Some(-1_000_000),Some(4_000_000),None,None,None);
        h.record(101,None,None,None,Some(false),None);
        assert!(h.json(101).contains("\"battery\":4.000,\"usb\":null"));
        assert!(h.json(101).contains("\"usb\":0.000"));
        assert_eq!(h.json(200),"[]");
    }
}
