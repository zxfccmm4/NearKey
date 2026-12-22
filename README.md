# NearKey 近钥（Rust + objc2 原生 AppKit）

一个 macOS 菜单栏小工具：用 iPhone / Apple Watch 的 BLE 广播信号强度（RSSI）判断你在不在桌前——
走开自动锁屏，回来时（可选）替你输登录密码解锁。

本项目已完成 **全量 Rust + `objc2` 原生 AppKit 重写**（原 Swift v0.1.0 基线保留在 git 历史 `2d838cb` 中），
零 WebView、零 Swift 运行时依赖，保持轻量化原生体验。

> 状态：`nearkey-core` 22 个单测全过，`nearkey-app` 离线 release 构建 0 error / 0 warning，
> `Scripts/build-app.sh` 产出 `build/NearKey.app`。仅做本地开发/自用；未做公证；
> 未在真实锁屏上做过端到端解锁验证。

## 快速开始

```bash
cd nearkey
cargo test -p nearkey-core    # 22 个纯逻辑单测
./Scripts/build-app.sh        # -> build/NearKey.app
open build/NearKey.app
```

首次启动会自动打开 **5 步原生 AppKit 配置向导**：
1. 蓝牙 → 2. 辅助功能 + Post Event 权限 → 3. 保存 Mac 登录密码到钥匙串 → 4. 选设备 → 5. 选距离预设。

之后：点击菜单栏图标可看 `在场 / 离开 / 平滑 RSSI / 最近事件`；`设置…`（⌘,）里可管理：
- **开机自启**（`SMAppService.mainApp`）与靠近唤醒显示器
- 设备扫描选择与阈值滑杆、「用当前 RSSI 一键校准」
- 时间参数（锁定延迟 / 无信号超时 / 平滑窗口 / 最少确认样本）
- 自动解锁（**默认关闭**）、Keychain 密码管理、Platform SSO 开关
- 实时权限状态（蓝牙 / 辅助功能 / Post Event）与诊断快照

## 架构目录

```
nearkey/
├── Cargo.toml
├── crates/
│   ├── nearkey-core/            # 纯逻辑 crate（无 macOS 依赖，22 个单测）
│   │   └── src/
│   │       ├── rssi.rs          # RSSIWindow + DistanceEstimate
│   │       ├── proximity.rs     # ProximityEngine + ProximityConfig + DistancePreset
│   │       └── screen_lock.rs   # ScreenLockEvaluator
│   └── nearkey-app/             # Rust + objc2 原生 AppKit 应用
│       └── src/
│           ├── main.rs          # --version + NSApplication/AppDelegate
│           ├── coordinator.rs   # 主线程单一协调器 + 定时器 + 精确中心 Notification 监听
│           ├── ble_monitor.rs   # CoreBluetooth CBCentralManager + delegate
│           ├── login_item.rs    # SMAppService.mainApp 开机自启
│           ├── keychain.rs      # Keychain (AfterFirstUnlockThisDeviceOnly)
│           ├── permissions.rs   # 蓝牙 / 辅助功能 / Post Event 检测与跳转
│           ├── screen_lock.rs   # CGSession + IOConsoleLocked 双票判定
│           ├── unlock_target.rs # loginwindow / PlatformSSO 白名单 + AXSecureTextField
│           ├── unlock_controller.rs # 后台投递 + 主队列 dispatch_sync 复检
│           ├── system_actions.rs # SACLockScreenImmediate / IOPMAssertionDeclareUserActivity
│           ├── log.rs           # ~/Library/Logs/NearKey/nearkey.log 异步追加
│           ├── settings.rs      # UserDefaults JSON (nearkey.settings.v1)
│           ├── ui_helpers.rs    # 圆角卡片 / 自适应语义颜色 / 布局组件
│           ├── status_menu.rs   # NSStatusItem + 动态 SF Symbol 菜单
│           ├── settings_window.rs # 原生设置窗口
│           └── onboarding_window.rs # 原生 5 步向导窗口
├── Resources/Info.plist
├── Scripts/build-app.sh
└── docs/
```

## 安全与线程安全说明

- 解锁链采用 `CGEventPostToPid(pid)` 定向投递到精确白名单（`bundleID` + 可执行文件路径）的 `loginwindow`（可选 PlatformSSO），校验原生 `AXSecureTextField`，每字符前及 Return 前均复检；连续 2 次失败自动删除已存密码。
- 后台投递期间所有 `NSWorkspace.frontmostApplication` 查询均通过 `dispatch_sync_f` 切回主队列执行，不在后台线程访问 AppKit；解锁成功轮询直接读 CoreGraphics + IORegistry。
- 纯被动 BLE RSSI 方案不防信号伪造，仅作便利工具，不是安全边界。
