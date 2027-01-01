<div align="center">

<img src="./Resources/icons/nearkey-badge.png" width="104" height="104" alt="NearKey App Icon" />

# NearKey 近钥

**Lightweight Native macOS Menu Bar Utility for BLE Proximity Lock & Optional Auto-Unlock**

<p>
  <strong>English</strong> &nbsp;·&nbsp; <a href="./README.zh-CN.md">简体中文</a>
</p>

<p>
  <a href="https://github.com/zxfccmm4/NearKey/releases"><img src="https://img.shields.io/github/v/release/zxfccmm4/NearKey?include_prereleases&style=flat-square&color=007AFF&label=Release" alt="Latest Release" /></a>
  <a href="https://github.com/zxfccmm4/NearKey/actions/workflows/release.yml"><img src="https://img.shields.io/github/actions/workflow/status/zxfccmm4/NearKey/release.yml?branch=main&style=flat-square&label=Build" alt="Build Status" /></a>
  <img src="https://img.shields.io/badge/macOS-14.0%2B%20%7C%20Tahoe%2026-1C1C1E?style=flat-square&logo=apple&logoColor=white" alt="macOS 14.0+ | Tahoe 26" />
  <img src="https://img.shields.io/badge/Rust%20%2B%20objc2-Native%20AppKit-DE5833?style=flat-square&logo=rust&logoColor=white" alt="Rust + objc2 AppKit" />
  <a href="./LICENSE"><img src="https://img.shields.io/badge/License-MIT-34C759?style=flat-square" alt="MIT License" /></a>
</p>

<p>
  <a href="#install">Install</a> &nbsp;·&nbsp;
  <a href="#features">Features</a> &nbsp;·&nbsp;
  <a href="#permissions">Permissions</a> &nbsp;·&nbsp;
  <a href="#architecture">Architecture</a> &nbsp;·&nbsp;
  <a href="#build-from-source">Build</a> &nbsp;·&nbsp;
  <a href="#security-notes">Security</a>
</p>

</div>

---

NearKey monitors Bluetooth Low Energy (BLE) advertisement signal strength (RSSI) from your **iPhone** or **Apple Watch** to tell whether you are at your desk — automatically locking your Mac when you walk away, waking the display when you return, and optionally typing your login password to unlock (**off by default**).

Written completely in **Rust + `objc2` native AppKit** (no WebView, no Swift runtime dependency) with a **macOS 26 Tahoe Liquid Glass** floating sidebar, solid dynamic content cards, and layered Icon Composer artwork (`Assets.car` + `AppIcon.icns`). The original Swift v0.1.0 baseline is preserved in git history (`2d838cb`).

<p align="center">
  <img src="./docs/assets/overview-dark.png" width="840" alt="NearKey macOS 26 Tahoe Overview Window (Dark Mode)" />
</p>

---

## Install

