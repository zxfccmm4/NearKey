//! Append-only local log. Never write passwords or other secrets here.

use chrono::{DateTime, Local, Utc};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::sync::mpsc::{self, Sender};
use std::sync::OnceLock;
use std::thread;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogEventKind {
    Lock,
    Unlock,
    Presence,
    Permission,
    System,
    Settings,
    Warning,
}

impl LogEventKind {
    pub fn symbol(self) -> &'static str {
        match self {
            Self::Lock => "lock.fill",
            Self::Unlock => "lock.open.fill",
            Self::Presence => "dot.radiowaves.left.and.right",
            Self::Permission => "checkmark.shield.fill",
            Self::System => "power",
            Self::Settings => "slider.horizontal.3",
            Self::Warning => "exclamationmark.triangle.fill",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedLogEvent {
    pub time_short: String,
    pub time_full: String,
    pub kind: LogEventKind,
    pub title: String,
    pub detail: String,
    pub badge: String,
    pub raw: String,
    pub is_noise: bool,
    pub is_failure: bool,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct LogFilterCounts {
    pub key_events: usize,
    pub lock_events: usize,
    pub unlock_events: usize,
    pub presence_events: usize,
    pub perm_events: usize,
    pub all_lines: usize,
}

fn kv_value<'a>(msg: &'a str, key: &str) -> Option<&'a str> {
    let needle = format!("{key}=");
    let rest = msg.split_once(&needle)?.1;
    let end = rest.find(' ').unwrap_or(rest.len());
    Some(&rest[..end])
}

fn format_local_time(iso: &str) -> (String, String) {
    if let Ok(dt) = DateTime::parse_from_rfc3339(iso) {
        let local = dt.with_timezone(&Local);
        (
            local.format("%H:%M:%S").to_string(),
            local.format("%Y-%m-%d %H:%M:%S").to_string(),
        )
    } else {
        (iso.to_string(), iso.to_string())
    }
}

fn rssi_desc(raw: &str) -> String {
    match raw.parse::<i32>() {
        Ok(v) => nearkey_core::DistanceEstimate::describe(v),
        Err(_) => raw.to_string(),
    }
}

fn parse_device_after_prefix(msg: &str) -> String {
    let Some((_, rest)) = msg.split_once("device=") else {
        return "未选择设备".to_string();
    };
    if let Some((dev, _)) = rest.split_once(" locks=") {
        dev.trim().to_string()
    } else {
        rest.trim().to_string()
    }
}

fn perm_summary(msg: &str) -> (String, String, bool) {
    let bt = kv_value(msg, "bt").unwrap_or("未知");
    let ax = kv_value(msg, "ax") == Some("true");
    let pe = kv_value(msg, "postEvent") == Some("true");
    let im = kv_value(msg, "inputMonitoring") == Some("true");
    let ok_flag = |v: bool| if v { "✓" } else { "✗" };
    let detail = format!(
        "蓝牙 {bt} · 辅助功能 {} · Post Event {} · 输入监控 {}",
        ok_flag(ax),
        ok_flag(pe),
        ok_flag(im)
    );
    let all_required = bt == "已允许" && ax && pe;
    let badge = if all_required {
        "已就绪".to_string()
    } else if bt == "已允许" {
        "缺解锁权限".to_string()
    } else {
        "待授权".to_string()
    };
    (detail, badge, !all_required)
}

pub fn parse_log_line(line: &str) -> Option<ParsedLogEvent> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return None;
    }
    let (stamp, rest) = trimmed.split_once(' ')?;
    let (time_short, time_full) = format_local_time(stamp);
    let (category, msg) = if let Some(after_open) = rest.strip_prefix('[') {
        if let Some((cat, body)) = after_open.split_once("] ") {
            (cat, body)
        } else {
            ("other", rest)
        }
    } else {
        ("other", rest)
    };

    let mut is_noise = false;
    let mut is_failure = false;

    let (kind, title, detail, badge) = match category {
        "state" => {
            is_noise = true;
            let presence = kv_value(msg, "presence").unwrap_or("unknown");
            let smoothed = kv_value(msg, "smoothed").unwrap_or("-");
            let age = kv_value(msg, "lastSampleAge").unwrap_or("-");
            let p_cn = match presence {
                "near" => "在桌前",
                "away" => "已离开",
                _ => "等待信号",
            };
            let dist = if smoothed == "-" {
                "无信号".to_string()
            } else {
                format!("{}（{smoothed} dBm）", rssi_desc(smoothed))
            };
            (
                LogEventKind::Presence,
                format!("信号心跳 · {p_cn}"),
                format!("当前距离：{dist} · 距上次广播 {age}s"),
                "心跳".to_string(),
            )
        }
        "ui" => {
            is_noise = true;
            let title = match msg {
                "show_settings entered" | "show_settings done" => "打开设置窗口",
                "creating SettingsWindow" | "SettingsWindow created" => "初始化设置窗口",
                "scheduling show_settings from --settings flag" => "启动参数直达设置窗口",
                "show_onboarding entered" | "show_onboarding done" | "scheduling show_onboarding" => {
                    "打开首次配置向导"
                }
                "creating OnboardingWindow" | "OnboardingWindow created" => "初始化配置向导",
                _ => "界面操作",
            };
            (
                LogEventKind::System,
                title.to_string(),
                msg.to_string(),
                "界面".to_string(),
            )
        }
        "stats" => {
            let locks = kv_value(msg, "locks").unwrap_or("0");
            let auto_locks = kv_value(msg, "auto").unwrap_or("0");
            let unlocks = kv_value(msg, "proximityUnlocks").unwrap_or("0");
            if msg.starts_with("auto_lock") {
                let ok = kv_value(msg, "ok") == Some("true");
                let reason = match kv_value(msg, "reason").unwrap_or("") {
                    "rssi" => "设备远离",
                    "noSignal" => "信号超时",
                    "bluetoothOff" => "蓝牙关闭",
                    other if !other.is_empty() => other,
                    _ => "未知原因",
                };
                is_failure = !ok;
                (
                    LogEventKind::Lock,
                    if ok { "离开自动锁屏" } else { "自动锁屏失败" }.to_string(),
                    format!("触发原因：{reason} · 累计锁定 {locks} 次（自动 {auto_locks}）"),
                    if ok { "已锁屏" } else { "失败" }.to_string(),
                )
            } else if msg.starts_with("manual_lock") {
                let ok = kv_value(msg, "ok") == Some("true");
                is_failure = !ok;
                (
                    LogEventKind::Lock,
                    if ok { "手动锁定屏幕" } else { "手动锁屏失败" }.to_string(),
                    format!("通过菜单栏执行 · 累计锁定 {locks} 次（自动 {auto_locks}）"),
                    if ok { "手动" } else { "失败" }.to_string(),
                )
            } else if msg.starts_with("proximity_unlock") {
                (
                    LogEventKind::Unlock,
                    "接近后自动解锁成功".to_string(),
                    format!("已定向投递密码解锁 · 累计成功解锁 {unlocks} 次"),
                    "已解锁".to_string(),
                )
            } else if msg.starts_with("counters reset") {
                (
                    LogEventKind::Settings,
                    "已重置统计计数".to_string(),
                    "总锁定、自动锁定和接近解锁次数均已清零".to_string(),
                    "统计".to_string(),
                )
            } else {
                (LogEventKind::System, "统计更新".to_string(), msg.to_string(), "统计".to_string())
            }
        }
        "lock" => {
            let ok = msg.contains("= true");
            is_failure = !ok;
            let title = if msg.starts_with("manual") {
                if ok { "手动锁定屏幕" } else { "手动锁屏失败" }
            } else if ok {
                "触发自动锁屏"
            } else {
                "自动锁屏失败"
            };
            (
                LogEventKind::Lock,
                title.to_string(),
                "调用系统立即锁屏接口".to_string(),
                if ok { "已锁屏" } else { "失败" }.to_string(),
            )
        }
        "unlock" => {
            if msg == "attempt start" {
                (
                    LogEventKind::Unlock,
                    "开始尝试自动解锁".to_string(),
                    "检测到设备重新回到桌前，正在校验锁屏输入框".to_string(),
                    "尝试中".to_string(),
                )
            } else if msg == "success" {
                (
                    LogEventKind::Unlock,
                    "接近后自动解锁成功".to_string(),
                    "已完成系统锁屏验证".to_string(),
                    "已解锁".to_string(),
                )
            } else if let Some(reason) = msg.strip_prefix("skipped: ") {
                (
                    LogEventKind::Unlock,
                    "跳过本次自动解锁".to_string(),
                    reason.to_string(),
                    "已跳过".to_string(),
                )
            } else if let Some(reason) = msg.strip_prefix("failed: ") {
                is_failure = true;
                (
                    LogEventKind::Unlock,
                    "自动解锁失败".to_string(),
                    reason.to_string(),
                    "失败".to_string(),
                )
            } else if msg.contains("forgot saved") {
                is_failure = true;
                (
                    LogEventKind::Warning,
                    "已自动清除钥匙串密码".to_string(),
                    "连续 2 次解锁失败，出于安全考虑已删除保存的登录密码".to_string(),
                    "安全保护".to_string(),
                )
            } else {
                (LogEventKind::Unlock, "自动解锁事件".to_string(), msg.to_string(), "解锁".to_string())
            }
        }
        "presence" => {
            if msg.starts_with("became near") {
                let rssi = kv_value(msg, "rssi").unwrap_or("-");
                let reacq = kv_value(msg, "reacquisition") == Some("true");
                let dist = rssi_desc(rssi);
                (
                    LogEventKind::Presence,
                    if reacq { "设备重新靠近桌前" } else { "检测到设备在桌前" }.to_string(),
                    format!("当前估算距离：{dist}（{rssi} dBm）"),
                    if reacq { "重新靠近" } else { "在桌前" }.to_string(),
                )
            } else if msg.starts_with("became away") {
                let reason = match kv_value(msg, "reason").unwrap_or("") {
                    "rssi" => "信号低于锁定阈值",
                    "noSignal" => "超过无信号超时",
                    "bluetoothOff" => "本机蓝牙已关闭",
                    other if !other.is_empty() => other,
                    _ => "未知原因",
                };
                let rssi = kv_value(msg, "rssi").unwrap_or("-");
                let dist = if rssi == "-" {
                    "无信号".to_string()
                } else {
                    format!("{}（{rssi} dBm）", rssi_desc(rssi))
                };
                (
                    LogEventKind::Presence,
                    "检测到设备离开".to_string(),
                    format!("原因：{reason} · 最后距离：{dist}"),
                    "已离开".to_string(),
                )
            } else {
                (LogEventKind::Presence, "距离状态变化".to_string(), msg.to_string(), "信号".to_string())
            }
        }
        "perm" => {
            let (detail, badge, warn) = perm_summary(msg);
            is_failure = warn;
            let title = if msg.starts_with("changed") {
                "系统权限状态变化"
            } else {
                "权限检查快照"
            };
            (LogEventKind::Permission, title.to_string(), detail, badge)
        }
        "screen" => {
            let is_lock = msg.contains("did lock");
            (
                if is_lock { LogEventKind::Lock } else { LogEventKind::Unlock },
                if is_lock { "系统屏幕已锁定" } else { "系统屏幕已解锁" }.to_string(),
                if is_lock {
                    "收到 macOS 锁屏通知".to_string()
                } else {
                    "收到 macOS 解锁通知".to_string()
                },
                if is_lock { "系统锁屏" } else { "系统解锁" }.to_string(),
            )
        }
        "workspace" => {
            let is_wake = msg.contains("wake");
            (
                LogEventKind::System,
                if is_wake { "Mac 已唤醒" } else { "Mac 即将进入睡眠" }.to_string(),
                if is_wake {
                    "已触发一次权限与状态重检".to_string()
                } else {
                    "收到系统睡眠通知".to_string()
                },
                if is_wake { "唤醒" } else { "睡眠" }.to_string(),
            )
        }
        "app" => {
            if msg.contains("started") {
                let dev = parse_device_after_prefix(msg);
                let locks = kv_value(msg, "locks").unwrap_or("0");
                let unlocks = kv_value(msg, "proximityUnlocks").unwrap_or("0");
                (
                    LogEventKind::System,
                    "NearKey 已启动".to_string(),
                    format!("监测设备：{dev} · 历史锁定 {locks} / 解锁 {unlocks}"),
                    "启动".to_string(),
                )
            } else if msg.contains("terminating") {
                (
                    LogEventKind::System,
                    "NearKey 已退出".to_string(),
                    "已停止蓝牙扫描与定时器".to_string(),
                    "退出".to_string(),
                )
            } else {
                (LogEventKind::System, "应用事件".to_string(), msg.to_string(), "应用".to_string())
            }
        }
        "settings" => {
            let (title, detail) = if let Some(rest) = msg.strip_prefix("autoUnlock=") {
                (
                    if rest == "true" { "已开启自动解锁" } else { "已关闭自动解锁" },
                    "设置已立即保存".to_string(),
                )
            } else if let Some(rest) = msg.strip_prefix("preset=") {
                ("切换距离预设", format!("新参数：{rest}"))
            } else if msg.starts_with("selected device ") {
                ("切换监测设备", msg.trim_start_matches("selected device ").to_string())
            } else if msg.starts_with("launchAtLogin=") {
                ("更新开机自启设置", msg.trim_start_matches("launchAtLogin=").to_string())
            } else {
                ("配置已更新", msg.to_string())
            };
            (LogEventKind::Settings, title.to_string(), detail, "设置".to_string())
        }
        "keychain" => {
            let (title, warn) = if msg.contains("save failed") {
                ("保存钥匙串密码失败", true)
            } else if msg.contains("deleted") {
                ("已清除钥匙串密码", false)
            } else {
                ("已保存登录密码至钥匙串", false)
            };
            is_failure = warn;
            (
                if warn { LogEventKind::Warning } else { LogEventKind::Settings },
                title.to_string(),
                "仅保存在本机 macOS 钥匙串（AfterFirstUnlockThisDeviceOnly）".to_string(),
                if warn { "失败" } else { "钥匙串" }.to_string(),
            )
        }
        "warn" | "panic" => {
            is_failure = true;
            (
                LogEventKind::Warning,
                if category == "panic" { "程序异常" } else { "运行告警" }.to_string(),
                msg.to_string(),
                if category == "panic" { "严重" } else { "警告" }.to_string(),
            )
        }
        _ => (LogEventKind::System, "系统记录".to_string(), msg.to_string(), category.to_string()),
    };

    Some(ParsedLogEvent {
        time_short,
        time_full,
        kind,
        title,
        detail,
        badge,
        raw: trimmed.to_string(),
        is_noise,
        is_failure,
    })
}

