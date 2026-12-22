import AppKit
import NearKeyCore

/// The only always-visible surface: a menu bar icon whose shape reflects the
/// presence state, plus a status panel at the top of its menu.
final class StatusMenuController: NSObject, NSMenuDelegate {
    private weak var coordinator: AppCoordinator?
    private let statusItem: NSStatusItem
    private let menu = NSMenu()

    init(coordinator: AppCoordinator) {
        self.coordinator = coordinator
        self.statusItem = NSStatusBar.system.statusItem(withLength: NSStatusItem.variableLength)
        super.init()
        menu.delegate = self
        statusItem.menu = menu
        refresh()
    }

    func refresh() {
        guard let model = coordinator?.model else { return }
        let symbol: String
        if model.isPaused {
            symbol = "pause.circle"
        } else {
            switch model.presence {
            case .near: symbol = "lock.open.fill"
            case .away: symbol = "lock.fill"
            case .unknown: symbol = "lock.circle"
            }
        }
        let image = NSImage(systemSymbolName: symbol, accessibilityDescription: "NearKey \(model.presenceText)")
        image?.isTemplate = true
        statusItem.button?.image = image
        statusItem.button?.toolTip = "NearKey · \(model.presenceText)\(model.smoothedRSSI.map { " · \($0) dBm" } ?? "")"
    }

    func menuNeedsUpdate(_ menu: NSMenu) {
        menu.removeAllItems()
        guard let coordinator, let model = Optional(coordinator.model) else { return }

        let header = NSMenuItem(
            title: "NearKey · \(model.presenceText)\(model.isPaused ? "（已暂停）" : "")",
            action: nil,
            keyEquivalent: ""
        )
        header.isEnabled = false
        menu.addItem(header)

        let device = NSMenuItem(title: "设备：\(model.selectedDeviceName)", action: nil, keyEquivalent: "")
        device.isEnabled = false
        menu.addItem(device)

        let rssi = NSMenuItem(title: "\(model.rssiText) · \(model.lastEvent)", action: nil, keyEquivalent: "")
        rssi.isEnabled = false
        menu.addItem(rssi)

        menu.addItem(.separator())

        let lock = NSMenuItem(title: "立即锁定", action: #selector(AppCoordinator.manualLock), keyEquivalent: "")
        lock.target = coordinator
        menu.addItem(lock)

        let pause = NSMenuItem(title: model.isPaused ? "恢复监测" : "暂停监测", action: #selector(AppCoordinator.togglePause), keyEquivalent: "")
        pause.target = coordinator
        menu.addItem(pause)

        menu.addItem(.separator())

        let settings = NSMenuItem(title: "设置…", action: #selector(AppCoordinator.showSettings), keyEquivalent: ",")
        settings.target = coordinator
        menu.addItem(settings)

        let wizard = NSMenuItem(title: "首次配置向导…", action: #selector(AppCoordinator.showOnboarding), keyEquivalent: "")
        wizard.target = coordinator
        menu.addItem(wizard)

        menu.addItem(.separator())

        let quit = NSMenuItem(title: "退出 NearKey", action: #selector(AppCoordinator.quit), keyEquivalent: "q")
        quit.target = coordinator
        menu.addItem(quit)
    }
}
