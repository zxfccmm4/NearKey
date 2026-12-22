# NearKey 的 macOS 适配清单

构建环境：macOS 27.4 (26D5036g) · Xcode 27.2.0 RC · Swift 6.4.2 (swiftlang-6.4.2.1.9)
最低部署：macOS 14.0（`Package.swift` `platforms: [.macOS(.v14)]`）

| 能力 | API | 可用性 / 备注 |
|---|---|---|
| BLE 扫描 | `CBCentralManager.scanForPeripherals(withServices:nil, options:[allowDuplicates:true])` | macOS 10.9+；需 `NSBluetoothAlwaysUsageDescription`（Info.plist 已写） |
| 蓝牙授权 | `CBCentralManager.authorization` / `CBManagerState` | macOS 10.15+ |
| 辅助功能授权 | `AXIsProcessTrusted()` / `AXIsProcessTrustedWithOptions` | 全版本；提示 API 在 macOS 27 有时不弹（#197），另配「去系统设置」 |
| Post Event 授权 | `CGPreflightPostEventAccess()` / `CGRequestPostEventAccess()` | macOS 10.15+；**macOS 27 必须单独授**，只给 Accessibility 不够 |
| 定向事件 | `CGEvent.postToPid(pid)` / `keyboardSetUnicodeString` | 10.9+；不要用 `.cghidEventTap`（#182） |
| 锁屏状态（旧） | `CGSessionCopyCurrentDictionary()["CGSSessionScreenIsLocked"]` | macOS 27 可能缺席 / 不可靠（#193，PR #195） |
| 锁屏状态（新兜底） | IORegistry root 属性 `IOConsoleLocked` | `IORegistryGetRootEntry(kIOMainPortDefault)` + `IORegistryEntryCreateCFProperty`；PR #195 |
| 会话身份 | session keys: `kCGSSessionUserIDKey` / `kCGSSessionOnConsoleKey` / `kCGSessionLoginDoneKey` | 每次都必须等于 getuid() 且在控制台、已登录完成 |
| 前台判断 | `NSWorkspace.shared.frontmostApplication` | 配合 bundle id+path 白名单：`com.apple.loginwindow`；PlatformSSO agent 需显式开启 |
| 锁屏 API | private `SACLockScreenImmediate` (login.framework) via `dlopen`+`dlsym` | 与 BLEUnlock 相同的做法；无公开 API。失败返回非 0 → 记录日志 |
| 唤醒显示器 | `IOPMAssertionDeclareUserActivity(…, kIOPMUserActiveLocal, &id)` | IOKit.pwr_mgt；BLEUnlock 的 `wakeDisplay()` 同款 |
| 屏幕解锁通知 | `DistributedNotificationCenter` `com.apple.screenIsUnlocked` | 只做解锁臂控复位，无副作用 |

## macOS 27 的新变化 → NearKey 的回应

1. **`CGSSessionScreenIsLocked` 可能没有** → 读 `IOConsoleLocked` 兜底，两者冲突→unknown。
   弱兜底（前台是 loginwindow/PlatformSSO 时 UI 显示 locked=true）只用于展示，授权仍只看 authoritative。
2. **Platform SSO 锁屏**（`com.apple.PlatformSSO.PlatformSSOUIAgent`）→ `allowPlatformSSO` 默认 false 的显式开关；
   只有用户确认才可把它加入白名单。**不会**因为它是前台就发。
3. **Post Event Access 独立** → 分开检查 `CGPreflightPostEventAccess`；设置里 3 个权限项分开显示 ✓✗。
4. **Xcode 27 不接受 10.13 部署目标** → 本包最低 14.0，`swift build` 在 Xcode 27.2 一次过。
5. **锁屏状态会中途变**（Apple Watch / Touch ID 抢先解锁）→ 每字符前复检；一票不符立即中止（#182）。
6. **唤醒 ≠ 解锁**（#197 说 proximity 只 wakes display）→ `wakeOnProximity` 与 `autoUnlockEnabled` 分离；
   没权限只 wake，不会弹权限对话框刷存在感。

## 失败模式 -> 用户看到什么

| 场景 | model.lastUnlockResult |
|---|---|
| 未开自动解锁 | 不出现在尝试（开关是灰的） |
| 没有存密码 | 「跳过：尚未在钥匙串中保存登录密码」 |
| 缺 Accessibility | 「跳过：缺少「辅助功能」权限」 |
| 缺 Post Event | 「跳过：缺少「Post Event Access」权限」 |
| 不在锁屏 | 「跳过：当前不在锁屏状态」 |
| 前台不是 loginwindow | 「跳过：前台不是受信任的 loginwindow 锁屏界面」 |
| 焦点不在原生密码框 | 「跳过：焦点不在原生密码框（AXSecureTextField）」 |
| 投递中途锁屏状态变了 | 「失败：投递途中锁屏状态变化，已中止」 |
| 投递了但 3 秒没解开 | 「失败：已投递密码但 3 秒内未观察到解锁」；连续 2 次→删除密码 |
| 成功 | 「已解锁 ✓」 |

## 边界（诚实说明）

- 完全被动 BLE RSSI：**不能防信号伪造**（转发/克隆 MAC 可以骗过任何 RSSI 方案）。
  `autoUnlockEnabled` 默认 off、只有离开再回来才尝试，是对便利的妥协，不是安全保证。
- 冷启动 / FileVault 预启动的登录窗口：用户态 App 尚未运行，**不能**（macOS 限制）。
- 重启后第一次登录：同 BLEUnlock，需先手动输入一次。
- 只扫描当前用户控制台会话；多用户快速切换时 `kCGSSessionOnConsoleKey` 校验会拒绝。
- 不读写密码的内容用于任何判断；不发送到网络。
