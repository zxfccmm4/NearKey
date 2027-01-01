<div align="center">

<img src="./Resources/icons/nearkey-badge.png" width="104" height="104" alt="NearKey 应用图标" />

# NearKey 近钥

**轻量化原生 macOS 菜单栏工具：基于蓝牙信号实现离席自动锁屏与可选自动解锁**

<p>
  <a href="./README.md">English</a> &nbsp;·&nbsp; <strong>简体中文</strong>
</p>

<p>
  <a href="https://github.com/zxfccmm4/NearKey/releases"><img src="https://img.shields.io/github/v/release/zxfccmm4/NearKey?include_prereleases&style=flat-square&color=007AFF&label=Release" alt="Latest Release" /></a>
  <a href="https://github.com/zxfccmm4/NearKey/actions/workflows/release.yml"><img src="https://img.shields.io/github/actions/workflow/status/zxfccmm4/NearKey/release.yml?branch=main&style=flat-square&label=Build" alt="Build Status" /></a>
  <img src="https://img.shields.io/badge/macOS-14.0%2B%20%7C%20Tahoe%2026-1C1C1E?style=flat-square&logo=apple&logoColor=white" alt="macOS 14.0+ | Tahoe 26" />
  <img src="https://img.shields.io/badge/Rust%20%2B%20objc2-Native%20AppKit-DE5833?style=flat-square&logo=rust&logoColor=white" alt="Rust + objc2 AppKit" />
  <a href="./LICENSE"><img src="https://img.shields.io/badge/License-MIT-34C759?style=flat-square" alt="MIT License" /></a>
</p>

<p>
  <a href="#安装下载">安装下载</a> &nbsp;·&nbsp;
  <a href="#核心功能">核心功能</a> &nbsp;·&nbsp;
  <a href="#权限说明">权限说明</a> &nbsp;·&nbsp;
  <a href="#架构目录">架构目录</a> &nbsp;·&nbsp;
  <a href="#源码构建">源码构建</a> &nbsp;·&nbsp;
  <a href="#安全与线程安全说明">安全说明</a>
</p>

</div>

---

NearKey 近钥监听你的 **iPhone** 或 **Apple Watch** 的蓝牙低功耗（BLE）广播信号强度（RSSI），判断你是否在桌前：走开自动锁屏、回来自动唤醒显示器，并可选自动输入登录密码解锁（**默认关闭**）。

本项目采用 **全量 Rust + `objc2` 原生 AppKit** 编写（零 WebView、零 Swift 运行时依赖），界面遵循 **macOS 26 Tahoe（Liquid Glass）** 官方分层规范，配有悬浮同心玻璃侧栏、动态浅/深色实体内容卡片及 Icon Composer 多层图标（`Assets.car` + `AppIcon.icns`）。原 Swift v0.1.0 基线保留在 git 历史 `2d838cb` 中。

<p align="center">
  <img src="./docs/assets/overview-dark.png" width="840" alt="NearKey macOS 26 Tahoe 概览窗口（深色模式）" />
</p>

---

## 安装下载

