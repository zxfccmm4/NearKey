# BLEUnlock 评估：易用性 & 新版 macOS 适配（NearKey 的设计起点）

> 评估时间：2026-12-21
> 对象：`ts1/BLEUnlock`（master `2eeb35d`，2024-03-12，最后一次推送 2024-07-12）
> 证据：仓库源码 + 公开 issue / PR 快照 + 作者的 README + Yado 的官方博客

这份文档不是竞品吐槽，而是把 **BLEUnlock 已经踩过的坑** 逐条变成 NearKey 的设计输入：
每一条都能在上游找到证据，每一条 NearKey 都有一个对应的落点（或明确的「本版不做」）。

---

## 0. 一句话结论

BLEUnlock 证明了「BLE 接近 → 锁屏/解锁」这条路走得通，但它的**交互模型停留在 2019 年**（纯菜单栏、无向导、无状态反馈），
并且**只在 macOS 27 之前成立**：新系统把锁屏状态判断和事件投递权限都换了玩法。
NearKey 的起点不是把 BLEUnlock 重写一遍，而是：**先修好适配与安全，再用向导 + 设置窗口 + 实时状态把易用性补齐**。

---

## 1. 适配类问题（macOS 26 / 27 的「直接不能用」）

### 1.1 锁屏状态只靠一个 key，macOS 27 上失效

- **BLEUnlock 现状**：`isScreenLocked()` 只读 `CGSessionCopyCurrentDictionary()["CGSSessionScreenIsLocked"]`。
- **证据**：Issue #193「BLEUnlock issues with macOS Golden Gate 27.0」——升级 27.0 后 iPhone 就在手边也不解锁。
  PR #195 的修复说明：macOS 27 上 `CGSSessionScreenIsLocked` 可能缺席，需要 **`IOConsoleLocked`** 兜底。
- **NearKey 做法**：`ScreenLockEvaluator` 三层判定：
  1. `CGSessionCopyCurrentDictionary()` 必须属于**当前用户**（`kCGSSessionUserIDKey == getuid()`）、
     在控制台上（`kCGSSessionOnConsoleKey == true`）、已登录完成（`kCGSessionLoginDoneKey == true`）；
  2. 同时读旧的 `CGSSessionScreenIsLocked` 和 IORegistry 根节点的 `IOConsoleLocked`；
  3. 两者**冲突（一个 true 一个 false）就返回 unknown**，不知道就别按键。

### 1.2 macOS 27 的锁屏界面换了「主人」

- **证据**：PR #195——macOS 27 上部分 Mac 的锁屏密码 UI 由 `com.apple.PlatformSSO.PlatformSSOUIAgent` 托管，不再是 `com.apple.loginwindow`。
- **NearKey 做法**：`UnlockTargetResolver` 只认**白名单内的 bundle id + 可执行文件完整路径** 的进程
  （默认只允许 classic `loginwindow`，Platform SSO 为显式开启项；还要校验 Apple 签名）。
  永远不用「当前前台是谁就发给谁」。

### 1.3 权限模型变了：Accessibility 之外还有独立的「Post Event Access」

- **证据**：Issue #197「macOS 27.3: proximity wakes the display, but no keyboard permission prompt appears」——
  `Event-posting permission requested: immediateResult=false`，无可见系统提示；
  PR #198 为此加了持久的「Unlock Permissions…」入口和引导。
- **NearKey 做法**：权限面板**分开检测**
  `AXIsProcessTrusted()` 与 `CGPreflightPostEventAccess()`（10.15+），
  缺失时给**一条明确的修复路径**（打开哪个系统设置面板、点哪个开关），
  不反复弹系统 prompt、不静默跳过。

### 1.4 新 SDK 装不下旧部署目标

- **证据**：PR #195/#198 的验证记录均提到 Xcode 27 已不接受项目原有的 `MACOSX_DEPLOYMENT_TARGET=10.13`，需 `12.0`。
- **NearKey 做法**：`Package.swift` 最低 macOS 14（只支持有 CoreBluetooth 的现代 Mac，减少历史包袱），
  开发机 macOS 27.4 / Swift 6.4.2 实测可编译。

### 1.5 可选功能在 Tahoe 上静默失效

