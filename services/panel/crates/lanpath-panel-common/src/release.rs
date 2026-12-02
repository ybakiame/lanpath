//! GitHub release queries and semantic-version helpers.

use std::cmp::Ordering;
use std::time::Duration;

use chrono::{DateTime, Utc};
use semver::Version;
use serde::{Deserialize, Serialize};

use crate::{PanelError, PanelResult};

const GITHUB_API: &str = "https://api.github.com";
const USER_AGENT: &str = concat!("lanpath-panel/", env!("CARGO_PKG_VERSION"));

/// A GitHub release with its parsed semantic version.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Release {
    pub tag: String,
    pub version: Version,
    pub html_url: String,
    pub published_at: Option<DateTime<Utc>>,
}

/// Client scoped to one validated GitHub `owner/name` repository.
pub struct GitHubReleaseClient {
    client: reqwest::Client,
    repo: String,
    api_base: String,
}

impl GitHubReleaseClient {
    pub fn new(repo: &str) -> PanelResult<Self> {
        validate_repo(repo)?;
        let api_base = std::env::var("PROXYPANEL_RELEASE_API_BASE")
            .unwrap_or_else(|_| GITHUB_API.to_string())
            .trim_end_matches('/')
            .to_string();
        if !(api_base.starts_with("https://") || api_base.starts_with("http://")) {
            return Err(PanelError::Validation(
                "PROXYPANEL_RELEASE_API_BASE must be an HTTP(S) URL".to_string(),
            ));
        }
        let client = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .timeout(Duration::from_secs(30))
            .build()
            .map_err(|error| {
                PanelError::Release(format!("failed to build GitHub HTTP client: {error}"))
            })?;
        Ok(Self {
            client,
            repo: repo.to_string(),
            api_base,
        })
    }

    /// Return the newest stable, non-draft release.
    pub async fn latest_stable(&self) -> PanelResult<Release> {
        self.latest(false).await
    }

    /// An installed RC follows RC and stable releases. Other installs follow stable.
    pub async fn latest_update(&self, current: Option<&str>) -> PanelResult<Release> {
        let current = current.map(parse_version).transpose()?;
        self.latest(current.as_ref().is_some_and(is_release_candidate))
            .await
    }

    async fn latest(&self, include_rc: bool) -> PanelResult<Release> {
        let url = format!(
            "{}/repos/{}/releases?per_page=100",
            self.api_base, self.repo
        );
        let responses: Vec<ReleaseResponse> = self.get_json(&url).await?;
        select_latest(responses, include_rc)
    }

    /// Return a non-draft release by tag, accepting tags with or without `v`.
    /// Explicit prereleases are allowed for CLI testing; latest_stable remains stable-only.
    pub async fn by_tag(&self, tag: &str) -> PanelResult<Release> {
        let tag = format!("panel%2Fv{}", parse_version(tag)?);
        let url = format!("{}/repos/{}/releases/tags/{tag}", self.api_base, self.repo);
        let response: ReleaseResponse = self.get_json(&url).await?;
        if response.draft {
            return Err(PanelError::Release(format!(
                "release {tag} is a draft and cannot be installed"
            )));
        }
        Release::try_from(response)
    }

    async fn get_json<T: serde::de::DeserializeOwned>(&self, url: &str) -> PanelResult<T> {
        let response = self.client.get(url).send().await.map_err(|error| {
            PanelError::Release(format!("GitHub request failed for {url}: {error}"))
        })?;
        let status = response.status();
        if !status.is_success() {
            return Err(PanelError::Release(format!(
                "GitHub request failed for {url}: HTTP {status}"
            )));
        }
        response.json().await.map_err(|error| {
            PanelError::Release(format!("invalid GitHub JSON response from {url}: {error}"))
        })
    }
}

/// Parse a version, accepting the optional release-tag `v` prefix.
pub fn parse_version(value: &str) -> PanelResult<Version> {
    let value = value.strip_prefix("panel/").unwrap_or(value);
    let normalized = value.strip_prefix('v').unwrap_or(value);
    Version::parse(normalized).map_err(|error| {
        PanelError::Validation(format!("invalid semantic version '{value}': {error}"))
    })
}

/// Compare two semantic versions, accepting optional `v` prefixes.
pub fn compare_versions(current: &str, target: &str) -> PanelResult<Ordering> {
    Ok(parse_version(current)?.cmp(&parse_version(target)?))
}

