import SwiftUI
import NearKeyCore

struct Card<Content: View>: View {
    let title: String
    let content: () -> Content

    init(_ title: String, @ViewBuilder content: @escaping () -> Content) {
        self.title = title
        self.content = content
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text(title)
                .font(.headline)
            content()
        }
        .padding(14)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(RoundedRectangle(cornerRadius: 12).fill(Color(nsColor: .controlBackgroundColor)))
        .overlay(RoundedRectangle(cornerRadius: 12).stroke(Color.gray.opacity(0.25)))
    }
}

struct SettingsView: View {
    @ObservedObject var model: AppModel
    let coordinator: AppCoordinator
    @State private var newPassword: String = ""
    @State private var passwordMessage: String = ""

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 14) {
                Text("NearKey 设置")
                    .font(.largeTitle.bold())
                Text("用 iPhone / Apple Watch 的 BLE 信号强度，判断你在不在桌前。")
                    .foregroundStyle(.secondary)

                statusCard
                deviceCard
                distanceCard
                timingCard
                securityCard
                permissionCard
                diagnosticsCard
            }
            .padding(24)
        }
        .frame(minWidth: 740, minHeight: 760)
        .onAppear { coordinator.refreshPermissions() }
    }

    private var statusCard: some View {
        Card("当前状态") {
            HStack(spacing: 18) {
                metric("在场状态", model.presenceText)
                metric("平滑 RSSI", model.smoothedRSSI.map { "\($0) dBm" } ?? "—")
                metric("估算距离", model.smoothedRSSI != nil ? DistanceEstimate.describe(rssi: model.smoothedRSSI!) : "—")
                metric("最近事件", model.lastEvent)
            }
            Text(model.screenLockSnapshotText)
                .font(.caption)
                .foregroundStyle(.secondary)
            Text("最近一次解锁结果：\(model.lastUnlockResult)")
                .font(.caption)
                .foregroundStyle(.secondary)
        }
    }

    private func metric(_ title: String, _ value: String) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(title).font(.caption).foregroundStyle(.secondary)
            Text(value).font(.title3.weight(.medium))
        }
    }

    private var deviceCard: some View {
        Card("设备") {
            HStack {
                Text("已选设备：\(model.selectedDeviceName)")
                Spacer()
                if model.settings.selectedDeviceID != nil {
                    Button("清除") { coordinator.clearSelectedDevice() }
                }
            }
            Text("扫描到的设备（按信号强度排序，点「选择」）：")
                .font(.caption).foregroundStyle(.secondary)
            if model.discovered.isEmpty {
                Text("尚未发现设备——确认蓝牙已打开、附近有发出 BLE 广播的设备。")
                    .font(.caption).foregroundStyle(.secondary)
            }
            ForEach(Array(model.discovered.prefix(20))) { device in
                HStack {
                    Text(device.name).lineLimit(1)
                    if !device.isNamed { Text("（未命名）").font(.caption).foregroundStyle(.secondary) }
                    Spacer()
                    Text("\(device.rssi) dBm").monospacedDigit().foregroundStyle(.secondary)
                    Button("选择") { coordinator.selectDevice(device) }
                }
            }
        }
    }

    private var distanceCard: some View {
        Card("距离与阈值") {
            HStack {
                ForEach(DistancePreset.allCases, id: \.self) { preset in
                    Button(preset.title) { coordinator.selectPreset(preset) }
                        .buttonStyle(.bordered)
                }
            }
            Text("解锁阈值：平滑 RSSI ≥ \(model.settings.proximity.unlockRSSI) dBm 才算「靠近」")
                .font(.caption)
            Slider(
                value: Binding(
                    get: { Double(model.settings.proximity.unlockRSSI) },
                    set: { newValue in _ = coordinator.updateProximity { $0.unlockRSSI = Int(newValue) } }
                ),
                in: -100 ... -30,
                step: 1
            )
            HStack {
                Text("锁定阈值：平滑 RSSI ≤ \(model.settings.proximity.lockRSSI) dBm 持续若干秒才算「离开」")
                    .font(.caption)
                Spacer()
                if let rssi = model.smoothedRSSI {
                    Button("用当前 \(rssi) 设为解锁阈值") {
                        _ = coordinator.updateProximity { $0.unlockRSSI = rssi }
                    }
                    Button("设为锁定阈值") {
                        _ = coordinator.updateProximity { $0.lockRSSI = rssi }
                    }
                }
            }
            Slider(
                value: Binding(
                    get: { Double(model.settings.proximity.lockRSSI) },
                    set: { newValue in _ = coordinator.updateProximity { $0.lockRSSI = Int(newValue) } }
                ),
                in: -110 ... -40,
                step: 1
            )
            Text("阈值必须满足 锁定阈值 < 解锁阈值（中间是滞回带，防止来回抖动）。默认 -60 / -80 dBm。")
                .font(.caption).foregroundStyle(.secondary)
        }
    }

    private var timingCard: some View {
        Card("时间") {
            Stepper(
                "锁定延迟：\(Int(model.settings.proximity.lockDelay)) 秒",
                value: Binding(
                    get: { model.settings.proximity.lockDelay },
                    set: { newValue in _ = coordinator.updateProximity { $0.lockDelay = newValue } }
                ),
                in: 0 ... 60,
                step: 1
            )
            Stepper(
                "无信号超时：\(Int(model.settings.proximity.noSignalTimeout)) 秒",
                value: Binding(
                    get: { model.settings.proximity.noSignalTimeout },
                    set: { newValue in _ = coordinator.updateProximity { $0.noSignalTimeout = newValue } }
                ),
                in: 5 ... 300,
                step: 5
            )
            Stepper(
                "平滑窗口：\(model.settings.proximity.smoothingWindow) 个样本",
                value: Binding(
                    get: { model.settings.proximity.smoothingWindow },
                    set: { newValue in _ = coordinator.updateProximity { $0.smoothingWindow = newValue; $0.minimumUnlockSamples = min($0.minimumUnlockSamples, newValue) } }
                ),
                in: 1 ... 15
            )
            Stepper(
                "最少确认样本：\(model.settings.proximity.minimumUnlockSamples) 个",
                value: Binding(
                    get: { model.settings.proximity.minimumUnlockSamples },
                    set: { newValue in _ = coordinator.updateProximity { $0.minimumUnlockSamples = newValue } }
                ),
                in: 1 ... model.settings.proximity.smoothingWindow
            )
        }
    }

    private var securityCard: some View {
        Card("解锁（默认关闭）") {
            Toggle("靠近时自动解锁", isOn: Binding(
                get: { model.settings.autoUnlockEnabled },
                set: { coordinator.toggleAutoUnlock($0) }
            ))
            Text("开启后：只有「离开 → 再靠近」才会尝试自动解锁；刚启动时（状态未知）不会解锁。")
                .font(.caption).foregroundStyle(.secondary)

            Toggle("靠近时唤醒显示器", isOn: Binding(
                get: { model.settings.wakeOnProximity },
                set: { coordinator.toggleWakeOnProximity($0) }
            ))

            Divider()
            HStack {
                SecureField("输入 Mac 登录密码", text: $newPassword)
                    .textFieldStyle(.roundedBorder)
                Button("保存到钥匙串") {
                    let ok = coordinator.savePassword(newPassword)
                    passwordMessage = ok ? "已保存到钥匙串 ✓" : "保存失败"
                    newPassword = ""
                }
            }
            HStack {
                Text(model.hasPassword ? "钥匙串中已保存登录密码" : "钥匙串中尚未保存登录密码")
                    .font(.caption)
                    .foregroundStyle(model.hasPassword ? .green : .secondary)
                if model.hasPassword {
                    Button("清除密码") { coordinator.clearPassword() }
                }
                Text(passwordMessage).font(.caption)
            }

            Toggle("允许 macOS 27 的 Platform SSO 锁屏界面", isOn: Binding(
                get: { model.settings.allowPlatformSSO },
                set: { coordinator.toggleAllowPlatformSSO($0) }
            ))
            Text("仅在确认你的锁屏密码框由 PlatformSSO agent 托管时才打开；不确定就保持关闭。")
                .font(.caption).foregroundStyle(.secondary)
        }
    }

    private var permissionCard: some View {
        Card("权限") {
            permissionRow(
                "蓝牙",
                ok: model.bluetoothAuthorization == .allowedAlways,
                detail: "\(model.bluetoothAuthorization.rawValue)",
                action: { coordinator.requestBluetoothPermission() }
            )
            permissionRow("辅助功能（Accessibility）", ok: model.accessibilityTrusted, detail: "", action: {
                Permissions.promptAccessibility()
                Permissions.openAccessibilitySettings()
            })
            permissionRow("Post Event Access", ok: model.postEventAccess, detail: "", action: {
                Permissions.promptPostEvent()
                Permissions.openPostEventSettings()
            })
            Text("macOS 27 把「发送事件」独立成了一个权限：只给 Accessibility 不够。逐项变成 ✓ 才可解锁。")
                .font(.caption).foregroundStyle(.secondary)
        }
    }

    private func permissionRow(_ title: String, ok: Bool, detail: String, action: @escaping () -> Void) -> some View {
        HStack {
            Text(ok ? "✓" : "✗").foregroundStyle(ok ? .green : .red).bold()
            Text(title)
            if !detail.isEmpty { Text("(\(detail))").font(.caption).foregroundStyle(.secondary) }
            Spacer()
            if !ok { Button("去授权") { action() } }
        }
    }

    private var diagnosticsCard: some View {
        Card("诊断") {
            Text("日志：~/Library/Logs/NearKey/nearkey.log").font(.caption).monospaced()
            Text(model.screenLockSnapshotText).font(.caption).monospaced()
            Text("权限检查：辅助功能=\(model.accessibilityTrusted ? "✓" : "✗") · Post Event=\(model.postEventAccess ? "✓" : "✗") · 密码=\(model.hasPassword ? "✓" : "✗")")
                .font(.caption).monospaced()
        }
    }
}
