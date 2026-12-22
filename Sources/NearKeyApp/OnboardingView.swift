import SwiftUI
import NearKeyCore

struct OnboardingView: View {
    @ObservedObject var model: AppModel
    let coordinator: AppCoordinator
    @State private var password: String = ""
    @State private var message: String = ""

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 14) {
                Text("欢迎使用 NearKey")
                    .font(.largeTitle.bold())
                Text("4 步完成配置。做完前，NearKey 只做检测，不会碰你的屏幕。")
                    .foregroundStyle(.secondary)

                step(1, "打开蓝牙", ok: model.bluetoothAuthorization == .allowedAlways) {
                    Text("NearKey 用蓝牙低功耗（BLE）看你的 iPhone / Apple Watch 离桌子多远。")
                    Button("请求蓝牙权限 / 重试扫描") { coordinator.requestBluetoothPermission() }
                }

                step(2, "授予辅助功能与 Post Event 权限", ok: model.accessibilityTrusted && model.postEventAccess) {
                    Text("自动解锁 = 替你往 macOS 的锁屏密码框里输入登录密码，所以 macOS 要这两个权限。")
                    HStack {
                        Button("打开辅助功能设置") {
                            Permissions.promptAccessibility()
                            Permissions.openAccessibilitySettings()
                        }
                        Button("打开 Post Event 设置") {
                            Permissions.promptPostEvent()
                            Permissions.openPostEventSettings()
                        }
                    }
                    Text("辅助功能：\(model.accessibilityTrusted ? "✓" : "✗")   Post Event：\(model.postEventAccess ? "✓" : "✗")")
                        .font(.caption).monospaced()
                }

                step(3, "保存登录密码到钥匙串", ok: model.hasPassword) {
                    Text("密码只存在本机登录钥匙串（AfterFirstUnlockThisDeviceOnly），不写日志、不上传。")
                    HStack {
                        SecureField("Mac 登录密码", text: $password).textFieldStyle(.roundedBorder)
                        Button("保存") {
                            message = coordinator.savePassword(password) ? "已保存 ✓" : "保存失败"
                            password = ""
                        }
                    }
                    Text(message).font(.caption)
                }

                step(4, "选择你的设备", ok: model.settings.selectedDeviceID != nil) {
                    Text("下面按信号强度排序；选中后 NearKey 只盯这一台。")
                    if model.discovered.isEmpty {
                        Text("正在扫描附近 BLE 设备…").font(.caption).foregroundStyle(.secondary)
                    }
                    ForEach(Array(model.discovered.prefix(12))) { device in
                        HStack {
                            Text(device.name)
                            Spacer()
                            Text("\(device.rssi) dBm").foregroundStyle(.secondary)
                            Button("选择") { coordinator.selectDevice(device) }
                        }
                    }
                    Text("当前：\(model.selectedDeviceName)")
                }

                step(5, "选一个距离预设", ok: true) {
                    HStack {
                        ForEach(DistancePreset.allCases, id: \.self) { preset in
                            Button(preset.title) { coordinator.selectPreset(preset) }
                        }
                    }
                    Text("解锁阈值 \(model.settings.proximity.unlockRSSI) / 锁定阈值 \(model.settings.proximity.lockRSSI) dBm；之后可在设置里用「当前 RSSI」校准。")
                        .font(.caption).foregroundStyle(.secondary)
                }

                Divider()
                Text("自动解锁默认关闭——想要「回来即解锁」，请到 设置 → 解锁 里手动打开。")
                    .font(.callout).foregroundStyle(.secondary)
                HStack {
                    Spacer()
                    Button("完成，开始使用") { coordinator.finishOnboarding() }
                        .keyboardShortcut(.defaultAction)
                }
            }
            .padding(24)
        }
        .frame(minWidth: 640, minHeight: 680)
        .onAppear { coordinator.refreshPermissions() }
    }

    private func step<Content: View>(_ number: Int, _ title: String, ok: Bool, @ViewBuilder content: @escaping () -> Content) -> some View {
        Card("\(number). \(title)  \(ok ? "✓" : "")") {
            content()
        }
    }
}
