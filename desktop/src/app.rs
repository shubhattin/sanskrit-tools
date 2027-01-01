//! The window: the sidebar, the search bar with its suggestions, the lists beside the text, the
//! tools' forms, and the page itself (`crate::blocks` draws it).

use crate::config::Config;
use crate::rich;
use crate::theme::{self, DEVA, Palette, pal};
use crate::typing::LiveTyping;
use dict_store::page::{self, Page, Route, Section};
use dict_store::types::{Dhatu, Suggestion, Sutra};
use dict_store::{OpenError, Store, labels};
use gpui_kit::assets::IconName;
use gpui_kit::component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
  AnyElement, App, AppContext as _, Context, Div, ElementId, Entity, FocusHandle, FontWeight,
  InteractiveElement as _, IntoElement, KeyDownEvent, ListAlignment, ListOffset, ListState,
  MouseButton, ParentElement as _, Render, ScrollStrategy, SharedString, Stateful,
  StatefulInteractiveElement as _, Styled as _, Subscription, Task, UniformListScrollHandle,
  Window, deferred, div, list, px, relative, uniform_list,
};
use sans_dict::translit::{deva_key, query_keys};
use sans_dict::vidyut::prakriya::LingaId;
use std::ops::Range;
use std::sync::Arc;
use std::time::Duration;

gpui_kit::actions!(
  sanskrit_tools,
  [FocusSearch, Back, Forward, ZoomIn, ZoomOut, ZoomReset, Quit]
);

/// Types a key into an `InputState` / `TextareaState` through Lipi Lekhika. True when it took it.
macro_rules! type_key {
  ($state:expr, $live:expr, $event:expr, $window:expr, $cx:expr) => {{
    let k = &$event.keystroke;
    let m = &k.modifiers;
    let ch = k.key_char.as_deref().and_then(|s| {
      let mut c = s.chars();
      c.next().filter(|x| c.next().is_none() && !x.is_control())
    });
    match ch {
      Some(ch) if !(m.control || m.alt || m.platform || m.function) => {
        let (text, sel) = {
          let s = $state.read($cx);
          (s.value().to_string(), s.selected_range())
        };
        let e = $live.key(&text, sel, ch);
        $state.update($cx, |s, cx| {
          s.set_selected_range(e.range.clone(), cx);
          s.replace(e.text.clone(), $window, cx);
        });
        $cx.stop_propagation();
        true
      }
      _ => {
        // arrows, Backspace, shortcuts: the next key starts afresh
        $live.clear();
        false
      }
    }
  }};
}

pub struct AppView {
  pub store: Option<Arc<Store>>,
  error: Option<String>,
  config: Config,
  pub route: Route,
  pub page: Page,
  pub list: ListState,
  loading: bool,
  back: Vec<(Route, ListOffset)>,
  forward: Vec<(Route, ListOffset)>,

  search: Entity<InputState>,
  search_live: LiveTyping,
  english: bool,
  suggestions: Vec<Suggestion>,
  picked: Option<usize>,

  /// The box over a side list (a headword, a sūtra, a root), and the nouns' stem
  filter: Entity<InputState>,
  filter_live: LiveTyping,
  tool: Entity<TextareaState>,
  tool_live: LiveTyping,

  /// The sūtras / roots with their search keys, and which of them the filter leaves
  sutras: Arc<Vec<(Sutra, String)>>,
  dhatus: Arc<Vec<(Dhatu, String)>>,
  shown: Vec<usize>,
  gana: Option<i64>,
  side: UniformListScrollHandle,
  /// The section the filter and tool boxes are filled for
  boxes_for: Option<Section>,

  pub copied: Option<usize>,
  focus: FocusHandle,
  load_task: Option<Task<()>>,
  suggest_task: Option<Task<()>>,
  copied_task: Option<Task<()>>,
  _subscriptions: Vec<Subscription>,
}

/// A clickable piece with a hover colour.
pub fn press(id: impl Into<ElementId>, p: &Palette) -> Stateful<Div> {
  let hover = p.accent;
  div().id(id).cursor_pointer().hover(move |s| s.bg(hover))
}

/// The same, or the chosen one of several, filled with the main colour.
fn press_or_on(id: impl Into<ElementId>, on: bool, p: &Palette) -> Stateful<Div> {
  if on {
    div()
      .id(id)
      .cursor_pointer()
      .bg(p.primary)
      .text_color(p.primary_fg)
  } else {
    press(id, p)
  }
}

pub fn deva(t: impl Into<SharedString>) -> Div {
  div().font_family(DEVA).child(t.into())
}

impl AppView {
  pub fn new(
    store: Result<Store, OpenError>,
    config: Config,
    route: Route,
    window: &mut Window,
    cx: &mut Context<Self>,
  ) -> Self {
    let (store, error) = match store {
      Ok(s) => (Some(Arc::new(s)), None),
      Err(e) => (None, Some(e.to_string())),
    };
    let search = cx.new(|cx| InputState::new(window, cx).placeholder(Self::search_hint(false)));
    let filter = cx.new(|cx| InputState::new(window, cx));
    let tool = cx.new(|cx| TextareaState::new(window, cx).soft_wrap(true));
    let subs = vec![
      cx.subscribe_in(
        &search,
        window,
        |this, _, e: &InputEvent, window, cx| match e {
          InputEvent::Change => this.suggest(cx),
          InputEvent::PressEnter { .. } => this.submit_search(window, cx),
          InputEvent::Blur => {
            this.search_live.clear();
            this.close_suggestions(cx);
          }
          InputEvent::Focus => {}
        },
      ),
      cx.subscribe_in(
        &filter,
        window,
        |this, _, e: &InputEvent, window, cx| match e {
          InputEvent::Change => this.filter_changed(window, cx),
          InputEvent::PressEnter { .. } => this.filter_entered(window, cx),
          InputEvent::Blur => this.filter_live.clear(),
          InputEvent::Focus => {}
        },
      ),
      cx.subscribe_in(&tool, window, |this, _, e: &InputEvent, _, _| {
        if let InputEvent::Blur = e {
          this.tool_live.clear();
        }
      }),
      cx.observe_window_appearance(window, |this, _, cx| {
        theme::apply(this.config.look, this.config.zoom, cx)
      }),
    ];
    if let Some(s) = store.clone() {
      // the side lists with their keys; then what the first search would wait for
      cx.spawn(async move |this, cx| {
        let s2 = s.clone();
        let made = cx
          .background_executor()
          .spawn(async move {
            let sutras = s2.sutras().unwrap_or_default().into_iter().map(|x| {
              let k = deva_key(&x.text);
              (x, k)
            });
            let dhatus = s2.dhatus().unwrap_or_default().into_iter().map(|x| {
              let k = deva_key(&x.root);
              (x, k)
            });
            (
              Arc::new(sutras.collect::<Vec<_>>()),
              Arc::new(dhatus.collect::<Vec<_>>()),
            )
          })
          .await;
        let _ = this.update(cx, |this, cx| {
          (this.sutras, this.dhatus) = made;
          this.refilter();
          this.reveal();
          cx.notify();
        });
        cx.background_executor()
          .spawn(async move { s.warm_up() })
          .await;
      })
      .detach();
    }
    let mut this = AppView {
      store,
      error,
      config,
      route: Route::Home,
      page: Page::default(),
      list: ListState::new(0, ListAlignment::Top, px(900.)),
      loading: false,
      back: vec![],
      forward: vec![],
      search,
      search_live: LiveTyping::new(),
      english: false,
      suggestions: vec![],
      picked: None,
      filter,
      filter_live: LiveTyping::new(),
      tool,
      tool_live: LiveTyping::new(),
      sutras: Default::default(),
      dhatus: Default::default(),
      shown: vec![],
      gana: None,
      side: UniformListScrollHandle::new(),
      boxes_for: None,
      copied: None,
      focus: cx.focus_handle(),
      load_task: None,
      suggest_task: None,
      copied_task: None,
      _subscriptions: subs,
    };
    this.show(route, None, window, cx);
    this.search.update(cx, |s, cx| s.focus(window, cx));
    this
  }

