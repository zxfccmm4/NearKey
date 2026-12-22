import AppKit
import CoreBluetooth
import Foundation
import NearKeyCore
import SwiftUI

/// The app's single coordinator: owns settings, the BLE monitor, the pure
/// proximity engine, the unlock controller and the two windows.
final class AppCoordinator: NSObject, BLEMonitorDelegate {
    let model = AppModel()
    private let store = SettingsStore()
    private let keychain = KeychainStore()
    private var unlockController: UnlockController!
    private var monitor: BLEMonitor!
    private var engine: ProximityEngine = ProximityEngine()
    private var tickTimer: Timer?
    private var statusMenuController: StatusMenuController?
    private var settingsWindow: NSWindow?
    private var onboardingWindow: NSWindow?
    private var unlockEligible = false
    private var observers: [NSObjectProtocol] = []
    private var tickCount = 0

    // MARK: - Lifecycle

    func start() {
        model.settings = store.load()
        engine = ProximityEngine(config: model.settings.proximity)
        unlockController = UnlockController(keychain: keychain)
        monitor = BLEMonitor()
        monitor.delegate = self
        statusMenuController = StatusMenuController(coordinator: self)

        tickTimer = Timer.scheduledTimer(withTimeInterval: 1.0, repeats: true) { [weak self] _ in
            self?.tick()
        }
        RunLoop.main.add(tickTimer!, forMode: .common)

        let nc = NSWorkspace.shared.notificationCenter
        observers.append(nc.addObserver(forName: NSWorkspace.didWakeNotification, object: nil, queue: .main) { [weak self] _ in
            self?.refreshPermissions()
            self?.log("workspace", "did wake")
        })
        observers.append(nc.addObserver(forName: NSWorkspace.willSleepNotification, object: nil, queue: .main) { [weak self] _ in
            self?.log("workspace", "will sleep")
        })

        let dnc = DistributedNotificationCenter.default()
        observers.append(dnc.addObserver(forName: NSNotification.Name("com.apple.screenIsLocked"), object: nil, queue: .main) { [weak self] _ in
            self?.log("screen", "screen did lock")
        })
        observers.append(dnc.addObserver(forName: NSNotification.Name("com.apple.screenIsUnlocked"), object: nil, queue: .main) { [weak self] _ in
            // Manual unlock (Touch ID / Apple Watch / password): disarm until next away.
            self?.unlockEligible = false
            self?.log("screen", "screen did unlock")
        })

        refreshPermissions()
        if model.settings.selectedDeviceID != nil { monitor.startScanning() }
        AppLog.write("app", "NearKey started; device=\(model.settings.selectedDeviceName ?? "-")")

        if !model.settings.onboardingCompleted {
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.3) { [weak self] in
                self?.showOnboarding()
            }
        }
    }

    func shutdown() {
        tickTimer?.invalidate()
        monitor?.stopScanning()
        for observer in observers {
            NotificationCenter.default.removeObserver(observer)
            NSWorkspace.shared.notificationCenter.removeObserver(observer)
            DistributedNotificationCenter.default().removeObserver(observer)
        }
        AppLog.write("app", "NearKey terminating")
    }

    // MARK: - Periodic

    private func tick() {
        let now = Date()
        if !model.isPaused {
            let events = engine.tick(at: now.timeIntervalSinceReferenceDate)
            handle(events)
            model.presence = engine.state
            model.smoothedRSSI = engine.smoothedRSSI
        }
        model.screenLockSnapshotText = ScreenLockProbe.snapshot().text
        refreshPermissionsLight()
        tickCount += 1
        if tickCount % 5 == 0, model.settings.selectedDeviceID != nil {
            let age = engine.lastSampleAt.map { String(format: "%.1f", now.timeIntervalSinceReferenceDate - $0) } ?? "nil"
            AppLog.write("state", "presence=\(engine.state.rawValue) smoothed=\(engine.smoothedRSSI.map(String.init) ?? "-") lastSampleAge=\(age)")
        }
    }

    private func refreshPermissionsLight() {
        let bt = Permissions.bluetoothStatus()
        if model.bluetoothAuthorization != CBCentralManager.authorization { /* nothing */ }
        _ = bt
        model.accessibilityTrusted = Permissions.accessibilityTrusted()
        model.postEventAccess = Permissions.postEventAccess()
    }

    func refreshPermissions() {
        model.bluetoothAuthorization = CBCentralManager.authorization
        model.accessibilityTrusted = Permissions.accessibilityTrusted()
        model.postEventAccess = Permissions.postEventAccess()
        model.hasPassword = keychain.hasPassword
    }

    func requestBluetoothPermission() {
        // Touching CBCentralManager (already created at start) is what makes
        // macOS show the Bluetooth prompt; this also re-reads the state.
        model.bluetoothAuthorization = CBCentralManager.authorization
        monitor.startScanning()
        refreshPermissions()
    }

    // MARK: - BLEMonitorDelegate

    func bleMonitor(_ monitor: BLEMonitor, didChange state: CBManagerState) {
        switch state {
        case .poweredOn:
            model.monitorStateText = "蓝牙已开启"
            model.isMonitoring = model.settings.selectedDeviceID != nil
            engine.bluetoothAvailable()
            monitor.startScanning()
        case .poweredOff:
            model.monitorStateText = "蓝牙已关闭"
            model.isMonitoring = false
            let events = engine.bluetoothUnavailable()
            handle(events)
        case .unauthorized:
            model.monitorStateText = "蓝牙权限未授予"
            model.isMonitoring = false
        default:
            model.monitorStateText = "蓝牙状态：\(state.rawValue)"
        }
        model.bluetoothAuthorization = CBCentralManager.authorization
        statusMenuController?.refresh()
    }

    func bleMonitor(_ monitor: BLEMonitor, didUpdate devices: [DiscoveredDevice]) {
        model.discovered = devices
    }

    func bleMonitor(_ monitor: BLEMonitor, didReceiveRSSI rssi: Int, for deviceID: UUID, at date: Date) {
        guard !model.isPaused else { return }
        guard let selected = model.settings.selectedDeviceID,
              selected == deviceID.uuidString else { return }
        model.rawRSSI = rssi
        let events = engine.ingest(rssi: rssi, at: date.timeIntervalSinceReferenceDate)
        model.presence = engine.state
        model.smoothedRSSI = engine.smoothedRSSI
        handle(events)
        statusMenuController?.refresh()
    }

    // MARK: - Event handling

    private func handle(_ events: [ProximityEvent]) {
        for event in events {
            switch event {
            case let .becameNear(smoothed, isReacquisition):
                model.lastEvent = "靠近（平滑 \(smoothed) dBm）"
                AppLog.write("presence", "became near rssi=\(smoothed) reacquisition=\(isReacquisition)")
                if model.settings.wakeOnProximity { SystemActions.wakeDisplay() }
                if isReacquisition && unlockEligible && model.settings.autoUnlockEnabled {
                    attemptUnlockNow()
                }

            case let .becameAway(reason, smoothed):
                model.lastEvent = "离开（\(reason.rawValue)）"
                AppLog.write("presence", "became away reason=\(reason.rawValue) rssi=\(smoothed.map(String.init) ?? "-")")
                if reason == .bluetoothOff {
                    // Bluetooth disappearing is not "the user left the desk":
                    // it must neither lock the screen nor arm an automatic unlock.
                    unlockEligible = false
                    break
                }
                let wasLocked = ScreenLockProbe.snapshot().authoritativeIsLocked == true
                var didLock = false
                if !wasLocked {
                    let ok = SystemActions.lockScreen()
                    AppLog.write("lock", "lockScreen() = \(ok)")
                    didLock = ok
                }
                // Only a threshold-based (.rssi) departure is a genuine
                // "left the desk" verdict that can arm a later auto-unlock.
                // .timeout (no signal) locks but never arms.
                unlockEligible = (reason == .rssi) && (wasLocked || didLock)
            }
        }
        model.presence = engine.state
        statusMenuController?.refresh()
    }

    private func attemptUnlockNow() {
        guard model.settings.autoUnlockEnabled else { return }
        AppLog.write("unlock", "attempt start")
        unlockController.attemptUnlock(allowPlatformSSO: model.settings.allowPlatformSSO) { [weak self] result in
            guard let self else { return }
            switch result {
            case .success:
                self.unlockEligible = false
                self.model.lastUnlockResult = "已解锁 ✓"
                AppLog.write("unlock", "success")
            case let .skipped(reason):
                self.model.lastUnlockResult = "跳过：\(reason)"
                AppLog.write("unlock", "skipped: \(reason)")
            case let .failed(reason):
                self.model.lastUnlockResult = "失败：\(reason)"
                AppLog.write("unlock", "failed: \(reason)")
                if self.unlockController.consecutiveFailures >= 2 {
                    self.keychain.deletePassword()
                    self.model.hasPassword = false
                    self.model.lastUnlockResult = "连续 2 次失败，已清除保存的密码"
                    AppLog.write("unlock", "forgot saved password after 2 failures")
                }
            }
            self.statusMenuController?.refresh()
        }
    }

    // MARK: - User actions

    @objc func manualLock() {
        let ok = SystemActions.lockScreen()
        AppLog.write("lock", "manual lockScreen() = \(ok)")
        if ok { unlockEligible = true }
        model.lastEvent = "手动锁定"
    }

    @objc func togglePause() {
        model.isPaused.toggle()
        model.lastEvent = model.isPaused ? "已暂停监测" : "已恢复监测"
        statusMenuController?.refresh()
    }

    func toggleAutoUnlock(_ on: Bool) {
        var s = model.settings
        s.autoUnlockEnabled = on
        model.settings = s
        store.save(s)
        AppLog.write("settings", "autoUnlock=\(on)")
    }

    func toggleWakeOnProximity(_ on: Bool) {
        var s = model.settings
        s.wakeOnProximity = on
        model.settings = s
        store.save(s)
    }

    func toggleAllowPlatformSSO(_ on: Bool) {
        var s = model.settings
        s.allowPlatformSSO = on
        model.settings = s
        store.save(s)
    }

    func selectPreset(_ preset: DistancePreset) {
        var s = model.settings
        preset.apply(to: &s.proximity)
        model.settings = s
        store.save(s)
        engine.updateConfig(s.proximity)
        AppLog.write("settings", "preset=\(preset.rawValue) unlock=\(s.proximity.unlockRSSI) lock=\(s.proximity.lockRSSI)")
    }

    /// Returns false when the candidate config is invalid (do not apply).
    @discardableResult
    func updateProximity(_ mutate: (inout ProximityConfig) -> Void) -> Bool {
        var s = model.settings
        mutate(&s.proximity)
        guard s.proximity.isValid else { return false }
        model.settings = s
        store.save(s)
        engine.updateConfig(s.proximity)
        return true
    }

    func selectDevice(_ device: DiscoveredDevice) {
        var s = model.settings
        s.selectedDeviceID = device.id.uuidString
        s.selectedDeviceName = device.name
        model.settings = s
        store.save(s)
        engine.selectNewDevice()
        unlockEligible = false
        model.presence = .unknown
        model.smoothedRSSI = nil
        model.rawRSSI = nil
        model.isMonitoring = true
        monitor.startScanning()
        AppLog.write("settings", "selected device \(device.id.uuidString) \(device.name)")
    }

    func clearSelectedDevice() {
        var s = model.settings
        s.selectedDeviceID = nil
        s.selectedDeviceName = nil
        model.settings = s
        store.save(s)
        engine.selectNewDevice()
        model.presence = .unknown
        model.smoothedRSSI = nil
        model.isMonitoring = false
    }

    @discardableResult
    func savePassword(_ password: String) -> Bool {
        guard !password.isEmpty else { return false }
        let ok = keychain.save(password: password)
        model.hasPassword = ok
        if ok { unlockController.resetFailureCount() }
        AppLog.write("keychain", ok ? "password saved" : "password save failed")
        return ok
    }

    func clearPassword() {
        keychain.deletePassword()
        model.hasPassword = false
        AppLog.write("keychain", "password deleted")
    }

    @objc func showSettings() {
        if settingsWindow == nil {
            let host = NSHostingController(rootView: SettingsView(model: model, coordinator: self))
            let window = NSWindow(contentViewController: host)
            window.title = "NearKey 设置"
            window.styleMask = [.titled, .closable, .miniaturizable, .resizable]
            window.setContentSize(NSSize(width: 780, height: 760))
            window.center()
            window.isReleasedWhenClosed = false
            settingsWindow = window
        }
        settingsWindow?.makeKeyAndOrderFront(nil)
        NSApp.activate(ignoringOtherApps: true)
    }

    @objc func showOnboarding() {
        if onboardingWindow == nil {
            let host = NSHostingController(rootView: OnboardingView(model: model, coordinator: self))
            let window = NSWindow(contentViewController: host)
            window.title = "欢迎使用 NearKey"
            window.styleMask = [.titled, .closable]
            window.setContentSize(NSSize(width: 680, height: 720))
            window.center()
            window.isReleasedWhenClosed = false
            onboardingWindow = window
        }
        onboardingWindow?.makeKeyAndOrderFront(nil)
        NSApp.activate(ignoringOtherApps: true)
    }

    func finishOnboarding() {
        var s = model.settings
        s.onboardingCompleted = true
        model.settings = s
        store.save(s)
        onboardingWindow?.close()
    }

    @objc func quit() {
        NSApp.terminate(nil)
    }

    private func log(_ category: String, _ message: String) {
        AppLog.write(category, message)
    }
}
