//! Lightweight GitHub Releases update checker and atomic self-updater.
//! Zero extra Cargo dependencies: uses system `curl`, `shasum`, `ditto`, `xattr`, and `codesign`.

use crate::log;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const RELEASES_LIST_API: &str =
    "https://api.github.com/repos/zxfccmm4/NearKey/releases?per_page=10";
pub const RELEASES_PAGE_URL: &str = "https://github.com/zxfccmm4/NearKey/releases";
pub const AUTO_CHECK_INTERVAL_SECS: i64 = 6 * 3600;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateInfo {
    pub tag: String,
    pub version: String,
    pub html_url: String,
    pub published_at: String,
    pub notes: String,
    pub asset_name: String,
    pub asset_url: String,
    pub checksums_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateState {
    Idle,
    Checking,
    UpToDate { checked_at: i64 },
    Available(UpdateInfo),
    Downloading { tag: String, stage: String },
    Error(String),
}

impl Default for UpdateState {
    fn default() -> Self {
        Self::Idle
    }
}

pub fn now_unix_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn format_checked_at(ts: Option<i64>) -> String {
    let Some(t) = ts else {
        return "尚未检查".to_string();
    };
    let diff = (now_unix_secs() - t).max(0);
    if diff < 60 {
        "刚刚".to_string()
    } else if diff < 3600 {
        format!("{} 分钟前", diff / 60)
    } else if diff < 86400 {
        format!("{} 小时前", diff / 3600)
    } else {
        format!("{} 天前", diff / 86400)
    }
}

/// Parses `v1.2.3` or `1.2.3` (ignoring build/pre-release suffix) into `(major, minor, patch)`.
pub fn parse_semver(raw: &str) -> Option<(u64, u64, u64)> {
    let s = raw.trim().trim_start_matches(['v', 'V']);
    let core = s.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next().unwrap_or("0").parse().ok()?;
    let patch = parts.next().unwrap_or("0").parse().ok()?;
    Some((major, minor, patch))
}

pub fn is_newer_version(remote_tag: &str, current_version: &str) -> bool {
    match (parse_semver(remote_tag), parse_semver(current_version)) {
        (Some(r), Some(c)) => r > c,
        _ => false,
    }
}

fn arch_asset_suffix() -> &'static str {
    if cfg!(target_arch = "aarch64") {
        "macos-arm64.zip"
    } else {
        "macos-x86_64.zip"
    }
}

fn extract_release_info(json: &Value, suffix: &str) -> Result<UpdateInfo, String> {
    let tag = json
        .get("tag_name")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "发布信息缺少版本号标签".to_string())?
        .to_string();
    let version = tag.trim_start_matches(['v', 'V']).to_string();
    let html_url = json
        .get("html_url")
        .and_then(Value::as_str)
        .unwrap_or(RELEASES_PAGE_URL)
        .to_string();
    let published_at = json
        .get("published_at")
        .and_then(Value::as_str)
        .map(|s| s.chars().take(10).collect::<String>())
        .unwrap_or_default();
    let raw_notes = json
        .get("body")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let notes = if raw_notes.is_empty() {
        "点击「更新并重启」将自动下载、校验并替换为最新版本。".to_string()
    } else {
        // Keep alert and card preview concise.
        let mut lines: Vec<&str> = raw_notes
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with("---"))
            .take(6)
            .collect();
        if lines.is_empty() {
            lines.push(raw_notes);
        }
        let mut preview = lines.join("\n");
        if preview.chars().count() > 260 {
            preview = preview.chars().take(260).collect::<String>() + "…";
        }
        preview
    };

    let assets = json
        .get("assets")
        .and_then(Value::as_array)
        .ok_or_else(|| "发布信息缺少安装包附件".to_string())?;
    let mut found_asset: Option<(String, String)> = None;
    let mut checksums_url: Option<String> = None;
    for a in assets {
        let Some(name) = a.get("name").and_then(Value::as_str) else {
            continue;
        };
        let Some(url) = a.get("browser_download_url").and_then(Value::as_str) else {
            continue;
        };
        if name.ends_with(suffix) {
            found_asset = Some((name.to_string(), url.to_string()));
        } else if name == "SHA256SUMS.txt" {
            checksums_url = Some(url.to_string());
        }
    }
    let (asset_name, asset_url) =
        found_asset.ok_or_else(|| format!("未找到适配当前架构的安装包（{suffix}）"))?;

    Ok(UpdateInfo {
        tag,
        version,
        html_url,
        published_at,
        notes,
        asset_name,
        asset_url,
        checksums_url,
    })
}