  fn search_hint(english: bool) -> &'static str {
    if english {
      "Search the English meanings: fire, son of…"
    } else {
      "पदम् अन्विष्यताम् — dharma, rAmeNa, धर्म…"
    }
  }

  // ---- navigation ----

  /// Goes to a screen; the one shown now goes on the back list.
  pub fn go(&mut self, route: Route, window: &mut Window, cx: &mut Context<Self>) {
    if route != self.route {
      self
        .back
        .push((self.route.clone(), self.list.logical_scroll_top()));
      self.forward.clear();
    }
    self.show(route, None, window, cx);
  }

  fn step(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
    let (from, to) = if forward {
      (&mut self.forward, &mut self.back)
    } else {
      (&mut self.back, &mut self.forward)
    };
    if let Some((route, at)) = from.pop() {
      to.push((self.route.clone(), self.list.logical_scroll_top()));
      self.show(route, Some(at), window, cx);
    }
  }

  fn show(
    &mut self,
    route: Route,
    at: Option<ListOffset>,
    window: &mut Window,
    cx: &mut Context<Self>,
  ) {
    self.close_suggestions(cx);
    self.copied = None;
    self.fill_boxes(&route, window, cx);
    let same_place = matches!((&self.route, &route), (Route::Dhatu { id: a, .. }, Route::Dhatu { id: b, .. }) if a == b)
      || matches!(
        (&self.route, &route),
        (Route::Noun { .. }, Route::Noun { .. })
      );
    let at = at.or_else(|| same_place.then(|| self.list.logical_scroll_top()));
    self.route = route.clone();
    self.reveal();
    let Some(store) = self.store.clone() else {
      return;
    };
    self.loading = true;
    let off = &self.config.works_off;
    let works = (!off.is_empty()).then(|| {
      store
        .dictionaries()
        .iter()
        .filter(|d| !off.contains(&d.slug))
        .map(|d| d.id)
        .collect::<Vec<_>>()
    });
    // (a task replaced is a task dropped: an older page never lands on a newer one)
    self.load_task = Some(cx.spawn(async move |this, cx| {
      let page = cx
        .background_executor()
        .spawn(async move { page::load(&store, &route, works) })
        .await;
      let _ = this.update(cx, |this, cx| {
        this.list.reset(page.blocks.len());
        if let Some(at) = at {
          this.list.scroll_to(at);
        }
        this.page = page;
        this.loading = false;
        cx.notify();
      });
    }));
    cx.notify();
  }

  /// The boxes show what the screen is about.
  fn fill_boxes(&mut self, route: &Route, window: &mut Window, cx: &mut Context<Self>) {
    if let Route::Search { q, english } = route {
      self.set_english(*english, window, cx);
      self.search_live.clear();
      self.search.update(cx, |s, cx| {
        if s.value() != q.as_str() {
          s.set_value(q.clone(), window, cx);
        }
      });
    }
    let section = route.section();
    if self.boxes_for != Some(section) {
      self.boxes_for = Some(section);
      self.filter_live.clear();
      let hint = match section {
        Section::Works => "Go to a headword…",
        Section::Sutras => "A sūtra or its number: 6.1.77",
        Section::Dhatus => "A root, its meaning or number",
        _ => "प्रातिपदिकम् — rAma, nadI…",
      };
      self.filter.update(cx, |s, cx| {
        s.set_value("", window, cx);
        s.set_placeholder(hint, window, cx);
      });
      let hint = match section {
        Section::Chandas => "A verse, with its line breaks or daṇḍas",
        Section::Cheda => {
          "A passage of any length, in Devanagari or typed: dharmakShetre kurukShetre…"
        }
        _ => "रामश्चैव — a word or phrase to split, or words to join",
      };
      self.tool.update(cx, |s, cx| {
        s.set_value("", window, cx);
        s.set_placeholder(hint, window, cx);
      });
      self.refilter();
    }
    let tool = match route {
      Route::Split(t) | Route::Join(t) | Route::Cheda(t) | Route::Chandas(t) => Some(t.clone()),
      _ => None,
    };
    if let Some(t) = tool {
      self.tool_live.clear();
      self.tool.update(cx, |s, cx| {
        if s.value() != t.as_str() {
          s.set_value(t, window, cx);
        }
      });
    }
    if let Route::Noun {
      stem: sans_dict::vidyut::prakriya::StemArgs::Basic { stem },
      ..
    } = route
    {
      self.filter_live.clear();
      self.filter.update(cx, |s, cx| {
        if s.value() != stem.as_str() {
          s.set_value(stem.clone(), window, cx);
        }
      });
    }
  }

  /// Scrolls the side list to what is open.
  fn reveal(&mut self) {
    let ix = match &self.route {
      Route::Work { seq, .. } => Some(*seq as usize),
      Route::Sutra(id) => self
        .shown
        .iter()
        .position(|i| self.sutras.get(*i).is_some_and(|s| s.0.id == *id)),
      Route::Dhatu { id, .. } => self
        .shown
        .iter()
        .position(|i| self.dhatus.get(*i).is_some_and(|d| d.0.id == *id)),
      _ => None,
    };
    if let Some(ix) = ix {
      self.side.scroll_to_item(ix, ScrollStrategy::Nearest);
    }
  }

  // ---- search bar ----

  fn set_english(&mut self, on: bool, window: &mut Window, cx: &mut Context<Self>) {
    if self.english != on {
      self.english = on;
      self.search_live.clear();
      self.search.update(cx, |s, cx| {
        s.set_placeholder(Self::search_hint(on), window, cx)
      });
      self.close_suggestions(cx);
    }
  }

  fn close_suggestions(&mut self, cx: &mut Context<Self>) {
    self.suggest_task = None;
    self.picked = None;
    if !self.suggestions.is_empty() {
      self.suggestions.clear();
      cx.notify();
    }
  }

  fn suggest(&mut self, cx: &mut Context<Self>) {
    let q = self.search.read(cx).value().trim().to_string();
    let Some(store) = self
      .store
      .clone()
      .filter(|_| !self.english && !q.is_empty())
    else {
      self.close_suggestions(cx);
      return;
    };
    self.picked = None;
    self.suggest_task = Some(cx.spawn(async move |this, cx| {
      cx.background_executor()
        .timer(Duration::from_millis(40))
        .await;
      let found = cx
        .background_executor()
        .spawn(async move { store.suggest(&q, 9).unwrap_or_default() })
        .await;
      let _ = this.update(cx, |this, cx| {
        this.suggestions = found;
        cx.notify();
      });
    }));
  }

  fn submit_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
    let picked = self
      .picked
      .and_then(|i| self.suggestions.get(i))
      .map(|s| s.headword.clone());
    let q = picked.unwrap_or_else(|| self.search.read(cx).value().trim().to_string());
    if !q.is_empty() {
      self.go(
        Route::Search {
          q,
          english: self.english,
        },
        window,
        cx,
      );
    }
  }

  fn search_key(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
    let k = &e.keystroke;
    let m = &k.modifiers;
    let key = k.key.to_lowercase();
    if m.alt && !m.control && !m.platform && (key == "x" || key == "c") {
      self.set_english(!self.english, window, cx);
      cx.stop_propagation();
      cx.notify();
      return;
    }
    if !m.modified() && matches!(key.as_str(), "up" | "down") {
      let n = self.suggestions.len();
      if n == 0 {
        self.set_english(!self.english, window, cx);
      } else {
        self.picked = match (self.picked, key == "down") {
          (None, true) => Some(0),
          (None, false) => Some(n - 1),
          (Some(i), true) => (i + 1 < n).then_some(i + 1),
          (Some(i), false) => i.checked_sub(1),
        };
      }
      cx.stop_propagation();
      cx.notify();
      return;
    }
    if key == "escape" {
      self.close_suggestions(cx);
      return;
    }
    if !self.english
      && self.config.typing
      && type_key!(self.search, self.search_live, e, window, cx)
    {
      self.suggest(cx);
    }
  }

  // ---- side lists and tools ----

  fn filter_key(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
    // An English work's headwords and English meanings are typed as they are; numbers too.
    let latin = match &self.route {
      Route::Work { dict, .. } => self
        .store
        .as_ref()
        .and_then(|s| s.dictionary(*dict))
        .is_some_and(|d| d.src_lang == "en"),
      _ => false,
    };
    let digit = e
      .keystroke
      .key_char
      .as_deref()
      .is_some_and(|c| c.chars().all(|c| c.is_ascii_digit() || c == '.'));
    if !latin && !digit && type_key!(self.filter, self.filter_live, e, window, cx) {
      self.filter_changed(window, cx);
    }
  }

  fn tool_key(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
    let m = &e.keystroke.modifiers;
    if e.keystroke.key == "enter" && (m.control || m.platform) {
      self.run_tool(window, cx);
      cx.stop_propagation();
      return;
    }
    let _ = type_key!(self.tool, self.tool_live, e, window, cx);
  }

  fn filter_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
    match self.route.section() {
      Section::Sutras | Section::Dhatus => {
        self.refilter_with(self.filter.read(cx).value().trim().to_string());
        self.side.scroll_to_item(0, ScrollStrategy::Top);
        cx.notify();
      }
      Section::Works => self.jump(window, cx),
      _ => {}
    }
  }

  fn filter_entered(&mut self, window: &mut Window, cx: &mut Context<Self>) {
    let to = match self.route.section() {
      Section::Nouns => {
        let stem = self.filter.read(cx).value().trim().to_string();
        let linga = match &self.route {
          Route::Noun { linga, .. } => *linga,
          _ => LingaId::Pum,
        };
        (!stem.is_empty()).then(|| Route::noun(&stem, linga))
      }
      Section::Sutras => self
        .shown
        .first()
        .map(|i| Route::Sutra(self.sutras[*i].0.id.clone())),
      Section::Dhatus => self
        .shown
        .first()
        .map(|i| Route::dhatu(self.dhatus[*i].0.id)),
      _ => None,
    };
    if let Some(r) = to {
      self.go(r, window, cx);
    }
  }

  /// In a work: to the first entry of what is typed.
  fn jump(&mut self, window: &mut Window, cx: &mut Context<Self>) {
    let q = self.filter.read(cx).value().trim().to_string();
    let (Route::Work { dict, .. }, Some(s), false) = (&self.route, &self.store, q.is_empty())
    else {
      return;
    };
    let dict = *dict;
    if let Ok(Some(seq)) = s.browse_jump(dict, &q) {
      self.show(Route::Work { dict, seq }, None, window, cx);
      self.side.scroll_to_item(seq as usize, ScrollStrategy::Top);
    }
  }

  fn refilter(&mut self) {
    self.refilter_with(String::new());
  }

  fn refilter_with(&mut self, q: String) {
    let lower = q.to_lowercase();
    // ०१.१ and 1.1 alike, without the padding of the ids (6.1.077)
    let number = |s: &str| -> String {
      let parts: Vec<&str> = s.split('.').collect();
      parts
        .iter()
        .map(|p| p.trim_start_matches('0'))
        .collect::<Vec<_>>()
        .join(".")
    };
    let nq = number(&q);
    let is_number = q.starts_with(|c: char| c.is_ascii_digit());
    let keys = query_keys(&q);
    let by_key = |k: &str| keys.iter().any(|x| k.contains(x.as_str()));
    self.shown = match self.route.section() {
      Section::Sutras => (0..self.sutras.len())
        .filter(|i| {
          let (s, k) = &self.sutras[*i];
          q.is_empty()
            || if is_number {
              number(&s.id).starts_with(&nq)
            } else {
              by_key(k)
            }
        })
        .collect(),
      Section::Dhatus => {
        let mut v: Vec<usize> = (0..self.dhatus.len())
          .filter(|i| {
            let (d, k) = &self.dhatus[*i];
            self.gana.is_none_or(|g| d.gana == g)
              && (q.is_empty()
                || if is_number {
                  number(&d.number).starts_with(&nq)
                } else {
                  by_key(k)
                    || d.artha.contains(&q)
                    || d
                      .extra
                      .as_deref()
                      .is_some_and(|e| e.to_lowercase().contains(&lower))
                })
          })
          .collect();
        // the root itself first
        v.sort_by_key(|i| !keys.contains(&self.dhatus[*i].1));
        v
      }
      _ => vec![],
    };
  }

  fn run_tool(&mut self, window: &mut Window, cx: &mut Context<Self>) {
    let t = self.tool.read(cx).value().to_string();
    let to = match &self.route {
      Route::Join(_) => Route::Join(t),
      _ => match self.route.section() {
        Section::Cheda => Route::Cheda(t),
        Section::Chandas => Route::Chandas(t),
        _ => Route::Split(t),
      },
    };
    self.go(to, window, cx);
  }

  // ---- settings ----

  fn set_zoom(&mut self, z: f32, cx: &mut Context<Self>) {
    self.config.zoom = (z * 20.).round() / 20.;
    self.config.zoom = self.config.zoom.clamp(0.7, 1.8);
    self.settings_changed(cx);
    self.list.remeasure();
  }

  fn settings_changed(&mut self, cx: &mut Context<Self>) {
    theme::apply(self.config.look, self.config.zoom, cx);
    let c = self.config.clone();
    cx.background_executor()
      .spawn(async move { c.save() })
      .detach();
    cx.notify();
  }

  fn toggle_work(&mut self, slugs: Vec<String>, on: bool, cx: &mut Context<Self>) {
    self.config.works_off.retain(|s| !slugs.contains(s));
    if !on {
      self.config.works_off.extend(slugs);
    }
    self.settings_changed(cx);
  }

  pub fn copy(&mut self, ix: usize, text: String, cx: &mut Context<Self>) {
    cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(text));
    self.copied = Some(ix);
    self.copied_task = Some(cx.spawn(async move |this, cx| {
      cx.background_executor()
        .timer(Duration::from_millis(1400))
        .await;
      let _ = this.update(cx, |this, cx| {
        this.copied = None;
        cx.notify();
      });
    }));
    cx.notify();
  }

  #[cfg(test)]
  pub fn search_text(&self, cx: &App) -> String {
    self.search.read(cx).value().to_string()
  }

  #[cfg(test)]
  pub fn suggestion_words(&self) -> Vec<String> {
    self
      .suggestions
      .iter()
      .map(|s| s.headword.clone())
      .collect()
  }

  // ---- view ----

  fn nav(
    &self,
    icon: IconName,
    name: &'static str,
    hint: &'static str,
    to: Route,
    cx: &mut Context<Self>,
  ) -> impl IntoElement + use<> {
    let p = pal(cx);
    let on = self.route.section() == to.section();
    press(name, &p)
      .flex()
      .items_center()
      .gap_2p5()
      .px_2p5()
      .py_1p5()
      .rounded(px(8.))
      .when(on, |d| d.bg(p.accent))
      .child(
        Icon::new(icon)
          .small()
          .text_color(if on { p.primary } else { p.muted_fg }),
      )
      .child(
        v_flex()
          .child(
            deva(name)
              .text_sm()
              .line_height(relative(1.35))
              .when(on, |d| d.font_weight(FontWeight::BOLD)),
          )
          .child(
            div()
              .text_xs()
              .line_height(relative(1.3))
              .text_color(p.muted_fg)
              .child(hint),
          ),
      )
      .on_click(cx.listener(move |this, _, window, cx| this.go(to.clone(), window, cx)))
  }

  fn sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
    let p = pal(cx);
    let first_sutra = self
      .sutras
      .first()
      .map(|s| s.0.id.clone())
      .unwrap_or_else(|| "1.1.001".into());
    let first_dhatu = self.dhatus.first().map(|d| d.0.id).unwrap_or(1);
    let look = self.config.look;
    v_flex()
      .w(px(196. * self.config.zoom))
      .flex_none()
      .h_full()
      .p_2()
      .gap_0p5()
      .bg(p.side)
      .border_r_1()
      .border_color(p.border)
      .child(
        press("home", &p)
          .flex()
          .items_center()
          .gap_2()
          .px_2()
          .py_2()
          .mb_1()
          .rounded(px(8.))
          .child(
            div()
              .size(px(30. * self.config.zoom))
              .rounded(px(8.))
              .bg(gpui_kit::rgb(0x4f46e5))
              .text_color(gpui_kit::white())
              .flex()
              .items_center()
              .justify_center()
              .child(deva("अ").font_weight(FontWeight::BOLD)),
          )
          .child(div().font_weight(FontWeight::BOLD).child(crate::NAME))
          .on_click(cx.listener(|this, _, window, cx| this.go(Route::Home, window, cx))),
      )
      .child(self.nav(IconName::Search, "अन्वेषणम्", "Search", Route::Home, cx))
      .child(self.nav(IconName::Library, "कोशाः", "Dictionaries", Route::Works, cx))
      .child(self.nav(
        IconName::ScrollText,
        "सूत्राणि",
        "Aṣṭādhyāyī",
        Route::Sutra(first_sutra),
        cx,
      ))
      .child(self.nav(
        IconName::Sprout,
        "धातवः",
        "Roots and their forms",
        Route::dhatu(first_dhatu),
        cx,
      ))
      .child(self.nav(
        IconName::Table2,
        "नामरूपाणि",
        "Declension",
        Route::noun("", LingaId::Pum),
        cx,
      ))
      .child(self.nav(
        IconName::Combine,
        "सन्धिः",
        "Split and join",
        Route::Split(String::new()),
        cx,
      ))
      .child(self.nav(
        IconName::TextSearch,
        "पदच्छेदः",
        "Read a passage",
        Route::Cheda(String::new()),
        cx,
      ))
      .child(self.nav(
        IconName::Music,
        "छन्दः",
        "Meter",
        Route::Chandas(String::new()),
        cx,
      ))
      .child(div().flex_1())
      .child(
        h_flex()
          .gap_1()
          .child(
            self
              .icon_button("look", IconName::SunMoon, &p)
              .tooltip(tip(format!("Theme: {}", look.label())))
              .on_click(cx.listener(|this, _, _, cx| {
                this.config.look = this.config.look.next();
                this.settings_changed(cx);
              })),
          )
          .child(
            self
              .text_button("smaller", "A−", &p)
              .tooltip(tip("Smaller text"))
              .on_click(cx.listener(|this, _, _, cx| {
                let z = this.config.zoom - 0.1;
                this.set_zoom(z, cx)
              })),
          )
          .child(
            self
              .text_button("larger", "A+", &p)
              .tooltip(tip("Larger text"))
              .on_click(cx.listener(|this, _, _, cx| {
                let z = this.config.zoom + 0.1;
                this.set_zoom(z, cx)
              })),
          )
          .child(div().flex_1())
          .child(
            self
              .icon_button("about", IconName::Info, &p)
              .tooltip(tip("About"))
              .on_click(cx.listener(|this, _, window, cx| this.go(Route::About, window, cx))),
          ),
      )
  }

  fn icon_button(&self, id: &'static str, icon: IconName, p: &Palette) -> Stateful<Div> {
    press(id, p)
      .p_1p5()
      .rounded(px(7.))
      .child(Icon::new(icon).small().text_color(p.muted_fg))
  }

  fn text_button(&self, id: &'static str, t: &'static str, p: &Palette) -> Stateful<Div> {
    press(id, p)
      .px_1p5()
      .py_1()
      .rounded(px(7.))
      .text_sm()
      .text_color(p.muted_fg)
      .child(t)
  }

  fn top_bar(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
    let p = pal(cx);
    let suggestions =
      (!self.suggestions.is_empty()).then(|| deferred(self.suggestion_list(cx)).with_priority(1));
    let mode = |en: bool, id: &'static str, label: &'static str, hint: &'static str| {
      let on = self.english == en;
      press_or_on(id, on, &p)
        .px_2p5()
        .py_1()
        .rounded(px(6.))
        .text_sm()
        .when(!on, |d| d.text_color(p.muted_fg))
        .child(rich::text(label))
        .tooltip(tip(hint))
        .on_click(cx.listener(move |this, _, window, cx| {
          this.set_english(en, window, cx);
          this.search.update(cx, |s, cx| s.focus(window, cx));
          cx.notify();
        }))
    };
    let typing = self.config.typing && !self.english;
    let arrow = |id: &'static str, icon, on: bool, fwd: bool, hint: &'static str| {
      self
        .icon_button(id, icon, &p)
        .when(!on, |d| d.opacity(0.35))
        .tooltip(tip(hint))
        .on_click(cx.listener(move |this, _, window, cx| this.step(fwd, window, cx)))
    };
    h_flex()
      .relative()
      .flex_none()
      .gap_2()
      .px_3()
      .py_2()
      .border_b_1()
      .border_color(p.border)
      .child(
        h_flex()
          .child(arrow(
            "back",
            IconName::ArrowLeft,
            !self.back.is_empty(),
            false,
            "Back (Alt ←)",
          ))
          .child(arrow(
            "forward",
            IconName::ArrowRight,
            !self.forward.is_empty(),
            true,
            "Forward (Alt →)",
          )),
      )
      .child(
        div()
          .relative()
          .flex_1()
          .capture_key_down(cx.listener(Self::search_key))
          .child(
            Input::new(&self.search)
              .large()
              .font_family(DEVA)
              .prefix(Icon::new(IconName::Search).small().text_color(p.muted_fg))
              .cleanable(true),
          )
          .children(suggestions),
      )
      .child(
        h_flex()
          .p_0p5()
          .gap_0p5()
          .rounded(px(8.))
          .bg(p.muted)
          .child(mode(
            false,
            "mode-sa",
            "संस्कृतम्",
            "Sanskrit words and forms (Alt X)",
          ))
          .child(mode(true, "mode-en", "English", "English meanings (Alt X)")),
      )
      .child(
        self
          .icon_button(
            "typing",
            if typing {
              IconName::Keyboard
            } else {
              IconName::KeyboardOff
            },
            &p,
          )
          .when(typing, |d| d.bg(p.accent))
          .tooltip(tip(if typing {
            "Lipi Lekhika typing is on: dharma → धर्म"
          } else {
            "Lipi Lekhika typing is off"
          }))
          .on_click(cx.listener(|this, _, _, cx| {
            this.config.typing = !this.config.typing;
            this.search_live.clear();
            this.settings_changed(cx);
          })),
      )
  }

  fn suggestion_list(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
    let p = pal(cx);
    v_flex()
      .absolute()
      .top(relative(1.))
      .left_0()
      .right_0()
      .mt_1()
      .p_1()
      .occlude()
      .bg(p.card)
      .border_1()
      .border_color(p.border)
      .rounded(px(10.))
      .shadow_lg()
      .children(self.suggestions.iter().enumerate().map(|(i, s)| {
        let word = s.headword.clone();
        press(("suggestion", i), &p)
          .flex()
          .items_center()
          .justify_between()
          .px_3()
          .py_1()
          .rounded(px(6.))
          .when(self.picked == Some(i), |d| d.bg(p.accent))
          .child(deva(s.headword.clone()))
          .child(
            div()
              .text_xs()
              .text_color(p.muted_fg)
              .child(s.count.to_string()),
          )
          // (on press: the box losing focus closes the list before a click ends)
          .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _, window, cx| {
              this.go(Route::search(word.clone()), window, cx)
            }),
          )
      }))
  }

  fn side_list(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
    let p = pal(cx);
    let section = self.route.section();
    let store = self.store.clone()?;
    let (n, title) = match &self.route {
      Route::Work { dict, .. } => {
        let d = store.dictionary(*dict)?;
        (d.entry_count as usize, d.name.clone())
      }
      _ if section == Section::Sutras => (self.shown.len(), format!("{} सूत्राणि", self.shown.len())),
      Route::Dhatu { .. } => (self.shown.len(), format!("{} धातवः", self.shown.len())),
      _ => return None,
    };
    let rows = uniform_list(
      "side-rows",
      n,
      cx.processor(move |this, range: Range<usize>, _, cx| this.side_rows(&store, range, cx)),
    )
    .track_scroll(&self.side)
    .size_full();
    Some(
      v_flex()
        .w(px(290. * self.config.zoom))
        .flex_none()
        .h_full()
        .border_r_1()
        .border_color(p.border)
        .child(
          v_flex()
            .p_2()
            .gap_1p5()
            .border_b_1()
            .border_color(p.border)
            .child(
              div()
                .px_1()
                .text_sm()
                .font_weight(FontWeight::BOLD)
                .child(rich::text(title)),
            )
            .child(
              div().capture_key_down(cx.listener(Self::filter_key)).child(
                Input::new(&self.filter)
                  .small()
                  .font_family(DEVA)
                  .cleanable(true),
              ),
            )
            .when(section == Section::Dhatus, |d| {
              d.child(h_flex().gap_0p5().flex_wrap().children((1..=10).map(|g| {
                let on = self.gana == Some(g);
                press_or_on(("gana", g as usize), on, &p)
                  .px_1p5()
                  .rounded(px(5.))
                  .text_xs()
                  .line_height(relative(1.6))
                  .child(g.to_string())
                  .tooltip(tip(labels::gana(g)))
                  .on_click(cx.listener(move |this, _, _, cx| {
                    this.gana = (this.gana != Some(g)).then_some(g);
                    this.refilter_with(this.filter.read(cx).value().trim().to_string());
                    cx.notify();
                  }))
              })))
            }),
        )
        .child(
          div()
            .relative()
            .flex_1()
            .min_h_0()
            .child(rows)
            .vertical_scrollbar(&self.side),
        ),
    )
  }

  fn side_rows(
    &mut self,
    store: &Store,
    range: Range<usize>,
    cx: &mut Context<Self>,
  ) -> Vec<AnyElement> {
    let p = pal(cx);
    let row = |ix: usize,
               on: bool,
               left: String,
               main: String,
               note: String,
               to: Route,
               cx: &mut Context<Self>| {
      press(("row", ix), &p)
        .h(px(30. * self.config.zoom))
        .w_full()
        .px_3()
        .flex()
        .items_center()
        .gap_2()
        .overflow_hidden()
        .whitespace_nowrap()
        .when(on, |d| d.bg(p.accent))
        .when(!left.is_empty(), |d| {
          d.child(
            div()
              .flex_none()
              .text_xs()
              .text_color(p.muted_fg)
              .child(left),
          )
        })
        .child(
          div()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .text_sm()
            .when(on, |d| d.text_color(p.primary))
            .child(rich::text(main)),
        )
        .when(!note.is_empty(), |d| {
          d.child(
            div()
              .flex_none()
              .max_w(relative(0.5))
              .overflow_hidden()
              .text_xs()
              .text_color(p.muted_fg)
              .child(rich::text(note)),
          )
        })
        .on_click(cx.listener(move |this, _, window, cx| this.go(to.clone(), window, cx)))
        .into_any_element()
    };
    match self.route.clone() {
      Route::Work { dict, seq } => store
        .browse(dict, range.start as i64, range.end as i64)
        .unwrap_or_default()
        .into_iter()
        .map(|b| {
          row(
            b.seq as usize,
            b.seq == seq,
            String::new(),
            b.headword,
            String::new(),
            Route::Work { dict, seq: b.seq },
            cx,
          )
        })
        .collect(),
      Route::Dhatu { id, .. } => range
        .filter_map(|i| Some((i, self.dhatus.get(*self.shown.get(i)?)?.0.clone())))
        .map(|(i, d)| {
          row(
            i,
            d.id == id,
            d.number.clone(),
            d.root,
            d.artha,
            Route::dhatu(d.id),
            cx,
          )
        })
        .collect(),
      r => range
        .filter_map(|i| Some((i, self.sutras.get(*self.shown.get(i)?)?.0.clone())))
        .map(|(i, s)| {
          let on = matches!(&r, Route::Sutra(id) if *id == s.id);
          row(
            i,
            on,
            format!("{}.{}.{}", s.adhyaya, s.pada, s.num),
            s.text,
            String::new(),
            Route::Sutra(s.id),
            cx,
          )
        })
        .collect(),
    }
  }

  /// The box of a tool, over its answer.
  fn tool_form(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
    let p = pal(cx);
    let section = self.route.section();
    let button = |label: &'static str| {
      div()
        .id("run")
        .cursor_pointer()
        .px_4()
        .py_1p5()
        .rounded(px(8.))
        .bg(p.primary)
        .text_color(p.primary_fg)
        .text_sm()
        .font_weight(FontWeight::BOLD)
        .hover(|s| s.opacity(0.9))
        .child(label)
    };
    let form = match section {
      Section::Nouns => h_flex()
        .gap_2()
        .child(
          div()
            .flex_1()
            .capture_key_down(cx.listener(Self::filter_key))
            .child(
              Input::new(&self.filter)
                .large()
                .font_family(DEVA)
                .cleanable(true),
            ),
        )
        .child(
          button("Decline")
            .on_click(cx.listener(|this, _, window, cx| this.filter_entered(window, cx))),
        )
        .into_any_element(),
      Section::Sandhi | Section::Cheda | Section::Chandas => {
        let tall = section != Section::Sandhi;
        let samples: &[&str] = match section {
          Section::Cheda => &["धर्मक्षेत्रे कुरुक्षेत्रे समवेता युयुत्सवः ।\nमामकाः पाण्डवाश्चैव किमकुर्वत सञ्जय ॥"],
          Section::Chandas => &[
            "वागर्थाविव सम्पृक्तौ वागर्थप्रतिपत्तये ।\nजगतः पितरौ वन्दे पार्वतीपरमेश्वरौ ॥",
            "कश्चित्कान्ताविरहगुरुणा स्वाधिकारात्प्रमत्तः",
          ],
          _ => &["रामश्चैव", "इत्युक्त्वा", "वागर्थाविव"],
        };
        v_flex()
          .gap_2()
          .child(
            div().capture_key_down(cx.listener(Self::tool_key)).child(
              Textarea::new(&self.tool)
                .font_family(DEVA)
                .h(px(if tall { 104. } else { 62. } * self.config.zoom)),
            ),
          )
          .child(
            h_flex()
              .gap_2()
              .items_center()
              .child(
                button(match section {
                  Section::Cheda => "Read",
                  Section::Chandas => "Find the meter",
                  _ => "Go",
                })
                .tooltip(tip("Ctrl Enter"))
                .on_click(cx.listener(|this, _, window, cx| this.run_tool(window, cx))),
              )
              .child(div().text_xs().text_color(p.muted_fg).child("Try"))
              .children(samples.iter().enumerate().map(|(i, t)| {
                let t = *t;
                let short: String = t.split_whitespace().take(2).collect::<Vec<_>>().join(" ");
                press(("sample", i), &p)
                  .px_2()
                  .py_0p5()
                  .rounded(px(6.))
                  .border_1()
                  .border_color(p.border)
                  .child(deva(short).text_sm())
                  .on_click(cx.listener(move |this, _, window, cx| {
                    this.tool.update(cx, |s, cx| s.set_value(t, window, cx));
                    this.run_tool(window, cx);
                  }))
              })),
          )
          .into_any_element()
      }
      _ => return None,
    };
    Some(
      div()
        .flex_none()
        .px_5()
        .py_3()
        .border_b_1()
        .border_color(p.border)
        .child(form)
        .into_any_element(),
    )
  }

  fn home(&self, cx: &mut Context<Self>) -> AnyElement {
    let p = pal(cx);
    let Some(s) = &self.store else {
      return div().into_any_element();
    };
    let entries: i64 = s.dictionaries().iter().map(|d| d.entry_count).sum();
    let words = [
      "धर्म",
      "रामेण",
      "अग्नि",
      "गच्छति",
      "विद्या",
      "आत्मन्",
      "शक्ति",
      "मेघदूत",
    ];
    v_flex()
      .size_full()
      .items_center()
      .justify_center()
      .gap_4()
      .p_6()
      .child(
        deva("संस्कृतसाधनानि")
          .text_size(px(40. * self.config.zoom))
          .line_height(relative(1.4))
          .font_weight(FontWeight::BOLD),
      )
      .child(div().text_color(p.muted_fg).child(format!(
        "{} works, {} entries, and the grammar: all on this computer.",
        s.dictionaries().len(),
        thousands(entries)
      )))
      .child(h_flex().gap_2().flex_wrap().justify_center().children(
        words.into_iter().enumerate().map(|(i, w)| {
          press(("word", i), &p)
            .px_3()
            .py_1()
            .rounded_full()
            .bg(p.card)
            .border_1()
            .border_color(p.border)
            .child(deva(w))
            .on_click(cx.listener(move |this, _, window, cx| this.go(Route::search(w), window, cx)))
        }),
      ))
      .child(div().text_xs().text_color(p.muted_fg).child(rich::text(
        if cfg!(target_os = "macos") {
          "⌘ K  search    ·    ⌥ X  Sanskrit / English    ·    ⌥ ← →  back, forward"
        } else {
          "Ctrl K  search    ·    Alt X  Sanskrit / English    ·    Alt ← →  back, forward"
        },
      )))
      .into_any_element()
  }

  fn works(&self, cx: &mut Context<Self>) -> AnyElement {
    let p = pal(cx);
    let Some(s) = &self.store else {
      return div().into_any_element();
    };
    let kinds = [
      ("lexicon", "कोशाः", "Dictionaries"),
      ("thesaurus", "पर्यायकोशाः", "Thesauri"),
      ("sutra_commentary", "सूत्रव्याख्याः", "On the sūtras"),
      ("dhatu_work", "धातुग्रन्थाः", "On the roots"),
      ("concordance", "पदानुक्रमण्यः", "Concordances"),
    ];
    let all_on = self.config.works_off.is_empty();
    let all: Vec<String> = s.dictionaries().iter().map(|d| d.slug.clone()).collect();
    let mut page = v_flex().p_5().gap_5().child(
      h_flex()
        .justify_between()
        .child(
          v_flex()
            .child(deva("कोशाः").text_2xl().font_weight(FontWeight::BOLD))
            .child(
              div()
                .text_sm()
                .text_color(p.muted_fg)
                .child("Open a work to read it. The ticks say where search looks."),
            ),
        )
        .child(
          press("all-works", &p)
            .px_3()
            .py_1()
            .rounded(px(7.))
            .border_1()
            .border_color(p.border)
            .text_sm()
            .child(if all_on { "Search none" } else { "Search all" })
            .on_click(cx.listener(move |this, _, _, cx| {
              let on = !this.config.works_off.is_empty();
              this.toggle_work(all.clone(), on, cx)
            })),
        ),
    );
    for (kind, name, hint) in kinds {
      let tone = theme::work_tone(kind, &p);
      let cards = s.dictionaries().iter().filter(|d| d.kind == kind).map(|d| {
        let on = !self.config.works_off.contains(&d.slug);
        let (id, slug) = (d.id, d.slug.clone());
        h_flex()
          .w(px(292. * self.config.zoom))
          .rounded(px(10.))
          .bg(p.card)
          .border_1()
          .border_color(p.border)
          .overflow_hidden()
          .child(
            div()
              .w(px(4.))
              .h_full()
              .bg(tone.opacity(if on { 0.8 } else { 0.2 })),
          )
          .child(
            press(("work", d.id as usize), &p)
              .flex_1()
              .min_w_0()
              .px_3()
              .py_2()
              .child(
                div()
                  .text_sm()
                  .font_weight(FontWeight::BOLD)
                  .line_height(relative(1.35))
                  .child(rich::text(d.name.clone())),
              )
              .child(div().text_xs().text_color(p.muted_fg).child(format!(
                "{} → {}  ·  {} entries",
                language(&d.src_lang),
                language(&d.tgt_lang),
                thousands(d.entry_count)
              )))
              .on_click(cx.listener(move |this, _, window, cx| {
                this.go(Route::Work { dict: id, seq: 0 }, window, cx)
              })),
          )
          .child(
            press(("tick", d.id as usize), &p)
              .m_2()
              .size(px(20.))
              .flex_none()
              .rounded(px(5.))
              .border_1()
              .border_color(if on { p.primary } else { p.border })
              .when(on, |x| x.bg(p.primary))
              .flex()
              .items_center()
              .justify_center()
              .when(on, |x| {
                x.child(Icon::new(IconName::Check).xsmall().text_color(p.primary_fg))
              })
              .tooltip(tip(if on {
                "Search looks here"
              } else {
                "Search leaves this out"
              }))
              .on_click(
                cx.listener(move |this, _, _, cx| this.toggle_work(vec![slug.clone()], !on, cx)),
              ),
          )
      });
      page = page.child(
        v_flex()
          .gap_2()
          .child(
            h_flex()
              .gap_2()
              .items_center()
              .child(div().size(px(8.)).rounded_full().bg(tone))
              .child(deva(name).font_weight(FontWeight::BOLD))
              .child(div().text_sm().text_color(p.muted_fg).child(hint)),
          )
          .child(div().flex().flex_wrap().gap_2().children(cards)),
      );
    }
    div()
      .id("works")
      .size_full()
      .child(page.overflow_y_scrollbar())
      .into_any_element()
  }

  fn about(&self, cx: &mut Context<Self>) -> AnyElement {
    let p = pal(cx);
    let link = |id: &'static str, label: &'static str, url: &'static str| {
      press(id, &p)
        .px_1()
        .rounded(px(5.))
        .text_color(p.primary)
        .child(label)
        .on_click(move |_, _, cx| cx.open_url(url))
    };
    let data = self
      .store
      .as_ref()
      .map(|s| format!("Data version {} in {}", s.data_version(), s.dir().display()));
    let credits = self
      .store
      .iter()
      .flat_map(|s| s.dictionaries())
      .filter_map(|d| {
        let a = d.attribution.as_ref()?;
        Some(
          v_flex()
            .py_1()
            .child(
              div()
                .text_sm()
                .font_weight(FontWeight::BOLD)
                .child(rich::text(d.name.clone())),
            )
            .child(
              div()
                .text_sm()
                .text_color(p.muted_fg)
                .child(rich::text(dict_store::markup::plain(a))),
            ),
        )
      });
    let page = v_flex()
      .p_6()
      .gap_3()
      .max_w(px(760. * self.config.zoom))
      .child(
        div()
          .text_2xl()
          .font_weight(FontWeight::BOLD)
          .child(crate::NAME),
      )
      .child(format!("Version {}", env!("CARGO_PKG_VERSION")))
      .children(data.map(|d| div().text_sm().text_color(p.muted_fg).child(d)))
      .child(
        h_flex()
          .gap_3()
          .child(link("site", "The website", crate::WEBSITE))
          .child(link("source", "Source code", crate::SOURCE)),
      )
      .child("Grammar: Ambuda's vidyut. Typing: Lipi Lekhika. Fonts: Noto (SIL Open Font License).")
      .child(
        div()
          .mt_3()
          .text_lg()
          .font_weight(FontWeight::BOLD)
          .child("Where the works come from"),
      )
      .children(credits);
    div()
      .id("about-page")
      .size_full()
      .child(page.overflow_y_scrollbar())
      .into_any_element()
  }

  /// No data: what is missing and where it is looked for.
  fn no_data(&self, error: &str, cx: &mut Context<Self>) -> AnyElement {
    let p = pal(cx);
    v_flex()
      .size_full()
      .items_center()
      .justify_center()
      .gap_3()
      .p_8()
      .child(
        Icon::new(IconName::TriangleAlert)
          .large()
          .text_color(p.amber),
      )
      .child(
        div()
          .text_xl()
          .font_weight(FontWeight::BOLD)
          .child("The dictionary data is missing"),
      )
      .child(
        v_flex()
          .text_sm()
          .text_color(p.muted_fg)
          .children(error.lines().map(|l| div().child(l.to_string()))),
      )
      .into_any_element()
  }

  fn main_view(&self, cx: &mut Context<Self>) -> AnyElement {
    let p = pal(cx);
    if let Some(e) = &self.error {
      return self.no_data(e, cx);
    }
    match self.route {
      Route::Home => return self.home(cx),
      Route::Works => return self.works(cx),
      Route::About => return self.about(cx),
      _ => {}
    }
    let rows = list(
      self.list.clone(),
      cx.processor(|this, ix: usize, _, cx| this.block(ix, cx)),
    )
    .size_full();
    div()
      .relative()
      .size_full()
      .when(self.loading, |d| d.opacity(0.6))
      .when(!self.loading && self.page.blocks.is_empty(), |d| {
        d.child(
          div()
            .p_8()
            .text_color(p.muted_fg)
            .child(match self.route.section() {
              Section::Nouns => "Type a stem (प्रातिपदिकम्) and press Enter for all its forms.",
              Section::Cheda => "Every word is separated and explained by the grammar, offline.",
              Section::Chandas => "The syllables are weighed and the meter named.",
              _ => "",
            }),
        )
      })
      .child(rows)
      .vertical_scrollbar(&self.list)
      .into_any_element()
  }
}

