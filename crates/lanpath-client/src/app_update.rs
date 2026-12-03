//! 阶段 A 应用版本检查：复用客户端请求代理与 GitHub 代理前缀查询 GitHub Releases，
//! 比较 SemVer 版本并返回是否有可用更新与发布页链接（不执行本地二进制覆盖）。

use std::cmp::Ordering;
use std::path::Path;
use std::time::Duration;

use lanpath_common::{LanpathError, LanpathResult};
use serde::Deserialize;

use crate::{ClientConfig, apply_github_proxy_prefix, is_github_url, request_client_builder};

/// Lanpath 官方项目仓库地址。
pub const PROJECT_REPO_URL: &str = "https://github.com/ybakiame/lanpath";
/// Lanpath 官方 Releases 下载页面地址。
pub const PROJECT_RELEASES_URL: &str = "https://github.com/ybakiame/lanpath/releases";
/// Lanpath 开源许可协议标识。
pub const PROJECT_LICENSE: &str = "AGPL-3.0-or-later";

const GITHUB_RELEASES_API: &str =
    "https://api.github.com/repos/ybakiame/lanpath/releases?per_page=100";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(12);
const MAX_NOTES_CHARS: usize = 360;

/// 远端发布版本摘要。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppReleaseInfo {
    /// 去掉前导 `v` 后的规范版本号（如 `0.2.1` / `0.2.1-rc.4`）。
    pub version: String,
    /// GitHub Release 原始标签名（如 `v0.2.1-rc.4`）。
    pub tag_name: String,
    /// Release 标题（缺失时回退标签名）。
    pub title: String,
    /// 裁剪后的更新说明纯文本摘要。
    pub notes: String,
    /// 浏览器可打开的下载/发布页链接。
    pub html_url: String,
    /// 发布时间（ISO 8601 日期前缀，如 `2026-11-26`）。
    pub published_at: Option<String>,
    /// 是否为预发布版本（RC / Beta / Alpha）。
    pub prerelease: bool,
}

/// 版本检查结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppUpdateCheck {
    /// 当前已是最新版本（或仓库暂无可匹配的发布版本）。
    UpToDate {
        current: String,
        latest: Option<AppReleaseInfo>,
    },
    /// 检测到更高版本可供下载。
    UpdateAvailable {
        current: String,
        release: AppReleaseInfo,
    },
}

