//! Is there a newer version? The releases of the repository on GitHub, those tagged `desktop@v…`.
//! Nothing is sent but the request itself (a plain User-Agent, no identifier).
//!
//! It asks some seconds after the start, then every 12 hours; after a failure it waits 5 minutes, then
//! twice as long each time, up to 12 hours, or as long as GitHub says when it limits the rate. The last
//! answer is kept in the settings, so a restart does not ask again.

use semver::Version;
use serde::{Deserialize, Serialize};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const REPO: &str = "shubhattin/sanskrit-tools";
const TAG: &str = "desktop@v";
/// Between two answers
pub const EVERY: Duration = Duration::from_secs(12 * 3600);
/// After the start, before the first question
pub const FIRST: Duration = Duration::from_secs(8);
const RETRY: Duration = Duration::from_secs(5 * 60);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Release {
  pub version: String,
  /// Its page
  pub url: String,
}

/// The last answer.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Checked {
  /// Seconds since 1970
  pub at: u64,
  /// A newer release than the running one, if there is one
  pub newer: Option<Release>,
}

/// What the About dialog says.
#[derive(Clone, Debug, PartialEq)]
pub enum Status {
  Idle,
  Checking,
  Failed(String),
}

pub fn now() -> u64 {
  SystemTime::now()
    .duration_since(UNIX_EPOCH)
    .map_or(0, |d| d.as_secs())
}

pub fn current() -> Version {
  Version::parse(env!("CARGO_PKG_VERSION")).expect("the crate's version is semver")
}

#[derive(Deserialize)]
struct Raw {
  tag_name: String,
  html_url: String,
  #[serde(default)]
  draft: bool,
  #[serde(default)]
  prerelease: bool,
}

/// Of a page of releases, the newest of ours that is newer than `current`. Pre-releases count only
/// for one who runs a pre-release.
fn newest(json: &str, current: &Version) -> Result<Option<Release>, String> {
  let all: Vec<Raw> =
    serde_json::from_str(json).map_err(|e| format!("GitHub's answer was not understood: {e}"))?;
  let mut best: Option<(Version, Release)> = None;
  for r in all.into_iter().filter(|r| !r.draft) {
    let Some(v) = r
      .tag_name
      .strip_prefix(TAG)
      .and_then(|v| Version::parse(v).ok())
    else {
      continue;
    };
    let wanted = !r.prerelease || !current.pre.is_empty();
    if wanted && v > *current && best.as_ref().is_none_or(|b| v > b.0) {
      let release = Release {
        version: v.to_string(),
        url: r.html_url,
      };
      best = Some((v, release));
    }
  }
  Ok(best.map(|b| b.1))
}

/// Why asking failed, and when to ask again.
pub struct Failure {
  pub why: String,
  /// As GitHub asked, when it limits the rate
  pub wait: Option<Duration>,
}

/// Asks GitHub (blocking: call it off the UI thread).
pub fn ask() -> Result<Option<Release>, Failure> {
  let agent = ureq::Agent::config_builder()
    .timeout_global(Some(Duration::from_secs(20)))
    .http_status_as_error(false)
    .build()
    .new_agent();
  let url = format!("https://api.github.com/repos/{REPO}/releases?per_page=40");
  let failed = |why: String| Failure { why, wait: None };
  let mut res = agent
    .get(&url)
    .header("Accept", "application/vnd.github+json")
    .header("X-GitHub-Api-Version", "2022-11-28")
    .header(
      "User-Agent",
      concat!("sanskrit-tools/", env!("CARGO_PKG_VERSION")),
    )
    .call()
    .map_err(|e| failed(format!("GitHub could not be reached ({e})")))?;
  let status = res.status().as_u16();
  let header = |n: &str| {
    let v = res.headers().get(n)?.to_str().ok()?;
    v.trim().parse::<u64>().ok()
  };
  if status == 403 || status == 429 {
    let wait = header("retry-after")
      .or_else(|| header("x-ratelimit-reset").map(|t| t.saturating_sub(now())));
    return Err(Failure {
      why: "GitHub asks to wait a while".into(),
      wait: wait.map(|s| Duration::from_secs(s.clamp(60, 24 * 3600))),
    });
  }
  if status != 200 {
    return Err(failed(format!("GitHub answered {status}")));
  }
  let body = res
    .body_mut()
    .read_to_string()
    .map_err(|e| failed(format!("GitHub's answer could not be read ({e})")))?;
  newest(&body, &current()).map_err(failed)
}

/// How long to wait after the `n`th failure in a row (1, 2, …).
pub fn backoff(n: u32) -> Duration {
  RETRY
    .saturating_mul(1 << n.saturating_sub(1).min(8))
    .min(EVERY)
}

/// How long until the next question, after the last answer.
pub fn due_in(last: Option<&Checked>) -> Duration {
  let Some(c) = last else { return FIRST };
  let since = Duration::from_secs(now().saturating_sub(c.at));
  EVERY.saturating_sub(since).max(FIRST)
}

#[cfg(test)]
mod tests {
  use super::*;

  fn page(items: &[(&str, bool)]) -> String {
    let one = |(t, pre): &(&str, bool)| {
      format!(r#"{{"tag_name":"{t}","html_url":"https://x/{t}","draft":false,"prerelease":{pre}}}"#)
    };
    format!("[{}]", items.iter().map(one).collect::<Vec<_>>().join(","))
  }

  #[test]
  fn the_newest_of_ours() {
    let json = page(&[
      ("desktop-data@v3", false),
      ("desktop@v0.3.0-alpha.1", true),
      ("desktop@v0.2.0", false),
      ("desktop@v0.1.0", false),
      ("v9.9.9", false),
    ]);
    let v = |s| Version::parse(s).unwrap();
    let got = |c| newest(&json, &v(c)).unwrap().map(|r| r.version);
    // a pre-release is offered to those who run one
    assert_eq!(got("0.1.0-alpha.1").as_deref(), Some("0.3.0-alpha.1"));
    assert_eq!(got("0.1.0").as_deref(), Some("0.2.0"));
    assert_eq!(got("0.2.0"), None);
    assert_eq!(got("1.0.0"), None);
    assert!(newest("{", &v("0.1.0")).is_err());
  }

  #[test]
  fn waits() {
    assert_eq!(backoff(1), Duration::from_secs(300));
    assert_eq!(backoff(2), Duration::from_secs(600));
    assert_eq!(backoff(40), EVERY);
    assert_eq!(due_in(None), FIRST);
    let fresh = Checked {
      at: now(),
      newer: None,
    };
    assert!(due_in(Some(&fresh)) > EVERY - Duration::from_secs(5));
    let old = Checked {
      at: now() - 13 * 3600,
      newer: None,
    };
    assert_eq!(due_in(Some(&old)), FIRST);
  }

  /// GitHub itself: `cargo test live_release_check -- --ignored`.
  #[test]
  #[ignore]
  fn live_release_check() {
    match ask() {
      Ok(r) => println!("newer: {r:?}"),
      Err(f) => panic!("{} {:?}", f.why, f.wait),
    }
  }
}