/// Reads structured log events (newest first) plus counts for the filter bar.
/// Deduplicates consecutive identical `perm` snapshots so the timeline stays readable.
pub fn read_recent_events(max_raw_lines: usize) -> (Vec<ParsedLogEvent>, LogFilterCounts) {
    let raw_lines = read_tail(max_raw_lines, false);
    let mut counts = LogFilterCounts::default();
    let mut events = Vec::with_capacity(raw_lines.len());
    let mut prev_perm_detail: Option<String> = None;

    for line in raw_lines.into_iter().rev() {
        let Some(ev) = parse_log_line(&line) else {
            continue;
        };
        counts.all_lines += 1;
        if ev.kind == LogEventKind::Permission {
            if prev_perm_detail.as_deref() == Some(ev.detail.as_str()) {
                continue;
            }
            prev_perm_detail = Some(ev.detail.clone());
        } else {
            prev_perm_detail = None;
        }
        if !ev.is_noise {
            counts.key_events += 1;
            match ev.kind {
                LogEventKind::Lock => counts.lock_events += 1,
                LogEventKind::Unlock => counts.unlock_events += 1,
                LogEventKind::Presence => counts.presence_events += 1,
                LogEventKind::Permission => counts.perm_events += 1,
                _ => {}
            }
        }
        events.push(ev);
    }

    (events, counts)
}

