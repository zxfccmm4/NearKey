//! Single main-thread coordinator owning settings, BLE monitor, proximity
//! engine, unlock controller, menu bar, and native AppKit windows.

use crate::ble_monitor::{BLECallbackSink, BLEMonitor};
use crate::keychain::KeychainStore;
use crate::log;
use crate::login_item;
use crate::onboarding_window::OnboardingWindow;
use crate::permissions;
use crate::screen_lock;
use crate::settings::{AppModel, DiscoveredDevice, SettingsStore};
use crate::settings_window::SettingsWindow;
use crate::status_menu::StatusMenuController;
use crate::system_actions;
use crate::unlock_controller::{run_on_main_async, UnlockController, UnlockResult};
use crate::updater::{self, UpdateInfo, UpdateState};
use nearkey_core::{AwayReason, DistancePreset, Presence, ProximityConfig, ProximityEngine, ProximityEvent};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{define_class, msg_send, sel, MainThreadOnly};
use objc2_app_kit::{NSApplication, NSWorkspace};
use objc2_foundation::{
    MainThreadMarker, NSDistributedNotificationCenter, NSNotification, NSNotificationCenter,
    NSObject, NSObjectProtocol, NSString, NSTimer,
};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

thread_local! {
    static COORDINATOR: RefCell<Option<Coordinator>> = const { RefCell::new(None) };
}

pub fn with_coordinator<R>(f: impl FnOnce(&mut Coordinator) -> R) -> Option<R> {
    COORDINATOR.with(|slot| match slot.try_borrow_mut() {
        Ok(mut borrow) => borrow.as_mut().map(f),
        Err(_) => {
            log::write("warn", "skipped re-entrant coordinator borrow");
            None
        }
    })
}

pub fn init_coordinator(mtm: MainThreadMarker) {
    let coord = Coordinator::new(mtm);
    coord.setup_callbacks();
    COORDINATOR.with(|slot| {
        *slot.borrow_mut() = Some(coord);
    });
    with_coordinator(Coordinator::start);
}

pub fn shutdown_coordinator() {
    let coord = COORDINATOR.with(|slot| match slot.try_borrow_mut() {
        Ok(mut borrow) => borrow.take(),
        Err(_) => {
            log::write("warn", "skipped re-entrant coordinator shutdown");
            None
        }
    });
    if let Some(mut c) = coord {
        c.shutdown();
    }
}

fn now_secs() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "NKTimerTarget"]
    struct NKTimerTarget;

    unsafe impl NSObjectProtocol for NKTimerTarget {}

    impl NKTimerTarget {
        #[unsafe(method(onTick:))]
        fn on_tick(&self, _timer: Option<&NSTimer>) {
            with_coordinator(Coordinator::tick);
        }

        #[unsafe(method(onDidWake:))]
        fn on_did_wake(&self, _note: Option<&NSNotification>) {
            with_coordinator(|c| {
                c.refresh_permissions();
                log::write("workspace", "did wake");
            });
        }

        #[unsafe(method(onWillSleep:))]
        fn on_will_sleep(&self, _note: Option<&NSNotification>) {
            log::write("workspace", "will sleep");
        }

        #[unsafe(method(onScreenLocked:))]
        fn on_screen_locked(&self, _note: Option<&NSNotification>) {
            log::write("screen", "screen did lock");
        }

        #[unsafe(method(onScreenUnlocked:))]
        fn on_screen_unlocked(&self, _note: Option<&NSNotification>) {
            with_coordinator(|c| {
                c.unlock_eligible = false;
                log::write("screen", "screen did unlock");
            });
        }
    }
);

impl NKTimerTarget {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = mtm.alloc::<Self>().set_ivars(());
        unsafe { msg_send![super(this), init] }
    }
}