#[derive(Debug, Deserialize)]
struct GithubReleaseDto {
    tag_name: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    html_url: Option<String>,
    #[serde(default)]
    published_at: Option<String>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct SemVer {
    major: u64,
    minor: u64,
    patch: u64,
    pre: Vec<PreIdent>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum PreIdent {
    Numeric(u64),
    Alpha(String),
}

impl Ord for PreIdent {
    fn cmp(&self, other: &Self) -> Ordering {
        match (self, other) {
            (Self::Numeric(a), Self::Numeric(b)) => a.cmp(b),
            (Self::Numeric(_), Self::Alpha(_)) => Ordering::Less,
            (Self::Alpha(_), Self::Numeric(_)) => Ordering::Greater,
            (Self::Alpha(a), Self::Alpha(b)) => a.cmp(b),
        }
    }
}

impl PartialOrd for PreIdent {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for SemVer {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.major, self.minor, self.patch)
            .cmp(&(other.major, other.minor, other.patch))
            .then_with(|| match (self.pre.is_empty(), other.pre.is_empty()) {
                (true, true) => Ordering::Equal,
                (true, false) => Ordering::Greater,
                (false, true) => Ordering::Less,
                (false, false) => self.pre.cmp(&other.pre),
            })
    }
}

impl PartialOrd for SemVer {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

fn normalize_version_str(raw: &str) -> &str {
    raw.trim().trim_start_matches(['v', 'V'])
}

fn parse_semver(raw: &str) -> Option<SemVer> {
    let clean = normalize_version_str(raw);
    let without_build = clean.split('+').next().unwrap_or(clean);
    let (core, pre_raw) = match without_build.split_once('-') {
        Some((c, p)) => (c, Some(p)),
        None => (without_build, None),
    };
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next()?.parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    if parts.next().is_some() {
        return None;
    }
    let pre = match pre_raw {
        Some(p) if !p.is_empty() => p
            .split('.')
            .map(|seg| match seg.parse::<u64>() {
                Ok(n) => PreIdent::Numeric(n),
                Err(_) => PreIdent::Alpha(seg.to_ascii_lowercase()),
            })
            .collect(),
        _ => Vec::new(),
    };
    Some(SemVer {
        major,
        minor,
        patch,
        pre,
    })
}

fn trim_notes(body: Option<&str>) -> String {
    let compact: Vec<&str> = body
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .take(6)
        .collect();
    let joined = compact.join("\n");
    let count = joined.chars().count();
    if count <= MAX_NOTES_CHARS {
        joined
    } else {
        let clipped: String = joined.chars().take(MAX_NOTES_CHARS).collect();
        format!("{clipped}…")
    }
}

fn extract_date(published_at: Option<String>) -> Option<String> {
    published_at.and_then(|s| {
        let trimmed = s.trim();
        if trimmed.len() >= 10 {
            Some(trimmed[..10].to_owned())
        } else if !trimmed.is_empty() {
            Some(trimmed.to_owned())
        } else {
            None
        }
    })
}

fn evaluate_releases(
    current_raw: &str,
    body: &str,
    tag_prefix: &str,
) -> LanpathResult<AppUpdateCheck> {
    let current_clean = normalize_version_str(current_raw).to_owned();
    let current_ver = parse_semver(&current_clean)
        .ok_or_else(|| LanpathError::Client(format!("当前应用版本号格式无效：{current_raw}")))?;
    let include_prerelease = !current_ver.pre.is_empty();

    let releases: Vec<GithubReleaseDto> = serde_json::from_str(body)
        .map_err(|e| LanpathError::Client(format!("解析 GitHub 发布列表失败：{e}")))?;

    let mut best: Option<(SemVer, AppReleaseInfo)> = None;
    for dto in releases {
        if dto.draft {
            continue;
        }
        let Some(version) = dto.tag_name.strip_prefix(tag_prefix) else {
            continue;
        };
        let Some(ver) = parse_semver(version) else {
            continue;
        };
        let is_pre = dto.prerelease || !ver.pre.is_empty();
        if is_pre && !include_prerelease {
            continue;
        }
        let info = AppReleaseInfo {
            version: version.to_owned(),
            title: dto
                .name
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(&dto.tag_name)
                .to_owned(),
            tag_name: dto.tag_name,
            notes: trim_notes(dto.body.as_deref()),
            html_url: dto
                .html_url
                .filter(|u| u.starts_with("https://") || u.starts_with("http://"))
                .unwrap_or_else(|| PROJECT_RELEASES_URL.to_owned()),
            published_at: extract_date(dto.published_at),
            prerelease: is_pre,
        };
        let replace = match &best {
            None => true,
            Some((best_ver, _)) => ver > *best_ver,
        };
        if replace {
            best = Some((ver, info));
        }
    }

    match best {
        Some((best_ver, release)) if best_ver > current_ver => {
            Ok(AppUpdateCheck::UpdateAvailable {
                current: current_clean,
                release,
            })
        }
        Some((_, release)) => Ok(AppUpdateCheck::UpToDate {
            current: current_clean,
            latest: Some(release),
        }),
        None => Ok(AppUpdateCheck::UpToDate {
            current: current_clean,
            latest: None,
        }),
    }
}

/// 从默认 GitHub Releases 接口检查 Lanpath 最新版本，自动遵循当前数据目录保存的请求代理与 GitHub 代理前缀。
pub async fn check_latest_release(
    data_dir: &Path,
    current_version: &str,
) -> LanpathResult<AppUpdateCheck> {
    let cfg = ClientConfig::load_for_requests(data_dir)?;
    check_latest_release_with_config(&cfg, current_version, GITHUB_RELEASES_API).await
}

/// 检查 Android 应用发布，使用独立的 mobile/v 标签。
pub async fn check_latest_mobile_release(
    data_dir: &Path,
    current_version: &str,
) -> LanpathResult<AppUpdateCheck> {
    let cfg = ClientConfig::load_for_requests(data_dir)?;
    check_release_feed(&cfg, current_version, GITHUB_RELEASES_API, "mobile/v").await
}

/// 使用指定配置与接口地址检查版本（供测试或自定义镜像端点调用）。
pub async fn check_latest_release_with_config(
    cfg: &ClientConfig,
    current_version: &str,
    api_url: &str,
) -> LanpathResult<AppUpdateCheck> {
    check_release_feed(cfg, current_version, api_url, "v").await
}

async fn check_release_feed(
    cfg: &ClientConfig,
    current_version: &str,
    api_url: &str,
    tag_prefix: &str,
) -> LanpathResult<AppUpdateCheck> {
    let request_url = apply_github_proxy_prefix(api_url, &cfg.github_proxy_prefix);
    let client = request_client_builder(cfg)?
        .timeout(REQUEST_TIMEOUT)
        .user_agent(format!("Lanpath/{current_version}"))
        .build()
        .map_err(|_| LanpathError::Client("无法创建版本检查客户端".into()))?;

    let resp = client
        .get(&request_url)
        .header(reqwest::header::ACCEPT, "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| {
            let base = format!("连接更新服务器失败：{}", e.without_url());
            if is_github_url(api_url) {
                LanpathError::Client(format!(
                    "{base}（可在「请求设置」中调整代理或 GitHub 代理前缀）"
                ))
            } else {
                LanpathError::Client(base)
            }
        })?;

