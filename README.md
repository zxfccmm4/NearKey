# NearKey 近钥

一个 macOS 菜单栏小工具：用 iPhone / Apple Watch 的 BLE 广播信号强度（RSSI）判断你在不在桌前——
走开自动锁屏，回来时（可选）替你输登录密码解锁。

**这是参考 [ts1/BLEUnlock](https://github.com/ts1/BLEUnlock) 做的原创重写（v0.1）**：
我们先把 BLEUnlock 的公开 issue / PR 读了一遍（[评估报告](docs/bleunlock-review.md)），
把它的已知坑（macOS 27 适配、单样本误判、全局事件泄漏）作为设计输入，
再用「向导 + 设置窗口 + 实时状态」把易用性补起来。

> 状态：可编译、22 个 core 单测全过（`swift test`），`Scripts/build-app.sh` 产出 `build/NearKey.app`。
> 仅做本地开发/自用；未做公证；未在真实锁屏上做过端到端验证（见 [verification](docs/verification.md)）。

## 快速开始

```bash
cd nearkey
swift test                    # 22 个测试
./Scripts/build-app.sh        # -> build/NearKey.app
open build/NearKey.app
```

首次启动会自动打开 **5 步向导**：
1. 蓝牙 → 2. 辅助功能 + Post Event 权限 → 3. 保存 Mac 登录密码到钥匙串 → 4. 选设备 → 5. 选距离预设。

之后：菜单栏图标点开可看 `在场 / 离开 / 平滑 RSSI / 最近事件`；`设置…`（⌘,）里可改阈值、
用当前 RSSI 一键校准、看权限与诊断。**自动解锁默认关闭**，到「设置 → 解锁」里显式打开。

## v0.1 做了什么

**稳定性 / 防误判（对应 BLEUnlock #183 #186 #189）**
- 只信**5 点滚动平均**后的 RSSI，绝不用单次原始值 → `RSSIWindow`
- 连续 `minimumUnlockSamples`（默认 4）个平滑样本过 `unlockRSSI` 才认「靠近」
- 双阈值滞回：`lockRSSI < unlockRSSI`；弱信号要持续 `lockDelay`（默认 5s）才「离开」；抖动会取消计时
- 无信号 30s 才 `timeout`；蓝牙关闭不会误当「你走了」
- 「离开 → 再靠近」才允许解锁（`isReacquisition`），刚启动（unknown）不会解锁
- CoreBluetooth 生命周期回调齐全，断连/失败会重扫

**新版 macOS 适配（#193 #195 #197 #198）**
- 锁屏判定 **`ScreenLockEvaluator`**：`CGSSessionScreenIsLocked` + IORegistry 的 `IOConsoleLocked` 两票；
  必须当前 uid、在控制台、登录已完成；冲突 → unknown，绝不授权
- **Post Event Access** 单独检测（`CGPreflightPostEventAccess`），与辅助功能分开引导
- `loginwindow` / 可选 PlatformSSO 进程按 **bundle id + 可执行文件完整路径** 精确白名单
- 最低 macOS 14，Xcode 27.2 / macOS 27.4 实测构建通过

**安全解锁（#182）**
- 从 `CGEvent.post(tap: .cghidEventTap)`（系统的**全局事件流**）改成 **`CGEvent.postToPid(pid)`** 定向投递
- 前置需 `AXFocusedUIElement` 是 `AXTextField` + `AXSecureTextField` 子角色
- **每敲一个字符前**重新校验：仍锁屏 / 目标没变 / 焦点元素仍是同一个；任一变化立即中止
- 发送完轮询是否真的解锁（3 秒）；连续 2 次失败自动删除已存密码
- 密码存 `kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly` Keychain，不落盘不写日志

**易用性（#173 #199 #201 #202 的需求）**
- **Onboarding 向导**：每一权限有实时 ✓/✗ 与「去授权」入口，不再是无声失败
- **设置窗口**（SwiftUI）：状态摘要 / 阈值滑杆 + 「用当前 RSSI 设为阈值」/ 时间参数 / 权限 /
  诊断快照；一个窗口替换 BLEUnlock 的 20 项平铺菜单
- 菜单栏图标随 `unknown / near / away / paused` 变化；菜单顶行显示设备名、平滑 RSSI、最近事件
- 设备列表按 RSSI 降序、名称+dBm 可见；`DistancePreset` 近/中/远三档
- `~/Library/Logs/NearKey/nearkey.log` 本地日志

## 与 BLEUnlock 的差异一览

| 维度 | BLEUnlock (2024-07 停更) | NearKey v0.1 |
|---|---|---|
| 锁屏判定 | 只读 `CGSSessionScreenIsLocked` → macOS 27 失效 | + `IOConsoleLocked` + 会话三验 + 冲突为 unknown |
| 解锁事件 | 全局 `cghidEventTap`、先检查一次 | `postToPid(loginwindow)`、每字符复检、焦点要件 |
| RSSI | 原始值先判 presence，窗口清空 | 先平均 + 最少样本；窗口不清空 |
| 权限失败 | 静默 / 一堆系统弹窗 | 向导 + 区分 Accessibility/Post Event + 诊断 |
| 设置 | 20+ 项菜单 | SwiftUI 设置窗口 + 实时状态 + RSSI 校准 |
| 事件/恢复 | 无 disconnect 处理 | 完整 CoreBluetooth 生命周期 |
| 自动解锁 | 默认开 | **默认关**，显式开启 |

完整逐条依据见 [docs/bleunlock-review.md](docs/bleunlock-review.md)；
状态机与安全链见 [docs/design.md](docs/design.md)；
API/兼容性见 [docs/compatibility.md](docs/compatibility.md)。
下一步见 [docs/roadmap.md](docs/roadmap.md)。

## 目录

```
nearkey/
├── Package.swift              # SwiftPM：NearKeyCore(lib) + NearKeyApp(exe) + tests
├── Sources/NearKeyCore/       # 纯逻辑、可测
│   ├── RSSI.swift             # RSSIWindow + DistanceEstimate
│   ├── ProximityEngine.swift  # 状态机 + ProximityConfig + DistancePreset
│   └── ScreenLockEvaluator.swift
├── Sources/NearKeyApp/        # AppKit/SwiftUI 外壳
│   ├── AppCoordinator.swift  AppModel.swift  BLEMonitor.swift
│   ├── ScreenLock.swift  UnlockTarget.swift  UnlockController.swift
│   ├── Permissions.swift  KeychainStore.swift  SystemActions.swift  AppLog.swift
│   ├── StatusMenuController.swift  SettingsView.swift  OnboardingView.swift
│   └── main.swift  AppDelegate.swift
├── Tests/NearKeyCoreTests/    # 22 tests: RSSIWindow / ProximityEngine / ScreenLockEvaluator
├── Resources/Info.plist
├── Scripts/build-app.sh
├── docs/
└── build/NearKey.app          # build 产物（.gitignore）
```

## 安全边界（请读）

- 这是**纯被动 BLE RSSI** 方案：广播没有认证，附近的人能伪造信号强度。它只能做便利工具，**不是安全边界**。
  真正防伪造需要 Yado 那样的 USB 配对 + 共享密钥 + HMAC 挑战（v0.2 路线，v0.1 不假装做了）。
- 自动解锁默认关闭；必须你显式开启 + 存密码 + 授权。
- FileVault 预启动 / 重启后首次登录不适用（用户态 App 还没跑）；与所有此类工具一样。