pub fn log_file_path() -> PathBuf {
    let home = std::env::var_os("HOME").unwrap_or_default();
    PathBuf::from(home)
        .join("Library/Logs/NearKey")
        .join("nearkey.log")
}

/// Reads up to `max_bytes` from the tail of `nearkey.log` and returns the last
/// `max_lines` lines (oldest first). When `only_important` is true, filters out
/// noisy periodic `[state]` heartbeats so lock/unlock/permission events stand out.
pub fn read_tail(max_lines: usize, only_important: bool) -> Vec<String> {
    const MAX_BYTES: u64 = 128 * 1024;
    let Ok(mut file) = File::open(log_file_path()) else {
        return Vec::new();
    };
    let len = file.metadata().map(|m| m.len()).unwrap_or(0);
    if len == 0 {
        return Vec::new();
    }
    let start = len.saturating_sub(MAX_BYTES);
    if start > 0 {
        let _ = file.seek(SeekFrom::Start(start));
    }
    let mut buf = Vec::with_capacity((len - start) as usize);
    if file.read_to_end(&mut buf).is_err() {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&buf);
    let mut lines: Vec<&str> = text.lines().collect();
    // Skip a possibly truncated leading line when seeking into the middle of the file.
    if start > 0 && !lines.is_empty() {
        lines.remove(0);
    }
    let filtered: Vec<String> = lines
        .into_iter()
        .filter(|line| !only_important || !line.contains(" [state] "))
        .map(str::to_string)
        .collect();
    let skip = filtered.len().saturating_sub(max_lines);
    filtered.into_iter().skip(skip).collect()
}

