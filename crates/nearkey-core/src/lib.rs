pub mod proximity;
pub mod rssi;
pub mod screen_lock;

pub use proximity::{
    AwayReason, DistancePreset, Presence, ProximityConfig, ProximityEngine, ProximityEvent,
};
pub use rssi::{is_valid_rssi, DistanceEstimate, RSSIWindow};
pub use screen_lock::{ScreenLockEvaluator, SessionSnapshot};