pub fn tip(
  t: impl Into<SharedString>,
) -> impl Fn(&mut Window, &mut App) -> gpui_kit::AnyView + 'static {
  let t: SharedString = t.into();
  move |window, cx| gpui_kit::component::tooltip::Tooltip::new(t.clone()).build(window, cx)
}

pub fn thousands(n: i64) -> String {
  let s = n.to_string();
  let mut out = String::new();
  for (i, c) in s.chars().enumerate() {
    if i > 0 && (s.len() - i).is_multiple_of(3) {
      out.push(',');
    }
    out.push(c);
  }
  out
}

fn language(code: &str) -> &'static str {
  match code {
    "sa" => "Sanskrit",
    "en" => "English",
    "hi" => "Hindi",
    "kn" => "Kannada",
    "ta" => "Tamil",
    _ => "",
  }
}

impl Render for AppView {
  fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
    let p = pal(cx);
    h_flex()
      .track_focus(&self.focus)
      .size_full()
      .items_start()
      .bg(p.bg)
      .text_color(p.fg)
      .font_family(theme::LATIN)
      .on_action(cx.listener(|this, _: &FocusSearch, window, cx| {
        this.search.update(cx, |s, cx| {
          s.focus(window, cx);
          let end = s.value().len();
          s.set_selected_range(0..end, cx);
        })
      }))
      .on_action(cx.listener(|this, _: &Back, window, cx| this.step(false, window, cx)))
      .on_action(cx.listener(|this, _: &Forward, window, cx| this.step(true, window, cx)))
      .on_action(cx.listener(|this, _: &ZoomIn, _, cx| this.set_zoom(this.config.zoom + 0.1, cx)))
      .on_action(cx.listener(|this, _: &ZoomOut, _, cx| this.set_zoom(this.config.zoom - 0.1, cx)))
      .on_action(cx.listener(|this, _: &ZoomReset, _, cx| this.set_zoom(1., cx)))
      .child(self.sidebar(cx))
      .child(
        v_flex()
          .flex_1()
          .min_w_0()
          .h_full()
          .child(self.top_bar(cx))
          .child(
            div()
              .flex()
              .flex_1()
              .min_h_0()
              .w_full()
              .children(self.side_list(cx))
              .child(
                v_flex()
                  .flex_1()
                  .min_w_0()
                  .h_full()
                  .children(self.tool_form(cx))
                  .child(div().flex_1().min_h_0().w_full().child(self.main_view(cx))),
              ),
          ),
      )
  }
}
