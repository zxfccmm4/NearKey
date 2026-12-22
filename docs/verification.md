# NearKey 验证记录

日期：2026-12-21 · 机器：macOS 27.4 (26D5036g), arm64 · Xcode 27.2.0 RC · Swift 6.4.2

## 1. 单元测试

```
$ cd nearkey && swift test
...
Test Suite 'NearKeyCoreTests.xctest' passed
    Executed 22 tests, with 0 failures (0 unexpected) in 0.003 (0.004) seconds
```

覆盖：
- `RSSIWindowTests`（5）: 滚动平均、窗口淘汰、无效值 127/0/-127、reset、距离估计
- `ProximityEngineTests`（12）: 单次尖峰不误判；连续达标才 near；阈值边界；lockDelay 与抖动取消；
  timeout；reacquisition 标记；无效样本；bluetoothUnavailable；updateConfig
- `ScreenLockEvaluatorTests`（5）: 双 true、只有 IOConsoleLocked、冲突 nil、错用户/不在控制台/未登录、
  双 false = unlocked

## 2. 构建

```
$ swift build          # Build complete!
$ ./Scripts/build-app.sh
Built .../nearkey/build/NearKey.app
$ ./build/NearKey.app/Contents/MacOS/NearKey --version
NearKey 0.1.0
```

`swift build` 在 Xcode 27.2 / SDK 27.2、deployment target macOS 14 上成功；0 error / 0 warning。
另做过一次独立代码评审，并已修复：非 `.rssi` away 误 arm 自动解锁、Return 前漏复检、
解锁尝试无互斥、`as!` 强制转换崩溃风险、保存新密码后失败计数未复位等。

## 3. 未能验证 / 明确留下口子

- **未在真实锁屏上做端到端解锁**：会需要真实登录密码与权限授权，测试机没有；这类验证必须由用户手动做。
  已尽量把可通过的纯逻辑（ScreenLockEvaluator、ProximityEngine）抽出来单测。
- 未在真实 BLE 设备上做长时运行；RSSI 数值来自 CoreBluetooth 的 `didDiscover` 回调（只做类型检查）。
- 未跑 UI 自动化（SwiftUI 视图的 compile 已验证，交互未）。
- 未做公证（ad-hoc `codesign --sign -`）——本地自用；分发需 Developer ID + notarization。
- 对 PlatformSSO lock screen 的处理是 opt-in 且未经实机验证（依据上游 PR #195 的描述）。

## 4. 复现

```bash
cd nearkey
swift test 2>&1 | tail -5
swift build
./Scripts/build-app.sh
./build/NearKey.app/Contents/MacOS/NearKey --version
```

## 5. 现场回归：17:38「离开不自动锁屏」

- **现象**：用户在 17:37:15 点了「近」距离预设（连续触发了 6 次 `updateConfig`）后离开，直到 17:38 无 `becameAway` 日志，屏幕未锁。
- **根因**：`ProximityEngine.updateConfig` 把 `lastSampleAt` 清成 `nil`，但 `state` 仍为 `near`。
  `tick(at:)` 的 `guard let last = lastSampleAt` 直接 return，`noSignalTimeout` 永远无法兑现 → 不会进入 away → 不会调用锁屏。
- **修复**：`updateConfig` 不再清 `lastSampleAt`（它是「最后一个真实样本的时刻」，不是配置的时刻）。
  新增回归测试 `testUpdateConfigDoesNotStopNoSignalTimeout`（22 个测试全过）。
- **附加**：`tick` 每 5 秒写 `[state] presence=… smoothed=… lastSampleAge=…` 到日志，便于定位。
  已重建并重启 NearKey；17:39:27 日志显示 `[lock] manual lockScreen() = true`，确认锁屏私有 API 在 macOS 27.4 可用。
