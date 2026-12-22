# NearKey 设计

> 近钥 v0.1 · 2026-12-21

## 1. 定位

**NearKey** 是一个原生 macOS 菜单栏小工具：用 iPhone / Apple Watch（或任何 BLE 设备）的广播信号强度（RSSI）
判断你离桌子的远近，远了锁屏，回来时（可选）替你输入登录密码解锁。

它不是 BLEUnlock 的 fork，也不照抄它的实现：我们**重写了一个可测试的 core**，并把 BLEUnlock 的
公开 issue / PR 当作需求库。逐条依据见 [bleunlock-review.md](bleunlock-review.md)。

**v0.1 的三个设计原则**

1. **安全优先**（对比 BLEUnlock #182）：自动解锁默认关闭；解锁事件必须定向投递给已验明的 `loginwindow`；
   每一字符前复检；宁可不做，不可错敲。
2. **抗误判**（对比 BLEUnlock #183/#186/#189）：一切决策只看平滑后的 RSSI，并要求连续多个样本；
   必须「离开 → 再靠近」才允许解锁。
3. **说人话的易用性**（对比 BLEUnlock 的菜单栏菜单）：首次向导、真正的设置窗口、实时状态、当前 RSSI 一键校准。

## 2. 模块图

```
                     ┌──────────────────────────────┐
                     │  NearKeyCore (pure, tested)  │
                     │  RSSIWindow                  │
                     │  ProximityEngine (state machine) │
                     │  ScreenLockEvaluator         │
                     │  DistanceEstimate/Preset     │
                     └────────────┬─────────────────┘
                                  │ events / counts
 ┌──────────────┐   RSSI   ┌──────┴──────────┐ events ┌────────────────┐
 │ BLEMonitor   │─────────►│ AppCoordinator  │───────►│ SystemActions  │
 │ (CoreBluetooth)│        │ (owns model)    │        │ lockScreen()   │
 └──────────────┘          └──────┬──────────┘        │ wakeDisplay()  │
                                  │                   └────────────────┘
                    ┌─────────────┼──────────────┐
                    ▼             ▼              ▼
             StatusMenu    SettingsView    OnboardingView
             (NSStatusItem) (SwiftUI)       (SwiftUI)
                                  │
                                  ▼
                       UnlockController (安全解锁)
                       ├─ ScreenLockProbe (3 票判定)
                       ├─ UnlockTargetResolver (loginwindow only)
                       ├─ AXUIElement 焦点 == AXSecureTextField
                       └─ CGEvent.postToPid + 逐字符复检
```

## 3. Core 状态机（ProximityEngine）

`ProximityEngine` 是一个**无时钟、无 I/O 的纯 struct**，输入是 `(rssi: Int, time: TimeInterval)`，
输出是 `[ProximityEvent]`；测试可以直接用虚拟时间驱动。

### 3.1 配置与默认值（ProximityConfig）

| 字段 | 默认 | 含义 |
|---|---:|---|
| `unlockRSSI` | **−60 dBm** | 平滑 RSSI ≥ 它 → 认定「靠近」的候选 |
| `lockRSSI` | **−80 dBm** | 平滑 RSSI ≤ 它 → 开始离开计时 |
| `lockDelay` | **5 s** | 连续弱信号持续这么久才 `away (rssi)` |
| `noSignalTimeout` | **30 s** | 这么久没任何合法样本 → `away (timeout)` |
| `smoothingWindow` | **5** | 滚动平均窗口长度 |
| `minimumUnlockSamples` | **4** | 连续达到 unlock 阈值的平滑样本数 |

`ProximityConfig.isValid` 强制 `lockRSSI < unlockRSSI`（中间为滞回带）、各项范围。
`DistancePreset` 三档：近 1m −52/−68、中 3m −60/−80（默认）、远 5m −68/−85。
**这些只是起点**：设置窗口可「用当前平滑 RSSI 设为 unlock / lock 阈值」。

### 3.2 转移表

状态：`unknown`（初始） → `near` ↔ `away`；`away` 可由 `rssi` / `timeout` / `bluetoothOff` 进入。

| 当前状态 | 输入 | 条件 | 结果 |
|---|---|---|---|
| `unknown` / `away` | `ingest` | 平滑 RSSI ≥ unlock，且**连续** `minimumUnlockSamples` 次 | `near`，发 `.becameNear(…, isReacquisition: state==away)` |
| `unknown` / `away` | `ingest` | 平滑 RSSI ≥ unlock 但连续次数不足 | 留在原状态（累加计数） |
| `unknown` / `away` | `ingest` | 平滑 RSSI < unlock | 计数清零 |
| `near` | `ingest` | 平滑 RSSI ≤ lock | 开始 `weakSince` 计时（重复触发不重置） |
| `near` | `ingest` | 之前 weak、又回到 > lock | `weakSince = nil`（抖动取消） |
| `near` | `ingest` | 弱信号已持续 ≥ `lockDelay` | `away`，发 `.becameAway(.rssi, …)` |
| `near` | `tick` | `weakSince` 已 ≥ lockDelay（没新样本也会到期） | `away`，发 `.becameAway(.rssi, …)` |
| `near` | `tick` | 无样本已 ≥ `noSignalTimeout` | `away`，发 `.becameAway(.timeout, nil)` |
| `near` | `bluetoothUnavailable` | — | `away`，发 `.becameAway(.bluetoothOff, nil)` |
| `unknown` | `bluetoothUnavailable` | — | `away`，**不发事件**（不把「蓝牙还没开」当成「你走了」去锁你屏） |
| `near` | `ingest` | 无效 RSSI（127/0/−127） | 忽略，不改变任何状态 |