pub struct Coordinator {
    mtm: MainThreadMarker,
    pub model: AppModel,
    engine: ProximityEngine,
    unlock_controller: Arc<UnlockController>,
    ble_sink: Rc<RefCell<BLECallbackSink>>,
    monitor: BLEMonitor,
    status_menu: StatusMenuController,
    settings_window: Option<SettingsWindow>,
    onboarding_window: Option<OnboardingWindow>,
    timer_target: Retained<NKTimerTarget>,
    tick_timer: Option<Retained<NSTimer>>,
    workspace_observers: Vec<Retained<ProtocolObject<dyn NSObjectProtocol>>>,
    distributed_observers: Vec<Retained<ProtocolObject<dyn NSObjectProtocol>>>,
    unlock_eligible: bool,
    tick_count: u64,
    prompted_update_tag: Option<String>,
    update_check_scheduled: bool,
}

impl Coordinator {
    fn new(mtm: MainThreadMarker) -> Self {
        let settings = SettingsStore::load();
        let engine = ProximityEngine::new(settings.proximity.clone());
        let mut model = AppModel::default();
        model.settings = settings;

        let ble_sink = Rc::new(RefCell::new(BLECallbackSink::default()));
        let monitor = BLEMonitor::new(mtm, Rc::clone(&ble_sink));
        let status_menu = StatusMenuController::new(mtm);
        let timer_target = NKTimerTarget::new(mtm);

        Self {
            mtm,
            model,
            engine,
            unlock_controller: Arc::new(UnlockController::new()),
            ble_sink,
            monitor,
            status_menu,
            settings_window: None,
            onboarding_window: None,
            timer_target,
            tick_timer: None,
            workspace_observers: Vec::new(),
            distributed_observers: Vec::new(),
            unlock_eligible: false,
            tick_count: 0,
            prompted_update_tag: None,
            update_check_scheduled: false,
        }
    }

    fn setup_callbacks(&self) {
        let mut sink = self.ble_sink.borrow_mut();
        sink.on_state_change = Some(Box::new(|state| {
            with_coordinator(|c| c.handle_ble_state(state));
        }));
        sink.on_devices_update = Some(Box::new(|devices| {
            with_coordinator(|c| {
                c.model.discovered = devices;
                c.refresh_ui();
            });
        }));
        sink.on_rssi = Some(Box::new(|id, rssi| {
            with_coordinator(|c| c.handle_rssi(id, rssi));
        }));
    }

    fn start(&mut self) {
        // 1-second timer for lock delay, no-signal timeout, permission snapshot.
        let timer = unsafe {
            NSTimer::scheduledTimerWithTimeInterval_target_selector_userInfo_repeats(
                1.0,
                &self.timer_target,
                sel!(onTick:),
                None,
                true,
            )
        };
        self.tick_timer = Some(timer);

        // Register observers on their exact owning centers so shutdown removes cleanly.
        let ws_nc: Retained<NSNotificationCenter> =
            NSWorkspace::sharedWorkspace().notificationCenter();
        unsafe {
            let wake = NSString::from_str("NSWorkspaceDidWakeNotification");
            let sleep = NSString::from_str("NSWorkspaceWillSleepNotification");
            ws_nc.addObserver_selector_name_object(
                &self.timer_target,
                sel!(onDidWake:),
                Some(&wake),
                None,
            );
            ws_nc.addObserver_selector_name_object(
                &self.timer_target,
                sel!(onWillSleep:),
                Some(&sleep),
                None,
            );
        }

        let dnc: Retained<NSDistributedNotificationCenter> =
            NSDistributedNotificationCenter::defaultCenter();
        unsafe {
            let locked = NSString::from_str("com.apple.screenIsLocked");
            let unlocked = NSString::from_str("com.apple.screenIsUnlocked");
            dnc.addObserver_selector_name_object(
                &self.timer_target,
                sel!(onScreenLocked:),
                Some(&locked),
                None,
            );
            dnc.addObserver_selector_name_object(
                &self.timer_target,
                sel!(onScreenUnlocked:),
                Some(&unlocked),
                None,
            );
        }

        self.refresh_permissions();
        if self.model.settings.selected_device_id.is_some() {
            self.monitor.start_scanning();
        }
        self.refresh_ui();
        log::write(
            "app",
            &format!(
                "NearKey (Rust/objc2) started; device={} locks={} (auto={}) proximityUnlocks={}",
                self.model.selected_device_name(),
                self.model.settings.lock_count,
                self.model.settings.auto_lock_count,
                self.model.settings.proximity_unlock_count
            ),
        );

        if std::env::args().any(|a| a == "--settings") {
            log::write("ui", "scheduling show_settings from --settings flag");
            run_on_main_async(|| {
                with_coordinator(Coordinator::show_settings);
            });
        } else if !self.model.settings.onboarding_completed {
            log::write("ui", "scheduling show_onboarding");
            run_on_main_async(|| {
                with_coordinator(Coordinator::show_onboarding);
            });
        }

        if self.model.settings.auto_check_updates {
            let last = self.model.settings.last_update_check_at.unwrap_or(0);
            if updater::now_unix_secs() - last >= updater::AUTO_CHECK_INTERVAL_SECS {
                self.update_check_scheduled = true;
            }
        }
    }