- **证据**：Issue #174（macOS Tahoe 上「Pause playback when locked」不起作用）、#169（锁屏关屏后屏幕不再亮）。
- **NearKey 做法**：v0.1 只保留**验证链最短**的能力：锁屏、解锁、唤醒显示器、提示音/通知。
  「暂停播放」「屏保锁屏」等易碎的周边功能不抄，留作 v0.2 的明确条目（见 `roadmap` 段落）。

---

## 2. 安全类问题（不是小问题，是必须默认修掉的）

### 2.1 全局注入 + 只检查一次 → 密码会被敲进别的窗口

- **证据**：Issue #182「App exposes password -- significant security problem」。
  描述：`tryUnlockScreen()` 只检查一次 `isScreenLocked()`，等 0.5 秒后从 Keychain 取密码，
  然后用 `CGEvent(...).post(tap: .cghidEventTap)` **往系统全局事件流** 发字符；
  如果这期间被 Apple Watch / Touch ID 解锁，密码就落进当时有焦点的聊天框或终端。
  评论里的代码定位与此一致。
- **NearKey 做法**（`UnlockController` 的硬性约束，缺一不可）：
  1. 不用 `.cghidEventTap`，用 **`CGEvent.postToPid(pid)` 定向投递**给白名单里的 `loginwindow`；
  2. 先做安全前置：屏幕锁定 == true（三层判定）、前台是 loginwindow、焦点元素是 `AXTextField` 的
     `AXSecureTextField` 子角色、且焦点元素**在投递期间保持同一个**；
  3. **每敲一个字符之前**重新校验以上条件，任何一项变化立刻中止（不补发、不重试剩余字符）；
  4. 发送完轮询是否真的解开了；**连续 2 次失败就删除 Keychain 里保存的密码**（防反复撞锁屏）；
  5. 自动解锁默认关闭（显式开启），并注明「同 Apple Watch 解锁一样，近距离即视为本人」的固有边界。

### 2.2 BLE 广播没有加密，RSSI 逼近可以被中继/伪造

- 这是所有**纯被动 BLE RSSI 方案**的固有性质（BLEUnlock 的 README 也承认）。
- **NearKey 做法**：文档里把边界说清楚：**只做「靠近辅助」**，默认只开「自动锁屏」；
  自动解锁要用户显式打开，并且把它定位成「便利功能，不是安全边界」。
  真正要防伪造需要 Yado 那种**数据线配对 + 共享密钥 + HMAC 挑战**的双端方案 —— 列入 v0.2 路线，不在 v0.1 假装解决。

---

## 3. 稳定性 / 误判（社区 PR 集中在这）

| # | BLEUnlock 的问题（证据） | NearKey 做法 |
|---|---|---|
| 1 | 用一个**未经平滑的原始 RSSI** 就判定 presence：`updateMonitoredPeripheral` 里 `if rssi >= unlockRSSI && !presence` 在 `getEstimatedRSSI` 之前（PR #183 描述：单次反射/广播 burst 就能从客厅解锁） | 先入 **5 点滑动平均窗口**再比较；`minimumUnlockSamples`（默认 4）个连续达标才算「靠近」 |
| 2 | 判定靠近时 `latestRSSIs.removeAll()` 清空窗口 → 判定抖动（PR #183） | 窗口只滚动，不清空；状态机独立记录 `awaySince` / `strongCount` |
| 3 | 没有 `didDisconnect` / `didFailToConnect` 回调 → 断连后不恢复（PR #186） | `BLEMonitor` 补全 CoreBluetooth 生命周期；断开→重扫→重连退避 |
| 4 | 只靠 `readRSSI()` 的 burst，没有样本有效性过滤（PR #189） | 无效值（127 / 0 / 正数）直接丢弃；`RSSIWindow.isValid` 单元测试覆盖 |
| 5 | 阈值/延迟是散落的 magic number，无「预设」 | 三档距离预设（近/中/远）+ 高级里可逐项改；`ProximityConfig.isValid` 强约束 `lockRSSI < unlockRSSI` |
| 6 | `signalTimeout` 默认 60s，容易误「信号丢失」锁屏（README 的 FAQ 自己都在教用户调大） | 默认 30s；`tick(at:)` 无信号超时单独一条状态机转移，可设 |
| 7 | 没有「先离开再靠近才允许解锁」的臂控：启动时若手机就在旁边也会解锁 | `unlockEligible` 只在「自己触发的 away」后置位；`unknown→near` 只提示「已靠近」，不自动解锁 |

---

## 4. 易用性（「整体功能易用程度」的主要缺口）