/// Truncates `nearkey.log` so users can start a fresh diagnostics capture from the UI.
pub fn clear_log_file() -> bool {
    let path = log_file_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(&path)
        .is_ok()
}

fn sender() -> &'static Sender<String> {
    static TX: OnceLock<Sender<String>> = OnceLock::new();
    TX.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<String>();
        let path = log_file_path();
        thread::Builder::new()
            .name("nearkey-log".into())
            .spawn(move || {
                while let Ok(line) = rx.recv() {
                    if let Some(parent) = path.parent() {
                        let _ = fs::create_dir_all(parent);
                    }
                    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&path) {
                        let _ = file.write_all(line.as_bytes());
                    }
                }
            })
            .expect("spawn log thread");
        tx
    })
}

pub fn write(category: &str, message: &str) {
    let stamp = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    let line = format!("{stamp} [{category}] {message}\n");
    let _ = sender().send(line);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_auto_lock_stats_event() {
        let ev = parse_log_line(
            "2027-01-01T15:52:20Z [stats] auto_lock ok=true reason=rssi locks=3 (auto=2) proximityUnlocks=1",
        )
        .expect("event");
        assert_eq!(ev.kind, LogEventKind::Lock);
        assert_eq!(ev.title, "离开自动锁屏");
        assert_eq!(ev.badge, "已锁屏");
        assert!(!ev.is_noise);
        assert!(!ev.is_failure);
        assert!(ev.detail.contains("设备远离"));
        assert!(ev.detail.contains("累计锁定 3 次"));
    }

    #[test]
    fn parses_proximity_unlock_and_presence() {
        let unlock = parse_log_line(
            "2027-01-01T15:52:25Z [stats] proximity_unlock ok=true locks=3 (auto=2) proximityUnlocks=2",
        )
        .expect("unlock");
        assert_eq!(unlock.kind, LogEventKind::Unlock);
        assert_eq!(unlock.title, "接近后自动解锁成功");
        assert!(unlock.detail.contains("2 次"));

        let near = parse_log_line(
            "2027-01-01T15:52:25Z [presence] became near rssi=-43 reacquisition=true",
        )
        .expect("near");
        assert_eq!(near.kind, LogEventKind::Presence);
        assert_eq!(near.title, "设备重新靠近桌前");
        assert_eq!(near.badge, "重新靠近");
    }

    #[test]
    fn marks_heartbeat_and_ui_as_noise() {
        let st = parse_log_line(
            "2027-01-01T15:55:17Z [state] presence=near smoothed=-44 lastSampleAge=0.8",
        )
        .expect("state");
        assert!(st.is_noise);
        assert!(st.title.contains("在桌前"));

        let ui = parse_log_line("2027-01-01T15:54:11Z [ui] show_settings done").expect("ui");
        assert!(ui.is_noise);
    }

    #[test]
    fn parses_permission_warning_state() {
        let ev = parse_log_line(
            "2027-01-01T15:52:20Z [perm] bt=已允许 ax=false postEvent=false inputMonitoring=false",
        )
        .expect("perm");
        assert_eq!(ev.kind, LogEventKind::Permission);
        assert_eq!(ev.badge, "缺解锁权限");
        assert!(ev.is_failure);
        assert!(ev.detail.contains("蓝牙 已允许"));
    }
}
