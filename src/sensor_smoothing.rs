use std::collections::VecDeque;

// Prefer the kernel's phase. Infer taper only from a sustained high-level
// decline in battery current; voltage alone cannot establish a charge phase.
#[derive(Default)]
pub struct PhaseTrend { currents: VecDeque<f64> }
impl PhaseTrend {
    pub fn update(&mut self, charging: bool, kernel_phase: &str, pct: Option<i64>, current: Option<i64>) -> (&'static str, &'static str) {
        if !charging { self.currents.clear(); return ("None","Status"); }
        if kernel_phase != "Unknown" && kernel_phase != "None" {
            self.currents.clear();
            return (match kernel_phase { "Fast"=>"Fast", "Trickle"=>"Trickle", "Taper"=>"Taper", "Normal"=>"Normal", _=>"Unknown" }, "Kernel");
        }
        let Some(i) = current.filter(|i| (-20_000_000..=20_000_000).contains(i) && *i != 0) else {
            self.currents.clear(); return ("Unknown","Unavailable");
        };
        if !pct.map_or(false, |p| p >= 80 && p <= 100) {
            self.currents.clear(); return ("Unknown","Unavailable");
        }
        self.currents.push_back(i.abs() as f64);
        if self.currents.len()>120 { self.currents.pop_front(); }
        if self.currents.len()<120 { return ("Unknown","Learning"); }
        let early=self.currents.iter().take(30).sum::<f64>()/30.0;
        let late=self.currents.iter().rev().take(30).sum::<f64>()/30.0;
        if late < early*0.8 { ("Taper","Estimated") } else { ("Unknown","Estimated") }
    }
}

#[derive(Default)]
pub struct Smoothing {
    samples: VecDeque<(f64, f64)>,
    charging: Option<bool>,
}

impl Smoothing {
    pub fn update(&mut self, current: Option<i64>, voltage: Option<i64>, charging: bool) -> (Option<f64>, Option<f64>) {
        if self.charging != Some(charging) {
            self.samples.clear();
            self.charging = Some(charging);
        }
        let valid = current.zip(voltage).filter(|(i,v)| (-20_000_000..=20_000_000).contains(i)
            && *i != 0 && (1_000_000..=6_000_000).contains(v));
        let Some((i,v)) = valid else { self.samples.clear(); return (None,None) };
        let amps = i.abs() as f64;
        self.samples.push_back((amps, amps * v as f64 / 1e12));
        if self.samples.len() > 10 { self.samples.pop_front(); }
        let n = self.samples.len() as f64;
        (Some(self.samples.iter().map(|s| s.0).sum::<f64>()/n),
         Some(self.samples.iter().map(|s| s.1).sum::<f64>()/n))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resets_on_mode_change_and_invalid_reading() {
        let mut s = Smoothing::default();
        s.update(Some(-1_000_000),Some(4_000_000),false);
        assert_eq!(s.update(Some(-3_000_000),Some(4_000_000),false).1,Some(8.0));
        assert_eq!(s.update(Some(2_000_000),Some(4_000_000),true).1,Some(8.0));
        assert_eq!(s.update(None,None,true),(None,None));
    }
}

#[derive(Default)]
pub struct Efficiency { samples: VecDeque<f64> }
impl Efficiency {
    pub fn update(&mut self, charging: bool, current: Option<i64>, voltage: Option<i64>, usb_watts: Option<f64>) -> Option<f64> {
        let value = current.zip(voltage).zip(usb_watts).and_then(|((i,v),usb)| {
            if !charging || !(-20_000_000..=20_000_000).contains(&i)
                || !(1_000_000..=6_000_000).contains(&v) || usb <= 0.0 { return None; }
            let e = (i as f64 * v as f64).abs() / 1e12 / usb * 100.0;
            (e.is_finite() && (0.0..=100.0).contains(&e)).then_some(e)
        });
        let Some(value) = value else { self.samples.clear(); return None };
        self.samples.push_back(value);
        if self.samples.len() > 10 { self.samples.pop_front(); }
        Some(self.samples.iter().sum::<f64>() / self.samples.len() as f64)
    }
}