1. **没有向导**：BLEUnlock 首次启动是一串系统弹窗 + 一个 `NSAlert` 输入密码 + 菜单里选 Device。
   用户不知道「为什么解锁没反应」。
   → NearKey 首启 **Onboarding 向导**：4 步（蓝牙 → 辅助功能/Post Event → 存密码 → 选设备），
   每一步有实时状态灯和「怎么做」的路径，可跳过、可重入。
2. **设置是一个 20+ 项的平铺菜单**（Lock RSSI / Unlock RSSI / Delay to Lock / …），没有解释，容易选错方向
   （README：「Larger value 才更近」这种反直觉的事只能用「选择 Disabled」猜）。
   → NearKey 是**真正的设置窗口**（SwiftUI）：分区、当前状态摘要、滑杆实时读数、每一项一句人话说明。
3. **没有实时反馈**：菜单栏图标不显示状态，也没有当前 RSSI。
   → 菜单栏标题/图标按 `unknown/near/away` 变化；下拉顶行显示 `设备名 · 平滑 -62 dBm`、最近一次事件、上次解锁结果。
   对应社区 PR #199 的「菜单栏 live proximity 面板」方向。
4. **办公室设备列表没法选**（#173：列表太长、名字都差不多）
   → 设备选择器 **按信号强度排序**、每行显示 `名称 + 平滑 RSSI + 是否已解析名字`，
   支持搜索/过滤；显示「此设备可能因私有地址变化而失效」的提示。
5. **没有阈值校准**：用户不知道什么值合适。
   → 设置页一键「用当前 RSSI 作为解锁阈值 / 锁定阈值」，并显示当前平滑值。
6. **没有权限/状态诊断**：唯一排错办法是看 Console 的 `print`。
   → `设置 → 诊断` 显示：蓝牙授权、Accessibility、Post Event、海报密码是否已存、屏幕锁定判定三票。
7. **多设备 / 每设备阈值 / Wi-Fi 规则**（PR #200 #201 #202 都还开着）→ 都是被验证过的真实需求；
   NearKey v0.1 先把**单设备**做对，数据模型预留 `DeviceProfile.id`，文档列 v0.2。
8. **无本地化、无版本化** 等工程项 → 全做一遍不现实，v0.1 文档标注范围。

---

## 5. 已被社区验证、但上游没合并的改进（我们直接吸收）

| PR | 主题 | NearKey 对应 |
|---|---|---|
| #195 | macOS 27 自动解锁（`IOConsoleLocked` 兜底、定向投递、每键前复检） | `ScreenLockEvaluator` + `UnlockController` 的安全前置 |
| #198 | macOS 27 权限引导 | `OnboardingView` + `PermissionsView` |
| #183 / #186 / #189 | RSSI 平滑 + 最少样本门控 + BLE 恢复 | `ProximityEngine` + `BLEMonitor` |
| #199 | 菜单栏实时近距面板 | `StatusMenuController` 的状态摘要 |
| #200 / #201 / #202 | 多设备 AND/OR、每设备阈值、Wi-Fi 规则 | 数据模型预留；v0.1 不做（见 roadmap） |

> 读法：这些 PR 仍然 open（截至 2026-12-21）并不代表它们「不成立」，恰恰说明**上游已无维护**。
> NearKey 把它们当作需求清单，不照抄实现（自行重写并带测试）。

---

## 6. 近钥 v0.1 的边界（说清楚不做什么）

**做**：BLE 扫描 / 选设备 / RSSI 平滑 / 双阈值滞回 / 锁定延迟 / 无信号超时 /
安全自动解锁（定向 + 逐字符复检）/ 权限向导 / 设置窗口 / 菜单栏实时状态 /
当前 RSSI 校准 / 本地日志 / 单元测试。

**不做（v0.2 路线）**：
- 多设备 AND/OR 组合、每设备阈值、Wi-Fi 规则（README issue #200-#202）；
- 双端加密 BLE 链路（Yado 那条路：USB 配对共享密钥 + HMAC 挑战）；
- 媒体暂停、屏保锁屏、自定义事件脚本、多语言、自动更新。

**明确边界**：macOS 启动后第一次登录（FileVault 预启动）阶段无法自动解锁；
密码只存在本机 Keychain（`AfterFirstUnlockThisDeviceOnly`）、不上传；**不承诺**对抗伪造 BLE。
