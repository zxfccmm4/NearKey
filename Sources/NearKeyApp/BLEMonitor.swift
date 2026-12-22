import CoreBluetooth
import Foundation

protocol BLEMonitorDelegate: AnyObject {
    func bleMonitor(_ monitor: BLEMonitor, didChange state: CBManagerState)
    func bleMonitor(_ monitor: BLEMonitor, didUpdate devices: [DiscoveredDevice])
    func bleMonitor(_ monitor: BLEMonitor, didReceiveRSSI rssi: Int, for deviceID: UUID, at date: Date)
}

/// CoreBluetooth scanning wrapper.
///
/// v0.1 is passive: RSSI comes from advertisement reports only (BLEUnlock's
/// "Passive Mode"). It restarts after Bluetooth power changes and handles
/// disconnect/connection-failure callbacks so a stale connection cannot wedge
/// monitoring (BLEUnlock PR #186).
final class BLEMonitor: NSObject, CBCentralManagerDelegate, CBPeripheralDelegate {
    weak var delegate: BLEMonitorDelegate?
    private var central: CBCentralManager!
    private var peripherals: [UUID: CBPeripheral] = [:]
    private var devices: [UUID: DiscoveredDevice] = [:]
    private var sweepTimer: Timer?
    private(set) var isScanning = false

    override init() {
        super.init()
        central = CBCentralManager(
            delegate: self,
            queue: .main,
            options: [CBCentralManagerOptionShowPowerAlertKey: true]
        )
    }

    deinit {
        sweepTimer?.invalidate()
    }

    func startScanning() {
        guard central.state == .poweredOn, !isScanning else { return }
        central.scanForPeripherals(
            withServices: nil,
            options: [CBCentralManagerScanOptionAllowDuplicatesKey: true]
        )
        isScanning = true
        startSweepTimerIfNeeded()
    }

    func stopScanning() {
        guard isScanning else { return }
        central.stopScan()
        isScanning = false
    }

    /// Forget the transient scan list (called when the picker closes).
    func clearDiscovery() {
        devices.removeAll()
        delegate?.bleMonitor(self, didUpdate: [])
    }

    var sortedDevices: [DiscoveredDevice] {
        devices.values.sorted {
            if $0.rssi != $1.rssi { return $0.rssi > $1.rssi }
            return $0.id.uuidString < $1.id.uuidString
        }
    }

    private func startSweepTimerIfNeeded() {
        guard sweepTimer == nil else { return }
        sweepTimer = Timer.scheduledTimer(withTimeInterval: 2, repeats: true) { [weak self] _ in
            self?.sweep()
        }
    }

    private func sweep() {
        let cutoff = Date().addingTimeInterval(-20)
        let before = devices.count
        devices = devices.filter { $0.value.lastSeen >= cutoff }
        if devices.count != before { delegate?.bleMonitor(self, didUpdate: sortedDevices) }
        if !isScanning || devices.isEmpty { return }
    }

    // MARK: - CBCentralManagerDelegate

    func centralManagerDidUpdateState(_ central: CBCentralManager) {
        if central.state == .poweredOn {
            startScanning()
        } else {
            isScanning = false
        }
        delegate?.bleMonitor(self, didChange: central.state)
    }

    func centralManager(
        _ central: CBCentralManager,
        didDiscover peripheral: CBPeripheral,
        advertisementData: [String: Any],
        rssi RSSI: NSNumber
    ) {
        let value = RSSI.intValue
        let advName = advertisementData[CBAdvertisementDataLocalNameKey] as? String
        let name = (advName?.isEmpty == false ? advName : peripheral.name) ?? ""
        let id = peripheral.identifier
        peripherals[id] = peripheral
        let existing = devices[id]
        devices[id] = DiscoveredDevice(
            id: id,
            name: name.isEmpty ? id.uuidString : name,
            rssi: value,
            lastSeen: Date(),
            isNamed: !name.isEmpty
        )
        if existing == nil || existing?.rssi != value || existing?.name != name {
            delegate?.bleMonitor(self, didUpdate: sortedDevices)
        }
        delegate?.bleMonitor(self, didReceiveRSSI: value, for: id, at: Date())
    }

    func centralManager(_ central: CBCentralManager, didConnect peripheral: CBPeripheral) {
        peripheral.delegate = self
        peripheral.readRSSI()
    }

    func centralManager(_ central: CBCentralManager, didFailToConnect peripheral: CBPeripheral, error: Error?) {
        // Passive monitoring needs no persistent connection; make sure a failed
        // attempt cannot leave a timer or state behind.
        peripherals.removeValue(forKey: peripheral.identifier)
    }

    func centralManager(_ central: CBCentralManager, didDisconnectPeripheral peripheral: CBPeripheral, error: Error?) {
        // Resume scanning immediately after a drop (BLEUnlock PR #186).
        if central.state == .poweredOn { startScanning() }
    }

    func peripheral(_ peripheral: CBPeripheral, didReadRSSI RSSI: NSNumber, error: Error?) {
        delegate?.bleMonitor(self, didReceiveRSSI: RSSI.intValue, for: peripheral.identifier, at: Date())
    }

}