pub fn validate_repo(repo: &str) -> PanelResult<()> {
    let valid_segment = |segment: &str| {
        !segment.is_empty()
            && !matches!(segment, "." | "..")
            && segment
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-' | '_'))
    };
    let mut segments = repo.split('/');
    let valid = matches!(segments.next(), Some(owner) if valid_segment(owner))
        && matches!(segments.next(), Some(name) if valid_segment(name))
        && segments.next().is_none();
    if valid {
        Ok(())
    } else {
        Err(PanelError::Validation(format!(
            "invalid GitHub repository '{repo}'; expected owner/name"
        )))
    }
}

#[derive(Debug, Deserialize)]
struct ReleaseResponse {
    tag_name: String,
    html_url: String,
    published_at: Option<DateTime<Utc>>,
    draft: bool,
    prerelease: bool,
}

impl TryFrom<ReleaseResponse> for Release {
    type Error = PanelError;

    fn try_from(response: ReleaseResponse) -> PanelResult<Self> {
        let version = parse_version(&response.tag_name)?;
        Ok(Self {
            tag: response.tag_name,
            version,
            html_url: response.html_url,
            published_at: response.published_at,
        })
    }
}

pub fn is_release_candidate(version: &Version) -> bool {
    version
        .pre
        .as_str()
        .split_once('.')
        .is_some_and(|(channel, number)| {
            channel == "rc"
                && !number.is_empty()
                && number.bytes().all(|byte| byte.is_ascii_digit())
        })
}

fn select_latest(responses: Vec<ReleaseResponse>, include_rc: bool) -> PanelResult<Release> {
    responses
        .into_iter()
        .filter(|response| response.tag_name.starts_with("panel/v") && !response.draft)
        .filter_map(|response| {
            let marked_prerelease = response.prerelease;
            let release = Release::try_from(response).ok()?;
            if release.version.pre.is_empty() && !marked_prerelease
                || include_rc && marked_prerelease && is_release_candidate(&release.version)
            {
                Some(release)
            } else {
                None
            }
        })
        .max_by(|left, right| left.version.cmp(&right.version))
        .ok_or_else(|| PanelError::Release("no eligible Panel releases found".to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn response(tag: &str, prerelease: bool) -> ReleaseResponse {
        ReleaseResponse {
            tag_name: tag.to_string(),
            html_url: format!("https://github.com/owner/repo/releases/tag/{tag}"),
            published_at: None,
            draft: false,
            prerelease,
        }
    }

    #[test]
    fn latest_stable_excludes_prereleases() {
        let release = select_latest(
            vec![
                response("panel/v1.2.0", false),
                response("v9.0.0", false),
                response("panel/v2.0.0-rc.1", true),
                response("panel/v1.3.0", false),
            ],
            false,
        )
        .unwrap();
        assert_eq!(release.version, Version::new(1, 3, 0));
    }

    #[test]
    fn rc_channel_skips_non_rc_prereleases_and_orders_rc_numbers() {
        let release = select_latest(
            vec![
                response("panel/v1.2.0", false),
                response("panel/v2.0.0-rc.9", true),
                response("panel/v2.0.0-rc.10", true),
                response("panel/v3.0.0-beta.1", true),
            ],
            true,
        )
        .unwrap();
        assert_eq!(release.tag, "panel/v2.0.0-rc.10");
    }

    #[test]
    fn explicit_prerelease_versions_are_valid() {
        let release = Release::try_from(response("v2.0.0-rc.1", true)).unwrap();
        assert_eq!(release.tag, "v2.0.0-rc.1");
        assert!(!release.version.pre.is_empty());
    }

    #[test]
    fn versions_accept_v_prefix_and_compare_semantically() {
        assert_eq!(parse_version("v1.2.3").unwrap(), Version::new(1, 2, 3));
        assert_eq!(
            compare_versions("1.10.0", "v1.9.9").unwrap(),
            Ordering::Greater
        );
    }

    #[test]
    fn repository_names_are_validated() {
        assert!(validate_repo("owner/repo").is_ok());
        assert!(validate_repo("owner/repo/extra").is_err());
        assert!(validate_repo("../repo").is_err());
        assert!(validate_repo("owner/").is_err());
    }
}