要点：
- `isReacquisition == true` 只在 `away → near` 时为 true。协调器**只有**在 `unlockEligible`
  且用户开启 `autoUnlockEnabled` 时才发起自动解锁；`unknown → near` 只唤醒显示器，不解锁。
  **`unlockEligible` 只在 `.rssi`（阈值判定）的 becameAway 上置位**（或手动锁定）；`.timeout` 只锁不 arm，
  `.bluetoothOff` 既不锁屏也不 arm（它不是「你走了」的判定）。
- 平滑窗口**永不清空**（除换配置/bluetooth 变化/显式 reset）：BLEUnlock 的 `latestRSSIs.removeAll()`
  正是 #183 说的「判定抖动」来源。
- `tick(at:)` 每秒由 app 层的 Timer 调用：`lockDelay` 和 `noSignalTimeout` 都可在无新样本时兑现。

### 3.3 RSSI 管道（RSSI.swift）

```
raw Int ──isValid?──► RSSIWindow(capacity=5) 滚动平均 ──roundedMean──► ProximityEngine
```
- `RSSI.isValid`: 只在 `-126...-1` 为真；CoreBluetooth 的 127 哨兵与 0 直接丢弃。
- 平均用整数累加 / 定长环；没有 Accelerate 依赖。
- `DistanceEstimate` 用 log-distance 公式 `d = 10^((txPower−RSSI)/(10·n))`（默认 txPower −59，n 2.0）
  **仅用于 UI 的「≈3.1 m」提示**，不参与锁定/解锁判定（会被身体/桌子挡住影响，没意义）。

## 4. 安全解锁链（UnlockController）

触发：`ProximityEngine` 发出 `becameNear(isReacquisition: true)` 且 `unlockEligible && settings.autoUnlockEnabled`。

**前置闸门（主线程，全部通过才进后台投递）**

1. `AXIsProcessTrusted()`（辅助功能）→ 否则 `.skipped("缺少「辅助功能」权限")`
2. `CGPreflightPostEventAccess()`（macOS 10.15+ 的独立 Post Event 权限，#197）→ 否则 skipped
3. Keychain 里读得到非空登录密码 → 否则 skipped
4. `ScreenLockProbe.isLockedForSafety() == true`（见 §5）→ 否则 skipped
5. `UnlockTargetResolver.current()`：前台进程 bundle id + 可执行文件完整路径**精确匹配**白名单
   （`com.apple.loginwindow` ↔ `/System/Library/CoreServices/loginwindow.app/Contents/MacOS/loginwindow`；
   可选的 PlatformSSO agent，默认关）→ 否则 skipped
6. 该 pid 的 `AXFocusedUIElement` 的 role=`AXTextField` **且** subrole=`AXSecureTextField` → 否则 skipped

**逐字符投递（后台队列）**

```
for unit in password.utf16:
    guard ScreenLockProbe.isLockedForSafety()          // 屏幕仍锁
    guard target pid still frontmost & whitelisted    // 目标没变
    guard focused element still the same AXSecureTextField  // 焦点没变
    send CGEvent(keyDown/keyUp).keyboardSetUnicodeString([unit]).postToPid(pid)
    usleep(12ms)
send Return (virtualKey 0x24, keyDown+keyUp, postToPid)
poll ScreenLockState every 150ms 最多 3 秒：真的变成 unlocked 才算 success
```

- **绝不用 `CGEvent.post(tap: .cghidEventTap)` 全局投递**（BLEUnlock #182 的根因）。
- 任何一次复检失败立刻 `failed("…已中止")`，不补发。
- 最后一个字符之后、**按 Return 之前**再复检一次同样的三条件（防「最后一瞬解锁/焦点切走」）；
- 同一时刻只允许一次 `attemptUnlock`（`attemptInFlight` 互斥，主线程）；防两个投递交叉导致双份密码。
- 失败计数：`consecutiveFailures` 达 2 → `keychain.deletePassword()`、`model.hasPassword=false`、
  界面显示「连续 2 次失败，已清除保存的密码」。
- 成功也会 `unlockEligible = false`，并监听 `com.apple.screenIsUnlocked` 通知：用户手动解锁（Touch ID / Watch）→ 复位。
- 重新保存密码会 `resetFailureCount()`（否则旧失败计数会立刻把新密码删掉）。

## 5. macOS 27 的锁屏判定（ScreenLockProbe）

顺序：