    let status = resp.status();
    if status == reqwest::StatusCode::NOT_FOUND {
        return Ok(AppUpdateCheck::UpToDate {
            current: normalize_version_str(current_version).to_owned(),
            latest: None,
        });
    }
    if status == reqwest::StatusCode::FORBIDDEN || status == reqwest::StatusCode::TOO_MANY_REQUESTS
    {
        return Err(LanpathError::Client(
            "GitHub 接口频率受限，请稍后再试或直接前往项目 Releases 页面查看".into(),
        ));
    }
    if !status.is_success() {
        return Err(LanpathError::Client(format!(
            "更新服务器返回异常状态 HTTP {status}"
        )));
    }

    let body = resp
        .text()
        .await
        .map_err(|e| LanpathError::Client(format!("读取版本信息失败：{}", e.without_url())))?;
    evaluate_releases(current_version, &body, tag_prefix)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_ordering_handles_prereleases_and_numeric_segments() {
        let rc2 = parse_semver("v0.2.1-rc.2").unwrap();
        let rc3 = parse_semver("0.2.1-rc.3").unwrap();
        let rc10 = parse_semver("v0.2.1-rc.10").unwrap();
        let stable = parse_semver("v0.2.1").unwrap();
        let next = parse_semver("0.2.2").unwrap();
        assert!(rc2 < rc3);
        assert!(rc3 < rc10);
        assert!(rc10 < stable);
        assert!(stable < next);
    }

    #[test]
    fn evaluate_releases_detects_newer_prerelease_for_rc_build() {
        let json = r#"[
            {"tag_name":"v0.2.1-rc.4","name":"Lanpath 0.2.1-rc.4","body":"- Fix A\n- Fix B","html_url":"https://github.com/ybakiame/lanpath/releases/tag/v0.2.1-rc.4","published_at":"2026-11-26T10:00:00Z","draft":false,"prerelease":true},
            {"tag_name":"v0.2.1-rc.3","name":"Lanpath 0.2.1-rc.3","body":"","html_url":"https://github.com/ybakiame/lanpath/releases/tag/v0.2.1-rc.3","published_at":"2026-11-23T10:00:00Z","draft":false,"prerelease":true},
            {"tag_name":"v0.9.0","name":"Draft","body":"","draft":true,"prerelease":false}
        ]"#;
        let res = evaluate_releases("0.2.1-rc.3", json, "v").unwrap();
        match res {
            AppUpdateCheck::UpdateAvailable { current, release } => {
                assert_eq!(current, "0.2.1-rc.3");
                assert_eq!(release.version, "0.2.1-rc.4");
                assert_eq!(release.published_at.as_deref(), Some("2026-11-26"));
                assert!(release.prerelease);
            }
            other => panic!("expected UpdateAvailable, got {other:?}"),
        }
    }

    #[test]
    fn mobile_feed_ignores_desktop_and_panel_tags() {
        let json = r#"[
            {"tag_name":"v1.0.0"},
            {"tag_name":"panel/v2.0.0"},
            {"tag_name":"mobile/v0.2.1-rc.4","prerelease":true}
        ]"#;
        let result = evaluate_releases("0.2.1-rc.3", json, "mobile/v").unwrap();
        let AppUpdateCheck::UpdateAvailable { release, .. } = result else {
            panic!("expected a Mobile update");
        };
        assert_eq!(release.version, "0.2.1-rc.4");
        assert_eq!(release.tag_name, "mobile/v0.2.1-rc.4");
    }

    #[test]
    fn evaluate_releases_skips_prerelease_for_stable_build() {
        let json = r#"[
            {"tag_name":"v0.3.0-rc.1","name":"RC","prerelease":true,"draft":false},
            {"tag_name":"v0.2.1","name":"Stable","prerelease":false,"draft":false}
        ]"#;
        let res = evaluate_releases("0.2.1", json, "v").unwrap();
        match res {
            AppUpdateCheck::UpToDate { current, latest } => {
                assert_eq!(current, "0.2.1");
                assert_eq!(latest.unwrap().version, "0.2.1");
            }
            other => panic!("expected UpToDate, got {other:?}"),
        }
    }
}