    fn shutdown(&mut self) {
        if let Some(timer) = self.tick_timer.take() {
            timer.invalidate();
        }
        self.monitor.stop_scanning();

        let ws_nc = NSWorkspace::sharedWorkspace().notificationCenter();
        let dnc = NSDistributedNotificationCenter::defaultCenter();
        unsafe {
            ws_nc.removeObserver(&self.timer_target);
            dnc.removeObserver(&self.timer_target);
        }
        self.workspace_observers.clear();
        self.distributed_observers.clear();
        log::write("app", "NearKey terminating");
    }

    fn tick(&mut self) {
        let now = now_secs();
        if !self.model.is_paused {
            let events = self.engine.tick(now);
            self.handle_events(events);
            self.model.presence = self.engine.state();
            self.model.smoothed_rssi = self.engine.smoothed_rssi();
        }
        self.model.screen_lock_snapshot_text = screen_lock::snapshot_on_main().text();
        self.refresh_permissions();

        self.tick_count += 1;
        if self.update_check_scheduled && self.tick_count == 5 {
            self.update_check_scheduled = false;
            self.check_for_updates(false);
        }
        if self.tick_count % 2 == 0 {
            if let Some(updated) = self.monitor.sweep_stale() {
                self.model.discovered = updated;
            }
        } else if let Some(updated) = self.monitor.take_devices_if_dirty() {
            self.model.discovered = updated;
        }
        if self.tick_count % 5 == 0 && self.model.settings.selected_device_id.is_some() {
            let age = self
                .engine
                .last_sample_at()
                .map(|t| format!("{:.1}", now - t))
                .unwrap_or_else(|| "nil".into());
            log::write(
                "state",
                &format!(
                    "presence={} smoothed={} lastSampleAge={age}",
                    self.engine.state().as_str(),
                    self.engine
                        .smoothed_rssi()
                        .map(|r| r.to_string())
                        .unwrap_or_else(|| "-".into())
                ),
            );
        }
        self.refresh_ui();
    }

    pub fn refresh_permissions(&mut self) {
        let prev = (
            self.model.bluetooth_auth_raw,
            self.model.accessibility_trusted,
            self.model.post_event_access,
            self.model.listen_event_access,
        );
        self.model.bluetooth_auth_raw = permissions::bluetooth_authorization_raw();
        self.model.accessibility_trusted = permissions::accessibility_trusted();
        self.model.post_event_access = permissions::post_event_access();
        self.model.listen_event_access = permissions::listen_event_access();
        let cur = (
            self.model.bluetooth_auth_raw,
            self.model.accessibility_trusted,
            self.model.post_event_access,
            self.model.listen_event_access,
        );
        if prev != cur && self.tick_count > 0 {
            log::write(
                "perm",
                &format!(
                    "changed bt={} ax={} postEvent={} inputMonitoring={}",
                    self.model.bluetooth_auth_text(),
                    self.model.accessibility_trusted,
                    self.model.post_event_access,
                    self.model.listen_event_access
                ),
            );
        } else if self.tick_count == 0 && prev != cur {
            log::write(
                "perm",
                &format!(
                    "bt={} ax={} postEvent={} inputMonitoring={}",
                    self.model.bluetooth_auth_text(),
                    self.model.accessibility_trusted,
                    self.model.post_event_access,
                    self.model.listen_event_access
                ),
            );
        }
        self.model.has_password = KeychainStore::has_password();
        let login_status = login_item::status();
        self.model.launch_at_login = login_status.is_enabled();
        self.model.launch_at_login_status_text = login_status.label().to_string();
    }

