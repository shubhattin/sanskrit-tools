//! The reader's settings: `sanskrit-tools/config.json` in the system's config folder.

use crate::theme::Look;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
  pub look: Look,
  pub zoom: f32,
  /// Works (slugs) search leaves out
  pub works_off: Vec<String>,
  /// Lipi Lekhika typing in the Sanskrit search bar
  pub typing: bool,
  /// The last searches, newest first
  pub recent: Vec<String>,
  /// The work (slug) last read in the word panel
  pub word_work: Option<String>,
  /// Ask GitHub now and then whether there is a newer version
  pub check_updates: bool,
  /// Its last answer
  pub update: Option<crate::update::Checked>,
  /// The newer version the reader said not to be told of again
  pub update_dismissed: Option<String>,
}

impl Default for Config {
  fn default() -> Self {
    Config {
      look: Look::System,
      zoom: 1.,
      works_off: vec![],
      typing: true,
      recent: vec![],
      word_work: None,
      check_updates: true,
      update: None,
      update_dismissed: None,
    }
  }
}

fn path() -> Option<PathBuf> {
  dirs::config_dir().map(|d| d.join("sanskrit-tools").join("config.json"))
}

impl Config {
  /// The saved settings; the defaults when there are none or they cannot be read.
  pub fn load() -> Config {
    let text = path()
      .and_then(|p| std::fs::read_to_string(p).ok())
      .unwrap_or_default();
    let mut c: Config = serde_json::from_str(&text).unwrap_or_default();
    c.zoom = if c.zoom.is_finite() {
      c.zoom.clamp(0.7, 1.8)
    } else {
      1.
    };
    c
  }

  pub fn save(&self) {
    let Some(p) = path() else { return };
    let write = || -> std::io::Result<()> {
      std::fs::create_dir_all(p.parent().unwrap_or(&p))?;
      std::fs::write(&p, serde_json::to_string_pretty(self)? + "\n")
    };
    if let Err(e) = write() {
      eprintln!("the settings could not be saved: {e}");
    }
  }
}