Download prebuilt macOS bundles from **[GitHub Releases](https://github.com/zxfccmm4/NearKey/releases)** — automatically built, signed (ad-hoc), verified, and published by GitHub Actions on every code push to `main` or `v*` tag:

| Platform | Architecture | Package | Notes |
| :--- | :--- | :--- | :--- |
| **macOS** | Apple Silicon (M1–M4) | `NearKey-<version>-macos-arm64.zip` | Unzip and move `NearKey.app` to `/Applications` |
| **macOS** | Intel (x86_64) | `NearKey-<version>-macos-x86_64.zip` | Unzip and move `NearKey.app` to `/Applications` |
| **Checksums** | All | `SHA256SUMS.txt` | Verify archive integrity with `shasum -a 256 -c` |

> [!TIP]
> **First launch & Gatekeeper**: Releases are ad-hoc signed (not notarized). If macOS warns on first launch, right-click `NearKey.app` → **Open**, or run:
> ```sh
> xattr -cr "/Applications/NearKey.app"
> ```

> [!NOTE]
> **Automatic release strategy**:
> - Pushing code to `main` publishes `v<Cargo.toml version>` as a formal release if that tag does not exist yet; subsequent code pushes to `main` update the rolling **`nightly`** pre-release.
> - Bumping `version` in `Cargo.toml` or pushing a `v*` tag automatically creates a new formal GitHub Release.

---

## Features

### Native macOS 26 Tahoe Interface
- **Proper Liquid Glass Layering**: Uses `NSGlassEffectView` exclusively on the control layer (floating concentric sidebar, toolbar status pill, popover surface), while content cards stay clean, opaque, appearance-adaptive `NSBox` surfaces — zero nested glass boxes. Automatically falls back to `NSVisualEffectView` on macOS 14–15.
- **Unified Toolbar & Capsule Controls**: Integrates an `NSToolbar` (`NSWindowToolbarStyleUnified`) so window traffic lights sit concentrically inside the floating sidebar corner; distance presets, quick actions, and status badges use capsule geometry.
- **Layered App Icon**: Built with Apple Icon Composer (`Resources/AppIcon.icon/`) and compiled into `Assets.car` + `AppIcon.icns`, adapting across **Default, Dark, Clear Light, Clear Dark, Tinted Light, and Tinted Dark** appearances.
- **Menu Bar Companion (`NSPopover`)**: Icon-only status bar item opening a compact popover showing presence state, device thumbnail, estimated distance, one-click **Lock Now**, **Pause / Resume**, recent event, and shortcuts to Settings, Wizard, and Quit.

<p align="center">
  <img src="./docs/assets/app-icon-appearances.png" width="760" alt="NearKey Layered App Icon Appearances on macOS 26" />
</p>

### Proximity Engine & Hysteresis (`nearkey-core`)
- **Pure-Logic Rust Core**: Zero macOS framework dependencies; covered by 22 deterministic unit tests (`RSSIWindow`, `ProximityEngine`, `ScreenLockEvaluator`).
- **Estimated Distance View**: Displays human-friendly estimated distance alongside a live visual zone bar (**Away / Lock Zone · Hysteresis Band · Unlock Zone**).
- **Presets & Calibration**: Switch between **Near (1 m)**, **Standard (3 m)**, and **Far (5 m)** presets, fine-tune unlock/lock thresholds, lock delay, no-signal timeout, smoothing window, and minimum confirm samples, or calibrate directly from the live signal.

### 5-Step Native Onboarding Wizard
1. **Welcome** — Device overview and local-only design summary.
2. **Bluetooth & Permissions** — Guided checks for Bluetooth, Accessibility, and Post Event Access.
3. **Keychain Password** — Optional Mac login password storage in macOS Keychain (`AfterFirstUnlockThisDeviceOnly`).
4. **Device Selection** — Scan nearby BLE advertisements and pick your target iPhone / Apple Watch.
5. **Distance Preset** — Choose Near / Standard / Far range and start monitoring.

### System Integration & Diagnostics
- **Launch at Login**: Native `SMAppService.mainApp` integration.
- **Wake Display on Proximity**: Triggers `IOPMAssertionDeclareUserActivity` when returning to your desk.
- **Instant Lock**: Calls `SACLockScreenImmediate` when walking away past the lock delay or clicking Lock Now.
- **Diagnostics & Logs**: Live permission checkmarks, diagnostic snapshot, and async rolling log output to `~/Library/Logs/NearKey/nearkey.log`.

---

## Permissions

| Permission | Required For | Notes |
| :--- | :--- | :--- |
| **Bluetooth** | Auto-lock & distance monitoring | Always required to scan nearby BLE advertisement RSSI |
| **Accessibility** | Optional auto-unlock | Locates the native `AXSecureTextField` on the lock screen |
| **Post Event Access** | Optional auto-unlock | Posts keystrokes directly to `loginwindow` PID via `CGEventPostToPid` |

---

## Architecture

| Layer | Implementation | Details |
| :--- | :--- | :--- |
| Core Logic | `crates/nearkey-core` | Pure Rust: `RSSIWindow`, `DistanceEstimate`, `ProximityEngine`, `ScreenLockEvaluator` |
| Desktop Host | `crates/nearkey-app` | Rust + `objc2` / `objc2-app-kit` / `objc2-foundation` / `objc2-quartz-core` |
| System Frameworks | Native macOS SDK | `AppKit`, `ApplicationServices`, `CoreBluetooth`, `CoreFoundation`, `CoreGraphics`, `IOKit`, `QuartzCore`, `Security`, `ServiceManagement` |
| CI / Releases | `.github/workflows/release.yml` | Builds `arm64` + `x86_64`, runs `nearkey-core` tests, verifies `codesign`, emits `SHA256SUMS.txt`, publishes GitHub Releases |

```text
NearKey/
├── Cargo.toml
├── .github/workflows/release.yml   # Automated macOS arm64/x86_64 build & GitHub Release workflow
├── crates/
│   ├── nearkey-core/               # Pure-logic crate (no macOS dependencies, 22 unit tests)
│   │   └── src/
│   │       ├── rssi.rs             # RSSIWindow + DistanceEstimate
│   │       ├── proximity.rs        # ProximityEngine + ProximityConfig + DistancePreset
│   │       └── screen_lock.rs      # ScreenLockEvaluator
│   └── nearkey-app/                # Rust + objc2 native AppKit application
│       ├── build.rs                # Links native macOS system frameworks
│       └── src/
│           ├── main.rs             # --version + NSApplication / AppDelegate
│           ├── coordinator.rs      # Single main-thread coordinator, timers, notifications
│           ├── ble_monitor.rs      # CoreBluetooth CBCentralManager + delegate
│           ├── login_item.rs       # SMAppService.mainApp launch at login
│           ├── keychain.rs         # Keychain (AfterFirstUnlockThisDeviceOnly)
│           ├── permissions.rs      # Bluetooth / Accessibility / Post Event checks & deep links
│           ├── screen_lock.rs      # CGSession + IOConsoleLocked dual-vote lock state
│           ├── unlock_target.rs    # loginwindow / PlatformSSO allowlist + AXSecureTextField
│           ├── unlock_controller.rs # Background event posting + main-queue dispatch_sync checks
│           ├── system_actions.rs   # SACLockScreenImmediate / IOPMAssertionDeclareUserActivity
│           ├── log.rs              # Async file logger (~/Library/Logs/NearKey/nearkey.log)
│           ├── settings.rs         # UserDefaults JSON store (nearkey.settings.v1)
│           ├── ui_helpers.rs       # Liquid Glass sidebar, solid cards, capsule controls, icon loader
│           ├── status_menu.rs      # Icon-only NSStatusItem + NSPopover
│           ├── settings_window.rs  # Dual-pane macOS 26 Settings window
│           └── onboarding_window.rs # 5-step native onboarding wizard
├── Resources/
│   ├── Info.plist
│   ├── AppIcon.icon/               # Apple Icon Composer layered icon source
│   ├── Assets.car                  # Compiled macOS 26 layered icon catalog
│   ├── AppIcon.icns                # Multi-resolution fallback icon (16–1024 px)
│   └── icons/                      # Offline device & UI icon assets
├── Scripts/
│   └── build-app.sh                # Release build, bundle assembly & ad-hoc signing
└── docs/
```

---

## Build from Source

Requirements: macOS 14.0+, Xcode Command Line Tools, and stable Rust (`cargo`).

```bash
# Run pure-logic unit tests
cargo test -p nearkey-core

# Build release bundle (add NEARKEY_ONLINE=1 if Cargo dependencies are not cached locally)
NEARKEY_ONLINE=1 ./Scripts/build-app.sh

# Launch menu bar app
open build/NearKey.app

# Open the Settings window directly, or print version
./build/NearKey.app/Contents/MacOS/NearKey --settings
./build/NearKey.app/Contents/MacOS/NearKey --version
```

`Scripts/build-app.sh` uses `--offline` by default for reproducible local builds and respects `NEARKEY_TARGET` (e.g. `aarch64-apple-darwin` or `x86_64-apple-darwin`).

---

## Security Notes

- **Targeted Keystroke Delivery**: Auto-unlock is **off by default**. When enabled, events are sent with `CGEventPostToPid(pid)` strictly to an allowlisted `loginwindow` (bundle ID + executable path, or optional Platform SSO host) after validating a native `AXSecureTextField`. Every character and Return re-checks the target; **2 consecutive failures automatically clear the saved password from Keychain**.
- **Thread-Safe AppKit Access**: Background unlock checks marshal `NSWorkspace.frontmostApplication` queries onto the main queue via `dispatch_sync_f`; lock-state polling reads CoreGraphics and IORegistry directly.
- **Threat Model & Status**: Passive BLE RSSI can be spoofed or affected by walls and bodies — treat NearKey as a **convenience utility, not a cryptographic security boundary**. Local releases are ad-hoc signed (not notarized); auto-unlock has not been end-to-end tested on a physical lock screen in CI.

---

## License

Released under the [MIT License](./LICENSE).
