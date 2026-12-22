//! Validation and smoothing of BLE Received Signal Strength Indicator samples.

/// CoreBluetooth reports 127 (and sometimes 0) when a reading is unavailable.
/// A legitimate RSSI is a small negative dBm value.
pub fn is_valid_rssi(value: i32) -> bool {
    value < 0 && value > -127
}

/// A fixed-size rolling window of RSSI samples.
///
/// The average — not a single raw reading — is what the proximity state machine
/// consumes. A single reflection or an advertisement burst must never be able
/// to flip presence (see BLEUnlock PR #183).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RSSIWindow {
    capacity: usize,
    samples: Vec<i32>,
    running_total: i64,
}

impl Default for RSSIWindow {
    fn default() -> Self {
        Self::new(5)
    }
}

impl RSSIWindow {
    pub fn new(capacity: usize) -> Self {
        let cap = capacity.max(1);
        Self {
            capacity: cap,
            samples: Vec::with_capacity(cap),
            running_total: 0,
        }
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    pub fn len(&self) -> usize {
        self.samples.len()
    }

    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }

    pub fn is_full(&self) -> bool {
        self.samples.len() >= self.capacity
    }

    /// Mean of the retained samples, or `None` when the window is empty.
    pub fn mean(&self) -> Option<f64> {
        if self.samples.is_empty() {
            return None;
        }
        Some(self.running_total as f64 / self.samples.len() as f64)
    }

    /// Mean rounded to the nearest integer dBm value used for decisions.
    pub fn rounded_mean(&self) -> Option<i32> {
        self.mean().map(|m| m.round() as i32)
    }

    /// Adds one sample. Invalid readings (e.g. CoreBluetooth's 127 sentinel)
    /// are ignored and do not enter the window. Returns the new rounded mean.
    pub fn add(&mut self, raw: i32) -> Option<i32> {
        if !is_valid_rssi(raw) {
            return self.rounded_mean();
        }
        self.samples.push(raw);
        self.running_total += i64::from(raw);
        if self.samples.len() > self.capacity {
            let removed = self.samples.remove(0);
            self.running_total -= i64::from(removed);
        }
        self.rounded_mean()
    }

    pub fn reset(&mut self) {
        self.samples.clear();
        self.running_total = 0;
    }
}

/// Rough, display-only distance estimate from RSSI.
///
/// This is deliberately NOT used for lock/unlock decisions: a body, a desk and
/// walls all move the reading by more than a floor's worth of distance. It is
/// only shown in the UI as an order-of-magnitude hint.
pub struct DistanceEstimate;

impl DistanceEstimate {
    pub fn meters(rssi: i32) -> Option<f64> {
        Self::meters_with_params(rssi, -59, 2.0)
    }

    pub fn meters_with_params(
        rssi: i32,
        tx_power_at_one_meter: i32,
        path_loss_exponent: f64,
    ) -> Option<f64> {
        if !is_valid_rssi(rssi) || path_loss_exponent <= 0.0 {
            return None;
        }
        let exp = (tx_power_at_one_meter - rssi) as f64 / (10.0 * path_loss_exponent);
        Some(10.0_f64.powf(exp))
    }

    pub fn describe(rssi: i32) -> String {
        let Some(meters) = Self::meters(rssi) else {
            return "—".to_string();
        };
        if meters < 1.0 {
            "<1 m".to_string()
        } else if meters > 20.0 {
            ">20 m".to_string()
        } else {
            format!("≈{meters:.1} m")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rolling_average_and_eviction() {
        let mut w = RSSIWindow::new(3);
        assert_eq!(w.mean(), None);
        assert_eq!(w.add(-60), Some(-60));
        assert_eq!(w.add(-70), Some(-65));
        assert_eq!(w.add(-80), Some(-70));
        assert!(w.is_full());
        // Evicts -60 -> window is [-70, -80, -60]
        assert_eq!(w.add(-60), Some(-70));
        assert_eq!(w.len(), 3);
    }

    #[test]
    fn invalid_values_ignored() {
        let mut w = RSSIWindow::new(5);
        assert_eq!(w.add(127), None);
        assert_eq!(w.add(0), None);
        assert_eq!(w.add(-127), None);
        assert_eq!(w.add(-65), Some(-65));
        assert_eq!(w.add(127), Some(-65));
        assert_eq!(w.len(), 1);
    }

    #[test]
    fn reset_clears_window() {
        let mut w = RSSIWindow::new(3);
        w.add(-60);
        w.add(-62);
        w.reset();
        assert!(w.is_empty());
        assert_eq!(w.mean(), None);
    }

    #[test]
    fn distance_estimate_ranges() {
        assert_eq!(DistanceEstimate::describe(127), "—");
        assert_eq!(DistanceEstimate::describe(-50), "<1 m");
        assert_eq!(DistanceEstimate::describe(-59), "≈1.0 m");
        assert_eq!(DistanceEstimate::describe(-100), ">20 m");
    }

    #[test]
    fn rounding_nearest_integer() {
        let mut w = RSSIWindow::new(2);
        w.add(-60);
        assert_eq!(w.add(-61), Some(-61)); // -60.5 rounds away from zero
    }
}