前往 **[GitHub Releases](https://github.com/zxfccmm4/NearKey/releases)** 下载预编译安装包（每次代码推送到 `main` 或打 `v*` 标签，GitHub Actions 均会自动构建、测试、签名校验并发布）：

| 平台 | 架构 | 安装包 | 说明 |
| :--- | :--- | :--- | :--- |
| **macOS** | Apple Silicon (M1–M4) | `NearKey-<version>-macos-arm64.zip` | 解压后将 `NearKey.app` 拖入「应用程序」打开 |
| **macOS** | Intel (x86_64) | `NearKey-<version>-macos-x86_64.zip` | 同上 |
| **校验文件** | 全部 | `SHA256SUMS.txt` | 可通过 `shasum -a 256 -c SHA256SUMS.txt` 校验完整性 |

> [!TIP]
> **首次打开提示**：预编译包采用本地 ad-hoc 签名（未做 Apple 公证）。如遇 Gatekeeper 拦截，右键 `NearKey.app` → **打开**，或在终端执行：
> ```sh
> xattr -cr "/Applications/NearKey.app"
> ```

> [!NOTE]
> **自动发版规则**：
> - 向 `main` 推送代码时，若 `v<Cargo.toml 版本号>` 尚未发布，自动创建该正式 Release；后续代码推送会自动更新 **`nightly`** 预发布版本。
> - 修改 `Cargo.toml` 中的 `version` 并推送，或直接推送 `v*` 标签，即自动发布新的正式 Release。

---

## 核心功能

### 原生 macOS 26 Tahoe 界面
- **正确的 Liquid Glass 分层**：仅在控制层（悬浮同心圆角侧栏、顶栏状态胶囊、菜单栏 Popover）使用 `NSGlassEffectView`；右侧内容区卡片回归自适应浅/深色的实体 `NSBox`，无玻璃框套玻璃框。macOS 14–15 自动降级为 `NSVisualEffectView`。
- **统一工具栏与胶囊控件**：挂载 `NSToolbar`（`NSWindowToolbarStyleUnified`），红黄绿按钮精准内收进悬浮侧栏左上角；距离预设、校准按钮与状态标签统一胶囊造型。
- **Icon Composer 多层图标**：`Resources/AppIcon.icon/` 编译生成 `Assets.car` 与 `AppIcon.icns` 回退，原生适配 **默认 / 深色 / 透明浅色 / 透明深色 / 着色浅色 / 着色深色** 6 种系统外观。
- **菜单栏 Popover**：纯图标状态栏入口，展开即可查看在场状态、设备缩略图、估算距离与最近事件，并支持一键锁定、暂停/恢复监测及快速打开设置或向导。

<p align="center">
  <img src="./docs/assets/app-icon-appearances.png" width="760" alt="NearKey 多层 AppIcon 在 macOS 26 下的 6 种外观" />
</p>

### 距离区间与防抖引擎（`nearkey-core`）
- **纯逻辑核心 crate**：无 macOS 平台依赖，内置 22 个单元测试覆盖 `RSSIWindow`、`ProximityEngine` 与 `ScreenLockEvaluator`。
- **估算距离可视化**：主界面以估算距离为主读数，配合实时区间条（离开锁定区 / 滞回防抖带 / 靠近解锁区）。
- **预设与一键校准**：支持 **近（1 m）/ 中（3 m）/ 远（5 m）** 预设、解锁/锁定阈值滑杆、锁定延迟、无信号超时、平滑窗口、最少确认样本调整，以及「用当前信号校准」。

### 5 步原生配置向导
1. **欢迎** → 2. **蓝牙与系统权限** → 3. **保存 Mac 登录密码至钥匙串（可选）** → 4. **选择蓝牙设备** → 5. **选择距离预设**。

### 系统集成与运行诊断
- **登录时自动启动**：基于 `SMAppService.mainApp`。
- **靠近唤醒显示器**：回到桌前时通过 `IOPMAssertionDeclareUserActivity` 点亮屏幕。
- **立即锁屏**：调用 `SACLockScreenImmediate` 执行即时锁定。
- **诊断与日志**：实时权限状态检测、诊断快照及异步写入 `~/Library/Logs/NearKey/nearkey.log`。

---

## 权限说明

| 权限 | 用途 | 是否必需 |
| :--- | :--- | :--- |
| **蓝牙** | 扫描附近设备广播 RSSI，实现离席锁屏与测距 | 必需 |
| **辅助功能** | 定位原生锁屏界面的 `AXSecureTextField` 密码框 | 仅开启自动解锁时需要 |
| **Post Event Access** | 通过 `CGEventPostToPid` 向 `loginwindow` 定向投递按键 | 仅开启自动解锁时需要 |

---

## 架构目录

```text
NearKey/
├── Cargo.toml
├── .github/workflows/release.yml   # macOS arm64/x86_64 自动打包与 Release 发布工作流
├── crates/
│   ├── nearkey-core/               # 纯逻辑 crate（无 macOS 依赖，22 个单测）
│   │   └── src/
│   │       ├── rssi.rs             # RSSIWindow + DistanceEstimate
│   │       ├── proximity.rs        # ProximityEngine + ProximityConfig + DistancePreset
│   │       └── screen_lock.rs      # ScreenLockEvaluator
│   └── nearkey-app/                # Rust + objc2 原生 AppKit 应用
│       ├── build.rs                # 链接 macOS 系统框架
│       └── src/
│           ├── main.rs             # --version + NSApplication/AppDelegate
│           ├── coordinator.rs      # 主线程单一协调器 + 定时器 + Notification 监听
│           ├── ble_monitor.rs      # CoreBluetooth CBCentralManager + delegate
│           ├── login_item.rs       # SMAppService.mainApp 开机自启
│           ├── keychain.rs         # Keychain (AfterFirstUnlockThisDeviceOnly)
│           ├── permissions.rs      # 蓝牙 / 辅助功能 / Post Event 检测与跳转
│           ├── screen_lock.rs      # CGSession + IOConsoleLocked 双票判定
│           ├── unlock_target.rs    # loginwindow / PlatformSSO 白名单 + AXSecureTextField
│           ├── unlock_controller.rs # 后台投递 + 主队列 dispatch_sync 复检
│           ├── system_actions.rs   # SACLockScreenImmediate / IOPMAssertionDeclareUserActivity
│           ├── log.rs              # ~/Library/Logs/NearKey/nearkey.log 异步追加
│           ├── settings.rs         # UserDefaults JSON (nearkey.settings.v1)
│           ├── ui_helpers.rs       # 悬浮玻璃侧栏、实体白/深色卡、胶囊控件、图标加载器
│           ├── status_menu.rs      # 纯图标 NSStatusItem + NSPopover
│           ├── settings_window.rs  # macOS 26 双栏原生设置窗口
│           └── onboarding_window.rs # 原生 5 步配置向导
├── Resources/
│   ├── Info.plist
│   ├── AppIcon.icon/               # Icon Composer 多层图标源文件
│   ├── Assets.car                  # 编译后的多层图标资源目录
│   ├── AppIcon.icns                # 16–1024 px 多分辨率回退图标
│   └── icons/                      # 随包离线设备与界面图标
├── Scripts/
│   └── build-app.sh                # Release 构建、组包与 ad-hoc 签名
└── docs/
```

---

## 源码构建

环境要求：macOS 14.0+、Xcode Command Line Tools 与 Rust 稳定版（`cargo`）。

```bash
# 运行纯逻辑单元测试
cargo test -p nearkey-core

# 构建 release 应用包（首次未缓存依赖时加 NEARKEY_ONLINE=1）
NEARKEY_ONLINE=1 ./Scripts/build-app.sh

# 启动菜单栏应用
open build/NearKey.app

# 直接打开设置窗口或查看版本
./build/NearKey.app/Contents/MacOS/NearKey --settings
./build/NearKey.app/Contents/MacOS/NearKey --version
```

`Scripts/build-app.sh` 默认带 `--offline` 便于本地离线复现，同时支持通过 `NEARKEY_TARGET` 指定目标架构（如 `aarch64-apple-darwin` 或 `x86_64-apple-darwin`）。

---

## 安全与线程安全说明

- **定向投递与自动清除**：自动解锁**默认关闭**。启用后通过 `CGEventPostToPid(pid)` 仅向严格校验过 `bundleID` + 可执行文件路径的 `loginwindow`（可选 Platform SSO）且确认处于原生 `AXSecureTextField` 时投递，每字符前及 Return 前均复检；连续失败 **2 次自动清除钥匙串密码**。
- **线程安全**：后台解锁线程查询 `NSWorkspace.frontmostApplication` 一律经 `dispatch_sync_f` 切回主队列执行；锁屏状态轮询直接读取 CoreGraphics + IORegistry。
- **风险与现状**：纯被动 BLE RSSI 易受遮挡且不防信号伪造，仅作便利工具而非安全边界。发行包未做 Apple 公证，CI 未覆盖真实物理锁屏端到端解锁测试。

---

## 开源协议

基于 [MIT License](./LICENSE) 发布。