    pub fn refresh_ui(&self) {
        self.status_menu.refresh(self.mtm, &self.model, false);
        if let Some(ref win) = self.settings_window {
            if win.is_visible() {
                win.refresh(self.mtm, &self.model);
            }
        }
        if let Some(ref win) = self.onboarding_window {
            if win.is_visible() {
                win.refresh(self.mtm, &self.model);
            }
        }
    }

    pub fn refresh_status_menu_for_open(&self) {
        self.status_menu.refresh(self.mtm, &self.model, true);
    }

    pub fn refresh_settings_only(&self) {
        if let Some(ref win) = self.settings_window {
            if win.is_visible() {
                win.refresh(self.mtm, &self.model);
            }
        }
    }

    fn handle_ble_state(&mut self, state: i64) {
        match state {
            5 => {
                // PoweredOn
                self.model.monitor_state_text = "蓝牙已开启".into();
                self.engine.bluetooth_available();
                self.monitor.start_scanning();
            }
            4 => {
                // PoweredOff
                self.model.monitor_state_text = "蓝牙已关闭".into();
                let events = self.engine.bluetooth_unavailable();
                self.handle_events(events);
            }
            3 => {
                self.model.monitor_state_text = "蓝牙权限未授予".into();
            }
            other => {
                self.model.monitor_state_text = format!("蓝牙状态：{other}");
            }
        }
        self.model.bluetooth_auth_raw = permissions::bluetooth_authorization_raw();
        self.refresh_ui();
    }

    fn handle_rssi(&mut self, device_id: String, rssi: i32) {
        if self.model.is_paused {
            return;
        }
        if self.model.settings.selected_device_id.as_deref() != Some(device_id.as_str()) {
            return;
        }
        self.model.raw_rssi = Some(rssi);
        let prev_presence = self.model.presence;
        let events = self.engine.ingest(rssi, now_secs());
        self.model.presence = self.engine.state();
        self.model.smoothed_rssi = self.engine.smoothed_rssi();
        let had_events = !events.is_empty();
        self.handle_events(events);
        // Repaint immediately on presence transitions/events; let 1s tick repaint RSSI jitter.
        if had_events || self.model.presence != prev_presence {
            self.refresh_ui();
        }
    }

    fn handle_events(&mut self, events: Vec<ProximityEvent>) {
        for event in events {
            match event {
                ProximityEvent::BecameNear {
                    smoothed_rssi,
                    is_reacquisition,
                } => {
                    self.model.last_event = format!(
                        "靠近（{}）",
                        nearkey_core::DistanceEstimate::describe(smoothed_rssi)
                    );
                    log::write(
                        "presence",
                        &format!("became near rssi={smoothed_rssi} reacquisition={is_reacquisition}"),
                    );
                    if self.model.settings.wake_on_proximity {
                        system_actions::wake_display();
                    }
                    if is_reacquisition
                        && self.unlock_eligible
                        && self.model.settings.auto_unlock_enabled
                    {
                        self.attempt_unlock_now();
                    }
                }
                ProximityEvent::BecameAway {
                    reason,
                    smoothed_rssi,
                } => {
                    self.model.last_event = format!("离开（{}）", reason.as_str());
                    log::write(
                        "presence",
                        &format!(
                            "became away reason={} rssi={}",
                            reason.as_str(),
                            smoothed_rssi
                                .map(|r| r.to_string())
                                .unwrap_or_else(|| "-".into())
                        ),
                    );
                    if reason == AwayReason::BluetoothOff {
                        self.unlock_eligible = false;
                        continue;
                    }
                    let was_locked = screen_lock::authoritative_snapshot().0 == Some(true);
                    let mut did_lock = false;
                    if !was_locked {
                        let ok = system_actions::lock_screen();
                        if ok {
                            self.model.settings.lock_count += 1;
                            self.model.settings.auto_lock_count += 1;
                            SettingsStore::save(&self.model.settings);
                        }
                        log::write(
                            "stats",
                            &format!(
                                "auto_lock ok={ok} reason={} locks={} (auto={}) proximityUnlocks={}",
                                reason.as_str(),
                                self.model.settings.lock_count,
                                self.model.settings.auto_lock_count,
                                self.model.settings.proximity_unlock_count
                            ),
                        );
                        did_lock = ok;
                    }
                    self.unlock_eligible =
                        (reason == AwayReason::Rssi) && (was_locked || did_lock);
                }
            }
        }
        self.model.presence = self.engine.state();
    }

