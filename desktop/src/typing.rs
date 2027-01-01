//! Lipi Lekhika typing in the app's text boxes: each key goes through a [`TypingContext`], and the
//! text right before the caret is replaced with its result (as in Lipi Lekhika's own desktop app,
//! `live_typing.rs`).
//!
//! Apart from GPUI: it works on the text, the selection (UTF-8 byte offsets) and a key, and
//! returns the edit to make.

use lipilekhika::Script;
use lipilekhika::typing::{
  DEFAULT_AUTO_CONTEXT_CLEAR_TIME_MS, TypingContext, TypingContextOptions,
};
use std::ops::Range;

/// Replace `range` with `text`; then the caret is at `caret`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edit {
  pub range: Range<usize>,
  pub text: String,
  pub caret: usize,
}

pub struct LiveTyping {
  ctx: TypingContext,
  /// The caret and the text length right after the last key: the context goes on only while the
  /// text before the caret is still what it typed.
  anchor: Option<(usize, usize)>,
}

impl LiveTyping {
  pub fn new() -> Self {
    let options = TypingContextOptions {
      auto_context_clear_time_ms: DEFAULT_AUTO_CONTEXT_CLEAR_TIME_MS,
      use_native_numerals: true,
      include_inherent_vowel: false,
    };
    Self {
      ctx: TypingContext::new(Script::Devanagari, Some(options)),
      anchor: None,
    }
  }

  /// The next key starts afresh.
  pub fn clear(&mut self) {
    self.ctx.clear_context();
    self.anchor = None;
  }

  pub fn key(&mut self, text: &str, selection: Range<usize>, key: char) -> Edit {
    let (start, end) = (
      selection.start.min(selection.end),
      selection.start.max(selection.end),
    );
    if start != end || self.anchor != Some((end, text.len())) {
      self.ctx.clear_context();
    }
    let diff = self.ctx.take_key_input_char(key);
    let mut from = start;
    if start == end {
      let mut chars = text[..start].char_indices().rev();
      for _ in 0..diff.to_delete_chars_count {
        from = chars.next().map_or(0, |(i, _)| i);
      }
    }
    let edit = Edit {
      range: from..end,
      caret: from + diff.diff_add_text.len(),
      text: diff.diff_add_text,
    };
    self.anchor = Some((edit.caret, text.len() - (end - from) + edit.text.len()));
    edit
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn typed(before: &str, caret: usize, keys: &str) -> String {
    let (mut lt, mut text, mut caret) = (LiveTyping::new(), before.to_string(), caret);
    for k in keys.chars() {
      let e = lt.key(&text, caret..caret, k);
      text.replace_range(e.range, &e.text);
      caret = e.caret;
    }
    text
  }

  #[test]
  fn types_devanagari() {
    assert_eq!(typed("", 0, "namaste"), "नमस्ते");
    assert_eq!(typed("", 0, "dharma"), "धर्म");
    assert_eq!(typed("[]", 1, "rAma"), "[राम]");
  }

  #[test]
  fn a_moved_caret_starts_afresh() {
    let mut lt = LiveTyping::new();
    let e = lt.key("", 0..0, 'k');
    assert_eq!(e.text, "क्");
    assert_eq!(lt.key("क्", 0..0, 'a').text, "अ");
  }

  #[test]
  fn replaces_a_selection() {
    let e = LiveTyping::new().key("abc", 0..2, 'k');
    assert_eq!((e.range, e.text.as_str()), (0..2, "क्"));
  }
}