pub fn parse_sha256_for_asset(sums_text: &str, asset_name: &str) -> Option<String> {
    for line in sums_text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let hash = parts.next()?;
        let name = parts.next()?.trim_start_matches('*');
        if name == asset_name && hash.len() == 64 {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

/// Checks GitHub Releases API synchronously (call from a background thread).
/// Uses `/releases` instead of `/releases/latest` because GitHub returns 404 when
/// a repository only has pre-releases (e.g. `nightly`).
pub fn check_latest_release() -> Result<Option<UpdateInfo>, String> {
    let ua = format!("NearKey/{CURRENT_VERSION}");
    let out = Command::new("/usr/bin/curl")
        .args([
            "-fsSL",
            "--max-time",
            "15",
            "-H",
            "Accept: application/vnd.github+json",
            "-H",
            &format!("User-Agent: {ua}"),
            RELEASES_LIST_API,
        ])
        .output()
        .map_err(|e| format!("无法调用 curl：{e}"))?;

    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        let hint = stderr.lines().last().unwrap_or("网络超时或无法访问 GitHub");
        return Err(format!("检查失败：{hint}"));
    }

    let list: Value = serde_json::from_slice(&out.stdout)
        .map_err(|e| format!("解析发布信息失败：{e}"))?;
    let Some(arr) = list.as_array() else {
        return Err("发布信息格式异常".to_string());
    };
    let Some(latest_stable) = arr.iter().find(|r| {
        !r.get("draft").and_then(Value::as_bool).unwrap_or(false)
            && !r.get("prerelease").and_then(Value::as_bool).unwrap_or(false)
    }) else {
        return Ok(None);
    };
    let info = extract_release_info(latest_stable, arch_asset_suffix())?;
    if is_newer_version(&info.tag, CURRENT_VERSION) {
        Ok(Some(info))
    } else {
        Ok(None)
    }
}

pub fn current_bundle_path() -> Result<PathBuf, String> {
    let bundle = objc2_foundation::NSBundle::mainBundle();
    let path = bundle
        .bundlePath()
        .to_string();
    let pb = PathBuf::from(path);
    if pb.extension().and_then(|s| s.to_str()) != Some("app") {
        return Err("当前不是从 .app 应用包运行，无法自动替换".to_string());
    }
    Ok(pb)
}

fn ensure_writable_parent(bundle_path: &Path) -> Result<(), String> {
    let parent = bundle_path
        .parent()
        .ok_or_else(|| "无法确定应用所在目录".to_string())?;
    let probe = parent.join(format!(".nearkey-write-probe-{}", std::process::id()));
    match fs::write(&probe, b"ok") {
        Ok(_) => {
            let _ = fs::remove_file(&probe);
            Ok(())
        }
        Err(_) => Err(format!(
            "目录 {} 不可写，请先将 NearKey.app 移至「应用程序」后重试",
            parent.display()
        )),
    }
}

fn sha256_file(path: &Path) -> Result<String, String> {
    let out = Command::new("/usr/bin/shasum")
        .args(["-a", "256"])
        .arg(path)
        .output()
        .map_err(|e| format!("校验文件失败：{e}"))?;
    if !out.status.success() {
        return Err("计算 SHA-256 校验值失败".to_string());
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let hex = text
        .split_whitespace()
        .next()
        .ok_or_else(|| "SHA-256 输出为空".to_string())?;
    Ok(hex.to_ascii_lowercase())
}

/// Downloads, verifies, extracts, verifies signature, and spawns a detached swap+relaunch script.
/// Caller should call `Coordinator::quit()` immediately when this returns `Ok(())`.
pub fn download_and_schedule_install(
    info: &UpdateInfo,
    target_app: &Path,
    on_stage: impl Fn(&str),
) -> Result<(), String> {
    ensure_writable_parent(target_app)?;

    let tmp_dir = PathBuf::from(format!(
        "/tmp/nearkey-update-{}-{}",
        std::process::id(),
        now_unix_secs()
    ));
    let _ = fs::remove_dir_all(&tmp_dir);
    fs::create_dir_all(&tmp_dir).map_err(|e| format!("创建临时目录失败：{e}"))?;

    let cleanup = |dir: &Path| {
        let _ = fs::remove_dir_all(dir);
    };

    let zip_path = tmp_dir.join(&info.asset_name);
    on_stage("正在下载安装包…");
    let dl = Command::new("/usr/bin/curl")
        .args(["-fsSL", "--max-time", "120", "-o"])
        .arg(&zip_path)
        .arg(&info.asset_url)
        .output()
        .map_err(|e| {
            cleanup(&tmp_dir);
            format!("启动下载失败：{e}")
        })?;
    if !dl.status.success() {
        cleanup(&tmp_dir);
        return Err("下载安装包失败，请检查网络连接".to_string());
    }

    if let Some(ref sums_url) = info.checksums_url {
        on_stage("正在校验 SHA-256…");
        let sums_path = tmp_dir.join("SHA256SUMS.txt");
        let s_dl = Command::new("/usr/bin/curl")
            .args(["-fsSL", "--max-time", "20", "-o"])
            .arg(&sums_path)
            .arg(sums_url)
            .output();
        match s_dl {
            Ok(out) if out.status.success() => {
                let sums_text = fs::read_to_string(&sums_path).unwrap_or_default();
                let expected = parse_sha256_for_asset(&sums_text, &info.asset_name)
                    .ok_or_else(|| {
                        cleanup(&tmp_dir);
                        "校验清单中未找到当前安装包哈希".to_string()
                    })?;
                let actual = sha256_file(&zip_path).map_err(|e| {
                    cleanup(&tmp_dir);
                    e
                })?;
                if actual != expected {
                    cleanup(&tmp_dir);
                    return Err("安装包 SHA-256 校验不一致，已中止更新".to_string());
                }
            }
            _ => {
                cleanup(&tmp_dir);
                return Err("下载校验文件 SHA256SUMS.txt 失败，已中止更新".to_string());
            }
        }
    }

    on_stage("正在解压并验证签名…");
    let extract_dir = tmp_dir.join("extracted");
    fs::create_dir_all(&extract_dir).map_err(|e| {
        cleanup(&tmp_dir);
        format!("创建解压目录失败：{e}")
    })?;
    let unzip = Command::new("/usr/bin/ditto")
        .args(["-x", "-k"])
        .arg(&zip_path)
        .arg(&extract_dir)
        .output()
        .map_err(|e| {
            cleanup(&tmp_dir);
            format!("解压失败：{e}")
        })?;
    if !unzip.status.success() {
        cleanup(&tmp_dir);
        return Err("解压安装包失败".to_string());
    }

    let new_app = extract_dir.join("NearKey.app");
    if !new_app.join("Contents/MacOS/NearKey").is_file() {
        cleanup(&tmp_dir);
        return Err("安装包结构异常，未找到 NearKey.app".to_string());
    }

    let _ = Command::new("/usr/bin/xattr")
        .args(["-cr"])
        .arg(&new_app)
        .status();

    let cs = Command::new("/usr/bin/codesign")
        .args(["--verify", "--deep", "--strict"])
        .arg(&new_app)
        .output()
        .map_err(|e| {
            cleanup(&tmp_dir);
            format!("签名验证失败：{e}")
        })?;
    if !cs.status.success() {
        cleanup(&tmp_dir);
        return Err("新版本代码签名验证失败，已中止替换".to_string());
    }

    on_stage("正在准备替换并重启…");
    let script = r#"
PID="$1"
NEW_APP="$2"
TARGET_APP="$3"
TMP_DIR="$4"
BACKUP="${TARGET_APP}.bak"
i=0
while kill -0 "$PID" 2>/dev/null && [ "$i" -lt 60 ]; do
  sleep 0.25
  i=$((i + 1))
done
rm -rf "$BACKUP"
if mv "$TARGET_APP" "$BACKUP"; then
  if mv "$NEW_APP" "$TARGET_APP"; then
    rm -rf "$BACKUP"
  else
    mv "$BACKUP" "$TARGET_APP"
    exit 1
  fi
else
  rm -rf "$TMP_DIR"
  exit 1
fi
rm -rf "$TMP_DIR"
open -n "$TARGET_APP"
"#;

    let pid_str = std::process::id().to_string();
    Command::new("/bin/sh")
        .arg("-c")
        .arg(script)
        .arg("nearkey-updater")
        .arg(&pid_str)
        .arg(&new_app)
        .arg(target_app)
        .arg(&tmp_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| {
            cleanup(&tmp_dir);
            format!("启动替换脚本失败：{e}")
        })?;

    log::write(
        "app",
        &format!("update {} scheduled for {}", info.tag, target_app.display()),
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_semver_tags() {
        assert!(is_newer_version("v0.1.1", "0.1.0"));
        assert!(is_newer_version("v0.2.0", "0.1.9"));
        assert!(is_newer_version("1.0.0", "0.9.9"));
        assert!(!is_newer_version("v0.1.0", "0.1.0"));
        assert!(!is_newer_version("v0.0.9", "0.1.0"));
        assert!(!is_newer_version("nightly", "0.1.0"));
    }

    #[test]
    fn parses_sha256_sums_lines() {
        let txt = "\
ed0f6544abec5264b730050d4bb51e343db8e4824330da37a071d437684d070c  NearKey-v0.1.1-macos-arm64.zip
9c66d6c4cae30a9c5fac7d52ae36f007c3c29d6be18b97a2d3f1da685fceb555 *NearKey-v0.1.1-macos-x86_64.zip
";
        assert_eq!(
            parse_sha256_for_asset(txt, "NearKey-v0.1.1-macos-arm64.zip").as_deref(),
            Some("ed0f6544abec5264b730050d4bb51e343db8e4824330da37a071d437684d070c")
        );
        assert_eq!(
            parse_sha256_for_asset(txt, "NearKey-v0.1.1-macos-x86_64.zip").as_deref(),
            Some("9c66d6c4cae30a9c5fac7d52ae36f007c3c29d6be18b97a2d3f1da685fceb555")
        );
        assert!(parse_sha256_for_asset(txt, "missing.zip").is_none());
    }

    #[test]
    fn extracts_matching_arch_release_info() {
        let sample: Value = serde_json::from_str(
            r##"{
                "tag_name": "v0.1.1",
                "html_url": "https://github.com/zxfccmm4/NearKey/releases/tag/v0.1.1",
                "published_at": "2027-01-02T05:00:00Z",
                "body": "Fix\nPerf improvements",
                "assets": [
                    {"name": "NearKey-v0.1.1-macos-arm64.zip", "browser_download_url": "https://example.com/arm64.zip"},
                    {"name": "NearKey-v0.1.1-macos-x86_64.zip", "browser_download_url": "https://example.com/x64.zip"},
                    {"name": "SHA256SUMS.txt", "browser_download_url": "https://example.com/sums.txt"}
                ]
            }"##,
        )
        .unwrap();
        let info = extract_release_info(&sample, "macos-arm64.zip").expect("info");
        assert_eq!(info.tag, "v0.1.1");
        assert_eq!(info.version, "0.1.1");
        assert_eq!(info.published_at, "2027-01-02");
        assert_eq!(info.asset_url, "https://example.com/arm64.zip");
        assert_eq!(info.checksums_url.as_deref(), Some("https://example.com/sums.txt"));
    }
}