    fn attempt_unlock_now(&mut self) {
        if !self.model.settings.auto_unlock_enabled {
            return;
        }
        log::write("unlock", "attempt start");
        let allow_sso = self.model.settings.allow_platform_sso;
        let controller = Arc::clone(&self.unlock_controller);
        controller.attempt_unlock(allow_sso, move |result| {
            with_coordinator(|c| {
                match result {
                    UnlockResult::Success => {
                        c.unlock_eligible = false;
                        c.model.settings.proximity_unlock_count += 1;
                        SettingsStore::save(&c.model.settings);
                        c.model.last_unlock_result = "已解锁 ✓".into();
                        log::write(
                            "stats",
                            &format!(
                                "proximity_unlock ok=true locks={} (auto={}) proximityUnlocks={}",
                                c.model.settings.lock_count,
                                c.model.settings.auto_lock_count,
                                c.model.settings.proximity_unlock_count
                            ),
                        );
                    }
                    UnlockResult::Skipped(reason) => {
                        c.model.last_unlock_result = format!("跳过：{reason}");
                        log::write("unlock", &format!("skipped: {reason}"));
                    }
                    UnlockResult::Failed(reason) => {
                        c.model.last_unlock_result = format!("失败：{reason}");
                        log::write("unlock", &format!("failed: {reason}"));
                        if c.unlock_controller.consecutive_failures() >= 2 {
                            KeychainStore::delete_password();
                            c.model.has_password = false;
                            c.model.last_unlock_result =
                                "连续 2 次失败，已清除保存的密码".into();
                            log::write("unlock", "forgot saved password after 2 failures");
                        }
                    }
                }
                c.refresh_ui();
            });
        });
    }

    // MARK: - User actions

    pub fn manual_lock(&mut self) {
        let ok = system_actions::lock_screen();
        if ok {
            self.unlock_eligible = true;
            self.model.settings.lock_count += 1;
            SettingsStore::save(&self.model.settings);
        }
        log::write(
            "stats",
            &format!(
                "manual_lock ok={ok} locks={} (auto={}) proximityUnlocks={}",
                self.model.settings.lock_count,
                self.model.settings.auto_lock_count,
                self.model.settings.proximity_unlock_count
            ),
        );
        self.model.last_event = "手动锁定".into();
        self.refresh_ui();
    }

    pub fn reset_stats(&mut self) {
        self.model.settings.lock_count = 0;
        self.model.settings.auto_lock_count = 0;
        self.model.settings.proximity_unlock_count = 0;
        SettingsStore::save(&self.model.settings);
        log::write("stats", "counters reset by user");
        self.refresh_ui();
    }

    pub fn toggle_pause(&mut self) {
        self.model.is_paused = !self.model.is_paused;
        self.model.last_event = if self.model.is_paused {
            "已暂停监测".into()
        } else {
            "已恢复监测".into()
        };
        self.refresh_ui();
    }

