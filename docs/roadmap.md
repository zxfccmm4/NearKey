# NearKey v0.1 → v0.2 路线（按 BLEUnlock issue 的呼声排序）

| 优先级 | 项目 | 依据 | 说明 |
|---|---|---|---|
| P0 | 真实锁屏端到端手测 | — | 本轮只做了 core 单测 + 构建；解锁链必须在真机上手测 |
| P0 | Launch at Login | BLEUnlock 的菜单项；`SMAppService.mainApp` | v0.1 未接；现在需要手动从 Applications 启动 |
| P1 | 主动连接 `readRSSI()` 模式 | BLEUnlock README 的 Passive Mode 提示 | 被动扫描之外给一个主动模式，可调周期 |
| P1 | 多设备 AND/OR 规则 | #200（open PR） | 数据模型目前只支持单 `selectedDeviceID` |
| P1 | 每设备阈值 | #201（open PR） | `DeviceProfile` 预留，v0.1 全局一套 |
| P1 | Wi-Fi 规则（当前 SSID 切换方案） | #202（open PR） | 需 Location 权限读取 SSID |
| P1 | 自定义事件脚本 | BLEUnlock `event` 脚本（away/lost/unlocked/intruded） | 同款脚本协议即可 |
| P2 | 媒体暂停/继续、屏保锁屏、关屏 | BLEUnlock 现有功能；#174 坏过 | 容易碎，后做 |
| P2 | **加密 BLE 链路** | Yado 官方博客：USB 配对、32B 共享密钥、HMAC-SHA256 challenge | 唯一能解决 RSSI 可伪造的方案（需 iPhone 端 App） |
| P2 | 多语言、自动更新 | — | — |

已知但不做的（v0.1 边界）：FileVault 预启动登录、首次重启登录、多用户控制台切换、任意 BLE 设备的私有地址轮换。
