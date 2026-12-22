use crate::rssi::{is_valid_rssi, RSSIWindow};
use serde::{Deserialize, Serialize};

/// The three observable presence states of the monitored device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Presence {
    Unknown,
    Near,
    Away,
}

impl Presence {
    pub fn as_str(self) -> &'static str {
        match self {
            Presence::Unknown => "unknown",
            Presence::Near => "near",
            Presence::Away => "away",
        }
    }

    pub fn display_zh(self) -> &'static str {
        match self {
            Presence::Unknown => "未知",
            Presence::Near => "在场",
            Presence::Away => "已离开",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AwayReason {
    Rssi,
    Timeout,
    BluetoothOff,
}

impl AwayReason {
    pub fn as_str(self) -> &'static str {
        match self {
            AwayReason::Rssi => "rssi",
            AwayReason::Timeout => "timeout",
            AwayReason::BluetoothOff => "bluetoothOff",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProximityEvent {
    BecameNear {
        smoothed_rssi: i32,
        is_reacquisition: bool,
    },
    BecameAway {
        reason: AwayReason,
        smoothed_rssi: Option<i32>,
    },
}

/// Tunables for the proximity state machine.
/// Field names use camelCase in JSON to stay compatible with `nearkey.settings.v1`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProximityConfig {
    pub unlock_rssi: i32,
    pub lock_rssi: i32,
    pub lock_delay: f64,
    pub no_signal_timeout: f64,
    pub smoothing_window: usize,
    pub minimum_unlock_samples: usize,
}

impl Default for ProximityConfig {
    fn default() -> Self {
        Self {
            unlock_rssi: -60,
            lock_rssi: -80,
            lock_delay: 5.0,
            no_signal_timeout: 30.0,
            smoothing_window: 5,
            minimum_unlock_samples: 4,
        }
    }
}

impl ProximityConfig {
    pub fn validation_issues(&self) -> Vec<&'static str> {
        let mut issues = Vec::new();
        if !is_valid_rssi(self.unlock_rssi) {
            issues.push("unlockRSSI 必须在 -1…-126 dBm 之间");
        }
        if !is_valid_rssi(self.lock_rssi) {
            issues.push("lockRSSI 必须在 -1…-126 dBm 之间");
        }
        if self.lock_rssi >= self.unlock_rssi {
            issues.push("lockRSSI 必须低于（更负于）unlockRSSI");
        }
        if self.lock_delay < 0.0 {
            issues.push("lockDelay 不能为负");
        }
        if self.no_signal_timeout <= 0.0 {
            issues.push("noSignalTimeout 必须大于 0");
        }
        if self.smoothing_window < 1 {
            issues.push("smoothingWindow 至少为 1");
        }
        if self.minimum_unlock_samples < 1 {
            issues.push("minimumUnlockSamples 至少为 1");
        }
        if self.minimum_unlock_samples > self.smoothing_window {
            issues.push("minimumUnlockSamples 不能超过 smoothingWindow");
        }
        issues
    }

    pub fn is_valid(&self) -> bool {
        self.validation_issues().is_empty()
    }
}

/// A deterministic, clock-injected proximity state machine.
#[derive(Debug, Clone, PartialEq)]
pub struct ProximityEngine {
    config: ProximityConfig,
    state: Presence,
    window: RSSIWindow,
    smoothed_rssi: Option<i32>,
    last_sample_at: Option<f64>,
    strong_samples: usize,
    weak_since: Option<f64>,
}

impl Default for ProximityEngine {
    fn default() -> Self {
        Self::new(ProximityConfig::default())
    }
}

impl ProximityEngine {
    pub fn new(config: ProximityConfig) -> Self {
        let window = RSSIWindow::new(config.smoothing_window);
        Self {
            config,
            state: Presence::Unknown,
            window,
            smoothed_rssi: None,
            last_sample_at: None,
            strong_samples: 0,
            weak_since: None,
        }
    }

    pub fn config(&self) -> &ProximityConfig {
        &self.config
    }

    pub fn state(&self) -> Presence {
        self.state
    }

    pub fn smoothed_rssi(&self) -> Option<i32> {
        self.smoothed_rssi
    }

    pub fn last_sample_at(&self) -> Option<f64> {
        self.last_sample_at
    }

    /// Replace the configuration. Presence and `last_sample_at` are preserved
    /// so a live `near` state can still time out if the device vanishes right
    /// after a settings change.
    pub fn update_config(&mut self, new_config: ProximityConfig) {
        self.window = RSSIWindow::new(new_config.smoothing_window);
        self.config = new_config;
        self.smoothed_rssi = None;
        self.strong_samples = 0;
        self.weak_since = None;
    }

    /// Feed one raw RSSI reading. Returns events caused by this reading.
    pub fn ingest(&mut self, rssi: i32, time: f64) -> Vec<ProximityEvent> {
        if !is_valid_rssi(rssi) {
            return Vec::new();
        }
        self.last_sample_at = Some(time);
        self.smoothed_rssi = self.window.add(rssi);
        let Some(smoothed) = self.smoothed_rssi else {
            return Vec::new();
        };

        match self.state {
            Presence::Near => {
                if smoothed <= self.config.lock_rssi {
                    let start = *self.weak_since.get_or_insert(time);
                    if time - start >= self.config.lock_delay {
                        self.state = Presence::Away;
                        self.weak_since = None;
                        self.strong_samples = 0;
                        return vec![ProximityEvent::BecameAway {
                            reason: AwayReason::Rssi,
                            smoothed_rssi: Some(smoothed),
                        }];
                    }
                } else {
                    self.weak_since = None;
                }
                Vec::new()
            }
            Presence::Unknown | Presence::Away => {
                if smoothed >= self.config.unlock_rssi {
                    self.strong_samples += 1;
                    if self.strong_samples >= self.config.minimum_unlock_samples {
                        let was_away = self.state == Presence::Away;
                        self.state = Presence::Near;
                        self.weak_since = None;
                        self.strong_samples = 0;
                        return vec![ProximityEvent::BecameNear {
                            smoothed_rssi: smoothed,
                            is_reacquisition: was_away,
                        }];
                    }
                } else {
                    self.strong_samples = 0;
                }
                Vec::new()
            }
        }
    }

    /// Call periodically (e.g. every second). Fires lock delay / no-signal timeout.
    pub fn tick(&mut self, time: f64) -> Vec<ProximityEvent> {
        if self.state == Presence::Near {
            if let Some(weak) = self.weak_since {
                if time - weak >= self.config.lock_delay {
                    self.state = Presence::Away;
                    self.weak_since = None;
                    self.strong_samples = 0;
                    return vec![ProximityEvent::BecameAway {
                        reason: AwayReason::Rssi,
                        smoothed_rssi: self.smoothed_rssi,
                    }];
                }
            }
        }
        let Some(last) = self.last_sample_at else {
            return Vec::new();
        };
        if self.state != Presence::Away && time - last >= self.config.no_signal_timeout {
            self.state = Presence::Away;
            self.weak_since = None;
            self.strong_samples = 0;
            return vec![ProximityEvent::BecameAway {
                reason: AwayReason::Timeout,
                smoothed_rssi: None,
            }];
        }
        Vec::new()
    }

    /// Bluetooth turned off / became unavailable.
    pub fn bluetooth_unavailable(&mut self) -> Vec<ProximityEvent> {
        let was_near = self.state == Presence::Near;
        self.window.reset();
        self.smoothed_rssi = None;
        self.last_sample_at = None;
        self.strong_samples = 0;
        self.weak_since = None;
        self.state = Presence::Away;
        if was_near {
            vec![ProximityEvent::BecameAway {
                reason: AwayReason::BluetoothOff,
                smoothed_rssi: None,
            }]
        } else {
            Vec::new()
        }
    }

    /// Bluetooth came back. Scanning can resume; state stays where it is.
    pub fn bluetooth_available(&mut self) {
        self.window.reset();
        self.smoothed_rssi = None;
        self.last_sample_at = None;
        self.strong_samples = 0;
        self.weak_since = None;
    }

    pub fn reset(&mut self) {
        self.state = Presence::Unknown;
        self.window.reset();
        self.smoothed_rssi = None;
        self.last_sample_at = None;
        self.strong_samples = 0;
        self.weak_since = None;
    }

    pub fn select_new_device(&mut self) {
        self.reset();
    }
}

/// Starting points for common desk setups.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DistancePreset {
    Near,
    Standard,
    Far,
}