    pub fn toggle_launch_at_login(&mut self, on: bool) {
        match login_item::set_enabled(on) {
            Ok(status) => {
                self.model.launch_at_login = status.is_enabled();
                self.model.launch_at_login_status_text = status.label().to_string();
                log::write("settings", &format!("launchAtLogin={on} -> {}", status.label()));
            }
            Err(err) => {
                let status = login_item::status();
                self.model.launch_at_login = status.is_enabled();
                self.model.launch_at_login_status_text = format!("失败：{err}");
                log::write("settings", &format!("launchAtLogin={on} failed: {err}"));
            }
        }
        self.refresh_ui();
    }

    pub fn toggle_auto_unlock(&mut self, on: bool) {
        self.model.settings.auto_unlock_enabled = on;
        SettingsStore::save(&self.model.settings);
        log::write("settings", &format!("autoUnlock={on}"));
        self.refresh_ui();
    }

    pub fn toggle_wake_on_proximity(&mut self, on: bool) {
        self.model.settings.wake_on_proximity = on;
        SettingsStore::save(&self.model.settings);
        self.refresh_ui();
    }

    pub fn toggle_platform_sso(&mut self, on: bool) {
        self.model.settings.allow_platform_sso = on;
        SettingsStore::save(&self.model.settings);
        self.refresh_ui();
    }

    pub fn select_preset(&mut self, preset: DistancePreset) {
        preset.apply(&mut self.model.settings.proximity);
        SettingsStore::save(&self.model.settings);
        self.engine.update_config(self.model.settings.proximity.clone());
        log::write(
            "settings",
            &format!(
                "preset={} unlock={} lock={}",
                preset.as_str(),
                self.model.settings.proximity.unlock_rssi,
                self.model.settings.proximity.lock_rssi
            ),
        );
        self.refresh_ui();
    }

    pub fn update_proximity(&mut self, mutate: impl FnOnce(&mut ProximityConfig)) -> bool {
        let mut candidate = self.model.settings.proximity.clone();
        mutate(&mut candidate);
        if !candidate.is_valid() {
            return false;
        }
        self.model.settings.proximity = candidate.clone();
        SettingsStore::save(&self.model.settings);
        self.engine.update_config(candidate);
        self.refresh_ui();
        true
    }

    pub fn select_device(&mut self, device: DiscoveredDevice) {
        self.model.settings.selected_device_id = Some(device.id.clone());
        self.model.settings.selected_device_name = Some(device.name.clone());
        SettingsStore::save(&self.model.settings);
        self.engine.select_new_device();
        self.unlock_eligible = false;
        self.model.presence = Presence::Unknown;
        self.model.smoothed_rssi = None;
        self.model.raw_rssi = None;
        self.monitor.start_scanning();
        log::write(
            "settings",
            &format!("selected device {} {}", device.id, device.name),
        );
        self.refresh_ui();
    }

    pub fn clear_selected_device(&mut self) {
        self.model.settings.selected_device_id = None;
        self.model.settings.selected_device_name = None;
        SettingsStore::save(&self.model.settings);
        self.engine.select_new_device();
        self.model.presence = Presence::Unknown;
        self.model.smoothed_rssi = None;
        self.refresh_ui();
    }

    pub fn save_password(&mut self, password: &str) -> bool {
        if password.is_empty() {
            return false;
        }
        let ok = KeychainStore::save(password);
        self.model.has_password = ok;
        if ok {
            self.unlock_controller.reset_failure_count();
        }
        log::write("keychain", if ok { "password saved" } else { "password save failed" });
        self.refresh_ui();
        ok
    }

    pub fn clear_password(&mut self) {
        KeychainStore::delete_password();
        self.model.has_password = false;
        log::write("keychain", "password deleted");
        self.refresh_ui();
    }

    pub fn request_bluetooth_permission(&mut self) {
        self.monitor.start_scanning();
        self.refresh_permissions();
        self.refresh_ui();
    }

