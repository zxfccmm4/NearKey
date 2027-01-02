//! Persisted settings (`UserDefaults` JSON) and shared in-memory app state.

use nearkey_core::{Presence, ProximityConfig};
use objc2_foundation::{NSData, NSString, NSUserDefaults};
use serde::{Deserialize, Serialize};
use std::time::Instant;

const SETTINGS_KEY: &str = "nearkey.settings.v1";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveredDevice {
    pub id: String,
    pub name: String,
    pub rssi: i32,
    pub last_seen: Instant,
    pub is_named: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredSettings {
    #[serde(default)]
    pub selected_device_id: Option<String>,
    #[serde(default)]
    pub selected_device_name: Option<String>,
    #[serde(default)]
    pub proximity: ProximityConfig,
    /// Off by default: auto-unlock is the security-sensitive half.
    #[serde(default)]
    pub auto_unlock_enabled: bool,
    #[serde(default = "default_true")]
    pub wake_on_proximity: bool,
    #[serde(default)]
    pub onboarding_completed: bool,
    /// Opt-in for macOS 27's Platform SSO lock screen (off by default).
    #[serde(default)]
    pub allow_platform_sso: bool,
    /// Persistent counter of total screen locks triggered (auto or manual).
    #[serde(default)]
    pub lock_count: u64,
    /// Persistent counter of auto-locks triggered by proximity leaving.
    #[serde(default)]
    pub auto_lock_count: u64,
    /// Persistent counter of successful unlocks after approaching the Mac.
    #[serde(default)]
    pub proximity_unlock_count: u64,
    /// Automatically check GitHub Releases for newer versions on launch.
    #[serde(default = "default_true")]
    pub auto_check_updates: bool,
    /// Unix timestamp of the last completed update check.
    #[serde(default)]
    pub last_update_check_at: Option<i64>,
}

fn default_true() -> bool {
    true
}

impl Default for StoredSettings {
    fn default() -> Self {
        Self {
            selected_device_id: None,
            selected_device_name: None,
            proximity: ProximityConfig::default(),
            auto_unlock_enabled: false,
            wake_on_proximity: true,
            onboarding_completed: false,
            allow_platform_sso: false,
            lock_count: 0,
            auto_lock_count: 0,
            proximity_unlock_count: 0,
            auto_check_updates: true,
            last_update_check_at: None,
        }
    }
}

pub struct SettingsStore;

impl SettingsStore {
    pub fn load() -> StoredSettings {
        let defaults = NSUserDefaults::standardUserDefaults();
        let key = NSString::from_str(SETTINGS_KEY);
        let Some(data) = defaults.dataForKey(&key) else {
            return StoredSettings::default();
        };
        let bytes = unsafe { data.as_bytes_unchecked() };
        serde_json::from_slice(bytes).unwrap_or_default()
    }

    pub fn save(settings: &StoredSettings) {
        let Ok(bytes) = serde_json::to_vec(settings) else {
            return;
        };
        let defaults = NSUserDefaults::standardUserDefaults();
        let key = NSString::from_str(SETTINGS_KEY);
        let data = NSData::with_bytes(&bytes);
        unsafe {
            defaults.setObject_forKey(Some(&data), &key);
        }
    }
}

#[derive(Debug, Clone)]
pub struct AppModel {
    pub settings: StoredSettings,
    pub presence: Presence,
    pub smoothed_rssi: Option<i32>,
    pub raw_rssi: Option<i32>,
    pub last_event: String,
    pub last_unlock_result: String,
    pub monitor_state_text: String,
    pub is_paused: bool,
    pub discovered: Vec<DiscoveredDevice>,
    pub bluetooth_auth_raw: i64,
    pub accessibility_trusted: bool,
    pub post_event_access: bool,
    pub listen_event_access: bool,
    pub has_password: bool,
    pub launch_at_login: bool,
    pub launch_at_login_status_text: String,
    pub screen_lock_snapshot_text: String,
    pub update_state: crate::updater::UpdateState,
}

impl Default for AppModel {
    fn default() -> Self {
        Self {
            settings: StoredSettings::default(),
            presence: Presence::Unknown,
            smoothed_rssi: None,
            raw_rssi: None,
            last_event: "—".to_string(),
            last_unlock_result: "—".to_string(),
            monitor_state_text: "蓝牙状态未知".to_string(),
            is_paused: false,
            discovered: Vec::new(),
            bluetooth_auth_raw: 0,
            accessibility_trusted: false,
            post_event_access: false,
            listen_event_access: false,
            has_password: false,
            launch_at_login: false,
            launch_at_login_status_text: "未启用".to_string(),
            screen_lock_snapshot_text: "—".to_string(),
            update_state: crate::updater::UpdateState::Idle,
        }
    }
}

impl AppModel {
    pub fn selected_device_name(&self) -> &str {
        self.settings
            .selected_device_name
            .as_deref()
            .unwrap_or("未选择设备")
    }

    pub fn bluetooth_auth_text(&self) -> &'static str {
        match self.bluetooth_auth_raw {
            0 => "未决定",
            1 => "受限制",
            2 => "已拒绝",
            3 => "已允许",
            _ => "未知",
        }
    }

    pub fn is_bluetooth_allowed(&self) -> bool {
        self.bluetooth_auth_raw == 3
    }
}