impl DistancePreset {
    pub const ALL: [DistancePreset; 3] = [
        DistancePreset::Near,
        DistancePreset::Standard,
        DistancePreset::Far,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            DistancePreset::Near => "near",
            DistancePreset::Standard => "standard",
            DistancePreset::Far => "far",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            DistancePreset::Near => "近 · 约 1 米",
            DistancePreset::Standard => "中 · 约 3 米（默认）",
            DistancePreset::Far => "远 · 约 5 米",
        }
    }

    pub fn unlock_rssi(self) -> i32 {
        match self {
            DistancePreset::Near => -52,
            DistancePreset::Standard => -60,
            DistancePreset::Far => -68,
        }
    }

    pub fn lock_rssi(self) -> i32 {
        match self {
            DistancePreset::Near => -68,
            DistancePreset::Standard => -80,
            DistancePreset::Far => -85,
        }
    }

    pub fn apply(self, config: &mut ProximityConfig) {
        config.unlock_rssi = self.unlock_rssi();
        config.lock_rssi = self.lock_rssi();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_spike_does_not_become_near() {
        let mut engine = ProximityEngine::default();
        assert!(engine.ingest(-50, 0.0).is_empty());
        assert_eq!(engine.state(), Presence::Unknown);
    }

    #[test]
    fn consecutive_strong_samples_become_near_without_reacquisition() {
        let mut engine = ProximityEngine::default();
        for t in 0..3 {
            assert!(engine.ingest(-55, t as f64).is_empty());
        }
        let events = engine.ingest(-55, 3.0);
        assert_eq!(
            events,
            vec![ProximityEvent::BecameNear {
                smoothed_rssi: -55,
                is_reacquisition: false,
            }]
        );
        assert_eq!(engine.state(), Presence::Near);
    }

    #[test]
    fn threshold_boundary_exact() {
        let mut engine = ProximityEngine::new(ProximityConfig {
            unlock_rssi: -60,
            lock_rssi: -80,
            lock_delay: 5.0,
            no_signal_timeout: 30.0,
            smoothing_window: 2,
            minimum_unlock_samples: 2,
        });
        assert!(engine.ingest(-60, 0.0).is_empty());
        let events = engine.ingest(-60, 1.0);
        assert_eq!(
            events,
            vec![ProximityEvent::BecameNear {
                smoothed_rssi: -60,
                is_reacquisition: false
            }]
        );
    }

    #[test]
    fn lock_delay_and_bounce_cancellation() {
        let mut engine = ProximityEngine::new(ProximityConfig {
            unlock_rssi: -60,
            lock_rssi: -80,
            lock_delay: 5.0,
            no_signal_timeout: 30.0,
            smoothing_window: 1,
            minimum_unlock_samples: 1,
        });
        engine.ingest(-50, 0.0);
        assert_eq!(engine.state(), Presence::Near);

        assert!(engine.ingest(-85, 1.0).is_empty());
        assert!(engine.ingest(-85, 4.0).is_empty());
        // Bounce back above lock threshold cancels timer
        assert!(engine.ingest(-75, 5.0).is_empty());
        assert!(engine.tick(10.0).is_empty());
        assert_eq!(engine.state(), Presence::Near);

        // Now stay weak for full delay
        assert!(engine.ingest(-85, 11.0).is_empty());
        let events = engine.ingest(-85, 16.0);
        assert_eq!(
            events,
            vec![ProximityEvent::BecameAway {
                reason: AwayReason::Rssi,
                smoothed_rssi: Some(-85),
            }]
        );
    }

    #[test]
    fn tick_completes_lock_delay() {
        let mut engine = ProximityEngine::new(ProximityConfig {
            smoothing_window: 1,
            minimum_unlock_samples: 1,
            lock_delay: 5.0,
            ..Default::default()
        });
        engine.ingest(-50, 0.0);
        assert!(engine.ingest(-90, 1.0).is_empty());
        assert!(engine.tick(5.9).is_empty());
        let events = engine.tick(6.0);
        assert_eq!(
            events,
            vec![ProximityEvent::BecameAway {
                reason: AwayReason::Rssi,
                smoothed_rssi: Some(-90),
            }]
        );
    }

    #[test]
    fn no_signal_timeout_fires() {
        let mut engine = ProximityEngine::new(ProximityConfig {
            smoothing_window: 1,
            minimum_unlock_samples: 1,
            no_signal_timeout: 30.0,
            ..Default::default()
        });
        engine.ingest(-55, 10.0);
        assert!(engine.tick(39.0).is_empty());
        assert_eq!(
            engine.tick(40.0),
            vec![ProximityEvent::BecameAway {
                reason: AwayReason::Timeout,
                smoothed_rssi: None,
            }]
        );
    }

    #[test]
    fn reacquisition_flag_set_after_away() {
        let mut engine = ProximityEngine::new(ProximityConfig {
            smoothing_window: 1,
            minimum_unlock_samples: 1,
            lock_delay: 0.0,
            ..Default::default()
        });
        let first = engine.ingest(-55, 0.0);
        assert_eq!(
            first,
            vec![ProximityEvent::BecameNear {
                smoothed_rssi: -55,
                is_reacquisition: false
            }]
        );
        engine.ingest(-90, 1.0);
        let second = engine.ingest(-55, 2.0);
        assert_eq!(
            second,
            vec![ProximityEvent::BecameNear {
                smoothed_rssi: -55,
                is_reacquisition: true
            }]
        );
    }

    #[test]
    fn invalid_samples_ignored() {
        let mut engine = ProximityEngine::default();
        assert!(engine.ingest(127, 0.0).is_empty());
        assert!(engine.ingest(0, 1.0).is_empty());
        assert_eq!(engine.last_sample_at(), None);
        assert_eq!(engine.smoothed_rssi(), None);
    }

    #[test]
    fn bluetooth_unavailable_reports_only_from_near() {
        let mut engine = ProximityEngine::new(ProximityConfig {
            smoothing_window: 1,
            minimum_unlock_samples: 1,
            ..Default::default()
        });
        assert!(engine.bluetooth_unavailable().is_empty());
        assert_eq!(engine.state(), Presence::Away);

        engine.ingest(-55, 1.0);
        assert_eq!(engine.state(), Presence::Near);
        assert_eq!(
            engine.bluetooth_unavailable(),
            vec![ProximityEvent::BecameAway {
                reason: AwayReason::BluetoothOff,
                smoothed_rssi: None,
            }]
        );
    }

    #[test]
    fn update_config_does_not_stop_no_signal_timeout() {
        let mut engine = ProximityEngine::new(ProximityConfig {
            smoothing_window: 1,
            minimum_unlock_samples: 1,
            no_signal_timeout: 30.0,
            ..Default::default()
        });
        engine.ingest(-55, 10.0);
        assert_eq!(engine.state(), Presence::Near);

        let mut updated = engine.config().clone();
        DistancePreset::Near.apply(&mut updated);
        engine.update_config(updated);

        assert_eq!(engine.last_sample_at(), Some(10.0));
        assert_eq!(
            engine.tick(40.0),
            vec![ProximityEvent::BecameAway {
                reason: AwayReason::Timeout,
                smoothed_rssi: None,
            }]
        );
    }

    #[test]
    fn config_validation_rejects_inverted_thresholds() {
        let cfg = ProximityConfig {
            unlock_rssi: -80,
            lock_rssi: -60,
            ..Default::default()
        };
        assert!(!cfg.is_valid());
        assert!(ProximityConfig::default().is_valid());
    }

    #[test]
    fn presets_produce_valid_configs() {
        for preset in DistancePreset::ALL {
            let mut cfg = ProximityConfig::default();
            preset.apply(&mut cfg);
            assert!(cfg.is_valid(), "preset {} should be valid", preset.as_str());
        }
    }
}