    pub fn show_settings(&mut self) {
        log::write("ui", "show_settings entered");
        if self.settings_window.is_none() {
            log::write("ui", "creating SettingsWindow");
            self.settings_window = Some(SettingsWindow::new(self.mtm));
            log::write("ui", "SettingsWindow created");
        }
        self.refresh_permissions();
        if let Some(ref win) = self.settings_window {
            win.refresh(self.mtm, &self.model);
            win.show();
        }
        let app = NSApplication::sharedApplication(self.mtm);
        app.activate();
        log::write("ui", "show_settings done");
    }

    pub fn show_onboarding(&mut self) {
        log::write("ui", "show_onboarding entered");
        if self.onboarding_window.is_none() {
            log::write("ui", "creating OnboardingWindow");
            self.onboarding_window = Some(OnboardingWindow::new(self.mtm));
            log::write("ui", "OnboardingWindow created");
        }
        self.refresh_permissions();
        if let Some(ref win) = self.onboarding_window {
            win.refresh(self.mtm, &self.model);
            win.show();
        }
        let app = NSApplication::sharedApplication(self.mtm);
        app.activate();
        log::write("ui", "show_onboarding done");
    }

    pub fn finish_onboarding(&mut self) {
        self.model.settings.onboarding_completed = true;
        SettingsStore::save(&self.model.settings);
        if let Some(ref win) = self.onboarding_window {
            win.close();
        }
        self.refresh_ui();
    }

    pub fn open_log_directory(&self) {
        let home = std::env::var_os("HOME").unwrap_or_default();
        let path = std::path::PathBuf::from(home).join("Library/Logs/NearKey");
        let _ = std::fs::create_dir_all(&path);
        if let Some(s) = path.to_str() {
            let url = objc2_foundation::NSURL::fileURLWithPath(&NSString::from_str(s));
            let _ = NSWorkspace::sharedWorkspace().openURL(&url);
        }
    }

    pub fn toggle_auto_check_updates(&mut self, on: bool) {
        self.model.settings.auto_check_updates = on;
        SettingsStore::save(&self.model.settings);
        log::write("settings", &format!("autoCheckUpdates={on}"));
        self.refresh_settings_only();
    }

    pub fn check_for_updates(&mut self, manual: bool) {
        if matches!(
            self.model.update_state,
            UpdateState::Checking | UpdateState::Downloading { .. }
        ) {
            return;
        }
        self.model.update_state = UpdateState::Checking;
        self.refresh_settings_only();

        std::thread::spawn(move || {
            let res = updater::check_latest_release();
            let ts = updater::now_unix_secs();
            run_on_main_async(move || {
                with_coordinator(|c| {
                    c.model.settings.last_update_check_at = Some(ts);
                    SettingsStore::save(&c.model.settings);
                    match res {
                        Ok(Some(info)) => {
                            let tag = info.tag.clone();
                            let should_prompt = manual
                                || c.prompted_update_tag.as_deref() != Some(tag.as_str());
                            log::write("app", &format!("update available: {tag}"));
                            c.model.update_state = UpdateState::Available(info.clone());
                            c.refresh_settings_only();
                            if should_prompt {
                                c.prompted_update_tag = Some(tag);
                                c.prompt_update_alert(&info);
                            }
                        }
                        Ok(None) => {
                            c.model.update_state = UpdateState::UpToDate { checked_at: ts };
                            c.refresh_settings_only();
                        }
                        Err(err) => {
                            log::write("warn", &format!("update check failed: {err}"));
                            c.model.update_state = UpdateState::Error(err);
                            c.refresh_settings_only();
                        }
                    }
                });
            });
        });
    }