1. `CGSessionCopyCurrentDictionary()` → 必须是**当前 uid**（`kCGSSessionUserIDKey == getuid()`）、
   **在控制台**（`kCGSSessionOnConsoleKey == true`）、**登录已完成**（`kCGSessionLoginDoneKey == true`）；
   任一项不成立 → **unknown**（nil）
2. 两个互相独立的锁信号：
   - 旧：`CGSSessionScreenIsLocked`（`NSNumber.boolValue`）
   - 新：IORegistry 根节点属性 `IOConsoleLocked`（`IORegistryEntryCreateCFProperty(root, "IOConsoleLocked")`）
   - 二者都有且不一致 → **unknown**（绝不授权输入）
   - 返回 `consoleLocked ?? legacy`
3. 弱兜底：evaluator 为 nil 且前台是 `com.apple.loginwindow` / PlatformSSO agent → 仅 UI 展示的
   `isLocked` 显示 true；**授权用的 `isLockedForSafety()` 只看 authoritative 的 ScreenLockEvaluator 结果**，nil 不放行。

纯逻辑放 `NearKeyCore.ScreenLockEvaluator.evaluate(session:consoleLocked:userID:)`，单测覆盖：
双 true、只有 IOConsoleLocked、冲突 nil、错用户/不在控制台/未登录 nil、双 false。

## 6. 易用性设计（直接回应 bleunlock-review §4）

### 6.1 首次向导（OnboardingView，5 步）

1. **打开蓝牙** → 显示 `CBCentralManager.authorization` 的状态 + 「请求/重试」按钮
2. **辅助功能 + Post Event 权限** → 两个按钮直接打开对应系统设置 pane；实时 ✓/✗
3. **保存登录密码** → 安全输入框 → Keychain（`AfterFirstUnlockThisDeviceOnly`）
4. **选择设备** → 按 RSSI 降序的扫描列表（名称 / dBm / 选择）
5. **距离预设** → 近中远三选一

完成即记 `onboardingCompleted = true`；菜单「首次配置向导…」随时可重入。
设置窗口的「权限」区同样把三项状态做成 ✓/✗ + 「去授权」。

### 6.2 设置窗口（SettingsView）

| 区域 | 内容 |
|---|---|
| 当前状态 | 在场状态 / 平滑 RSSI / 估算距离 / 最近事件 / 最近解锁结果 / 锁屏判定快照 |
| 设备 | 当前设备、清除、按 RSSI 排序的扫描列表 |
| 距离与阈值 | 3 个预设按钮；unlock / lock 两条 Slider + 「用当前 RSSI 设为…」；结果即时校验 |
| 时间 | lockDelay / noSignalTimeout / smoothingWindow / minimumUnlockSamples 的 Stepper |
| 解锁（默认关） | autoUnlock 开关、wakeOnProximity、密码输入/清除、allowPlatformSSO |
| 权限 | 蓝牙 / 辅助功能 / Post Event 的 ✓✗ + 去授权 |
| 诊断 | 日志路径、screenLock 快照文字、三个权限项+密码的 ✓✗ |

### 6.3 菜单栏与菜单（StatusMenuController）

- 图标随状态变：`lock.circle`（未知）/ `lock.open.fill`（在场）/ `lock.fill`（离开）/ `pause.circle`（暂停）
- 菜单顶部三行不可点信息：`NearKey · 在场`、`设备：iPhone`、`平滑 -62 dBm（原始 -58） · 最近事件：靠近`
- 动作：立即锁定、暂停/恢复监测、设置…、首次配置向导…、退出

## 7. 设置存储

- `UserDefaults` key `nearkey.settings.v1` → `StoredSettings` JSON：
  `selectedDeviceID`（CBPeripheral UUID string）、`selectedDeviceName`、`proximity: ProximityConfig`、
  `autoUnlockEnabled=false`、`wakeOnProximity=true`、`onboardingCompleted=false`、`allowPlatformSSO=false`
- Keychain：`kSecClassGenericPassword`，service `com.steve.nearkey.unlock`，account `NSUserName()`，
  `kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly`。绝不写日志。

## 8. 日志

`~/Library/Logs/NearKey/nearkey.log`（JSON 不敏感、单行：ISO8601 + [category] message）。
事件：app start/terminate、presence 状态切换、lockScreen 结果、unlock 每次 skip/fail/success 的原因、
settings 改动、keychain 保存/删除。**不含密码。**

## 9. 已知不足 / v0.2 路线

- 只支持单设备（`#200` 的 AND/OR 多设备规则未做）
- 只有被动扫描（BLEUnlock 的 Passive Mode）；无主动连接 readRSSI 模式
- 无 Wi-Fi 规则（#202 `CLNetworkInfo` 要 Location 权限）
- 无媒体暂停 / 屏保锁屏 / 外部脚本
- 无 iPhone 端加密 BLE（Yado 的 USB 配对 + HMAC 挑战）——这是解决 BLE RSSI 可伪造的唯一正路
- 无自动更新 / 多语言
- 未接 UI 自动化测试（随包只做 build + core 单测）