    fn prompt_update_alert(&self, info: &UpdateInfo) {
        let tag = info.tag.clone();
        let url = info.html_url.clone();
        let notes = info.notes.clone();
        let info_for_install = info.clone();
        run_on_main_async(move || {
            let Some(mtm) = MainThreadMarker::new() else {
                return;
            };
            let resp: isize = unsafe {
                let alert_cls = objc2::class!(NSAlert);
                let raw_alloc: *mut AnyObject = msg_send![alert_cls, alloc];
                let raw_alert: *mut AnyObject = msg_send![raw_alloc, init];
                if raw_alert.is_null() {
                    return;
                }
                let alert = Retained::from_raw(raw_alert).unwrap();
                let msg = NSString::from_str(&format!("发现新版本 NearKey {tag}"));
                let body = NSString::from_str(&format!(
                    "当前版本 {}，点击「立即更新并重启」将自动下载、校验 SHA-256、替换应用并重新启动。\n\n{}",
                    updater::CURRENT_VERSION,
                    notes
                ));
                let _: () = msg_send![&*alert, setMessageText: &*msg];
                let _: () = msg_send![&*alert, setInformativeText: &*body];
                let b1 = NSString::from_str("立即更新并重启");
                let b2 = NSString::from_str("稍后提醒");
                let b3 = NSString::from_str("查看发布页");
                let _: *mut AnyObject = msg_send![&*alert, addButtonWithTitle: &*b1];
                let _: *mut AnyObject = msg_send![&*alert, addButtonWithTitle: &*b2];
                let _: *mut AnyObject = msg_send![&*alert, addButtonWithTitle: &*b3];
                let app = NSApplication::sharedApplication(mtm);
                app.activate();
                msg_send![&*alert, runModal]
            };
            if resp == 1000 {
                with_coordinator(|c| c.install_update(info_for_install));
            } else if resp == 1002 {
                if let Some(ns_url) = objc2_foundation::NSURL::URLWithString(&NSString::from_str(&url))
                {
                    let _ = NSWorkspace::sharedWorkspace().openURL(&ns_url);
                }
            }
        });
    }

    pub fn install_update_if_available(&mut self) {
        let maybe_info = match &self.model.update_state {
            UpdateState::Available(info) => Some(info.clone()),
            _ => None,
        };
        if let Some(info) = maybe_info {
            self.install_update(info);
        }
    }

    pub fn install_update(&mut self, info: UpdateInfo) {
        if matches!(self.model.update_state, UpdateState::Downloading { .. }) {
            return;
        }
        let target_app = match updater::current_bundle_path() {
            Ok(p) => p,
            Err(err) => {
                self.model.update_state = UpdateState::Error(err);
                self.refresh_settings_only();
                return;
            }
        };
        let tag = info.tag.clone();
        self.model.update_state = UpdateState::Downloading {
            tag: tag.clone(),
            stage: "正在准备下载…".to_string(),
        };
        self.refresh_settings_only();

        std::thread::spawn(move || {
            let tag_stage = tag.clone();
            let res = updater::download_and_schedule_install(&info, &target_app, |stage| {
                let stage_s = stage.to_string();
                let t = tag_stage.clone();
                run_on_main_async(move || {
                    with_coordinator(|c| {
                        c.model.update_state = UpdateState::Downloading {
                            tag: t,
                            stage: stage_s,
                        };
                        c.refresh_settings_only();
                    });
                });
            });
            run_on_main_async(move || {
                with_coordinator(|c| match res {
                    Ok(()) => {
                        c.model.update_state = UpdateState::Downloading {
                            tag,
                            stage: "正在退出并替换重启…".to_string(),
                        };
                        c.refresh_settings_only();
                        c.quit();
                    }
                    Err(err) => {
                        log::write("warn", &format!("update install failed: {err}"));
                        c.model.update_state = UpdateState::Error(err);
                        c.refresh_settings_only();
                    }
                });
            });
        });
    }

    pub fn quit(&mut self) {
        // Defer terminate outside the COORDINATOR borrow so applicationWillTerminate:
        // can run shutdown_coordinator() without a RefCell re-entrancy panic.
        run_on_main_async(|| {
            if let Some(mtm) = MainThreadMarker::new() {
                let app = NSApplication::sharedApplication(mtm);
                let _: () = unsafe { msg_send![&*app, terminate: std::ptr::null::<AnyObject>()] };
            }
        });
    }
}
