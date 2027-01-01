//! The window's state: the page, what is open over it, the search bar and the boxes, and how one
//! gets from one thing to another.
//!
//! What a link leads to opens in place: a word, an entry, a sūtra, a derivation in the panel at the
//! side; tables of forms in a dialog. Both keep their trail, and the page behind stays as it is.
//! With Ctrl (Cmd), or from their head, they open as the page.

use crate::config::Config;
use crate::theme;
use crate::typing::LiveTyping;
use dict_store::markup::Go;
use dict_store::page::{self, Act, Block, Page, Route, Section, WordView};
use dict_store::terms::{self, Term};
use dict_store::types::{Dhatu, Suggestion, Sutra};
use dict_store::{OpenError, Store};
use gpui_kit::component::input::{InputEvent, InputState, TextareaState};
use gpui_kit::{
  App, AppContext as _, Context, Entity, FocusHandle, KeyDownEvent, ListAlignment, ListOffset,
  ListState, Pixels, Point, ScrollStrategy, Subscription, Task, UniformListScrollHandle, Window,
  px,
};
use sans_dict::translit::{deva_key, query_keys};
use sans_dict::vidyut::prakriya::LingaId;
use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

gpui_kit::actions!(
  sanskrit_tools,
  [
    FocusSearch,
    Back,
    Forward,
    Close,
    Previous,
    Next,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    Quit
  ]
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

/// Where a page is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Pane {
  Main,
  /// The panel at the side
  Side,
  /// The dialog over the page
  Dialog,
}

/// Where a link leads, unless asked for as the page.
pub fn opens_in(r: &Route) -> Pane {
  match r {
    Route::Word(_) | Route::Entry(_) | Route::Sutra { .. } | Route::Derive { .. } => Pane::Side,
    Route::Noun { .. } | Route::Paradigm { .. } | Route::Dhatu { .. } | Route::Meters => {
      Pane::Dialog
    }
    _ => Pane::Main,
  }
}

/// A page being shown.
pub struct View {
  /// Tells it from any other, before and after
  pub serial: usize,
  pub route: Route,
  pub page: Arc<Page>,
  pub list: ListState,
  pub loading: bool,
  /// The folded parts opened: (block, part)
  pub open: HashSet<(usize, usize)>,
  task: Option<Task<()>>,
}

/// What hangs at the pointer until the next click.
pub struct Popup {
  pub serial: usize,
  pub at: Point<Pixels>,
  pub kind: PopupKind,
}

pub enum PopupKind {
  Term(&'static Term),
  /// Several things one button can open: (name, where)
  Menu(Pane, Vec<(String, Route)>),
  /// The works search looks in
  Works,
}

pub struct AppView {
  pub store: Option<Arc<Store>>,
  pub(crate) error: Option<String>,
  pub(crate) config: Config,
  pub main: View,
  /// The trails of the panel and the dialog, the last of each shown
  pub side: Vec<View>,
  pub dialog: Vec<View>,
  /// Those open, the last opened on top
  pub(crate) layers: Vec<Pane>,
  pub popup: Option<Popup>,
  /// The About dialog is open
  pub(crate) about: Option<crate::about::Dialog>,
  pub(crate) update_status: crate::update::Status,
  pub(crate) update_task: Option<Task<()>>,
  pub(crate) upi_copied: bool,
  serial: usize,
  back: Vec<(Route, ListOffset)>,
  forward: Vec<(Route, ListOffset)>,
  /// The work last read on a sūtra and on a root: the next one opens on it
  sutra_work: Option<i64>,
  dhatu_work: Option<i64>,

  pub(crate) search: Entity<InputState>,
  pub(crate) search_live: LiveTyping,
  pub(crate) english: bool,
  pub(crate) suggestions: Vec<Suggestion>,
  pub(crate) picked: Option<usize>,

  /// The box over a side list (a headword, a sūtra, a root), and the nouns' stem
  pub(crate) filter: Entity<InputState>,
  pub(crate) filter_live: LiveTyping,
  pub(crate) tool: Entity<TextareaState>,
  pub(crate) tool_live: LiveTyping,

  /// The sūtras / roots with their search keys, and which of them the filter leaves
  pub(crate) sutras: Arc<Vec<(Sutra, String)>>,
  pub(crate) dhatus: Arc<Vec<(Dhatu, String)>>,
  pub(crate) shown: Vec<usize>,
  pub(crate) gana: Option<i64>,
  pub(crate) adhyaya: Option<i64>,
  pub(crate) pada: Option<i64>,
  pub(crate) rows: UniformListScrollHandle,
  /// The section the filter and tool boxes are filled for
  boxes_for: Option<Section>,

  /// The word of a text the pointer is on: (pane, block, part, spot)
  pub(crate) pointed: Option<(Pane, usize, usize, usize)>,
  pub(crate) copied: Option<(Pane, usize)>,
  pub(crate) focus: FocusHandle,
  suggest_task: Option<Task<()>>,
  copied_task: Option<Task<()>>,
  _subscriptions: Vec<Subscription>,
}

fn new_view(serial: usize, route: Route) -> View {
  View {
    serial,
    route,
    page: Arc::new(Page::default()),
    list: ListState::new(0, ListAlignment::Top, px(900.)),
    loading: false,
    open: HashSet::new(),
    task: None,
  }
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
          InputEvent::Focus => cx.notify(),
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
          this.refilter(cx);
          this.reveal(false);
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
      main: new_view(0, Route::Home),
      side: vec![],
      dialog: vec![],
      layers: vec![],
      popup: None,
      about: None,
      update_status: crate::update::Status::Idle,
      update_task: None,
      upi_copied: false,
      serial: 0,
      back: vec![],
      forward: vec![],
      sutra_work: None,
      dhatu_work: None,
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
      adhyaya: None,
      pada: None,
      rows: UniformListScrollHandle::new(),
      boxes_for: None,
      pointed: None,
      copied: None,
      focus: cx.focus_handle(),
      suggest_task: None,
      copied_task: None,
      _subscriptions: subs,
    };
    // (a word or a table asked for on the command line is a page like any other)
    if route == Route::About {
      this.show(Route::Home, None, window, cx);
      this.open_about(cx);
    } else {
      this.show(route, None, window, cx);
    }
    this.search.update(cx, |s, cx| s.focus(window, cx));
    // (the tests ask nobody)
    if !cfg!(test) {
      this.check_updates(false, cx);
    }
    this
  }

  pub(crate) fn search_hint(english: bool) -> &'static str {
    if english {
      "Search the English meanings: fire, son of…"
    } else {
      "dharma, rAmeNa, धर्म…"
    }
  }

  // ---- what is shown ----

  pub fn view(&self, pane: Pane) -> Option<&View> {
    match pane {
      Pane::Main => Some(&self.main),
      Pane::Side => self.side.last(),
      Pane::Dialog => self.dialog.last(),
    }
  }

  pub fn view_mut(&mut self, pane: Pane) -> Option<&mut View> {
    match pane {
      Pane::Main => Some(&mut self.main),
      Pane::Side => self.side.last_mut(),
      Pane::Dialog => self.dialog.last_mut(),
    }
  }

  /// What is on top.
  pub fn top(&self) -> Pane {
    self.layers.last().copied().unwrap_or(Pane::Main)
  }

  fn trail(&mut self, pane: Pane) -> Option<&mut Vec<View>> {
    match pane {
      Pane::Main => None,
      Pane::Side => Some(&mut self.side),
      Pane::Dialog => Some(&mut self.dialog),
    }
  }

  fn next_serial(&mut self) -> usize {
    self.serial += 1;
    self.serial
  }

  /// The works search looks in; `None` for all.
  fn works(&self) -> Option<Vec<i64>> {
    let (off, store) = (&self.config.works_off, self.store.as_ref()?);
    (!off.is_empty()).then(|| {
      let on = store
        .dictionaries()
        .iter()
        .filter(|d| !off.contains(&d.slug));
      on.map(|d| d.id).collect()
    })
  }

  /// The same place, with what the reader last chose on others like it.
  fn with_habits(&self, route: Route) -> Route {
    match route {
      Route::Word(w) if w.work.is_none() => {
        let slug = self.config.word_work.as_deref();
        let store = self.store.as_ref();
        let work = slug.and_then(|s| Some(store?.dictionary_by_slug(s)?.id));
        Route::Word(WordView { work, ..w })
      }
      Route::Sutra { id, work: None } => Route::Sutra {
        id,
        work: self.sutra_work,
      },
      r => r,
    }
  }

  /// Makes the page of the view shown in `pane`, off this thread.
  fn load(&mut self, pane: Pane, at: Option<ListOffset>, cx: &mut Context<Self>) {
    let (Some(store), works) = (self.store.clone(), self.works()) else {
      return;
    };
    let Some(v) = self.view_mut(pane) else { return };
    v.loading = true;
    let (route, serial) = (v.route.clone(), v.serial);
    // (a task replaced is a task dropped: an older page never lands on a newer one)
    v.task = Some(cx.spawn(async move |this, cx| {
      let page = cx
        .background_executor()
        .spawn(async move { page::load(&store, &route, works) })
        .await;
      let _ = this.update(cx, |this, cx| {
        let mut all = this.side.iter_mut().chain(&mut this.dialog);
        let found = if this.main.serial == serial {
          Some(&mut this.main)
        } else {
          all.find(|v| v.serial == serial)
        };
        let Some(v) = found else { return };
        v.list.reset(page.blocks.len());
        if let Some(at) = at {
          v.list.scroll_to(at);
        } else if let Some(ix) = page.focus {
          v.list.scroll_to(ListOffset {
            item_ix: ix,
            offset_in_item: px(0.),
          });
        }
        v.page = Arc::new(page);
        v.loading = false;
        cx.notify();
      });
    }));
    cx.notify();
  }

  // ---- getting about ----

  /// To a page of its own; the one shown now goes on the back list.
  pub fn go(&mut self, route: Route, window: &mut Window, cx: &mut Context<Self>) {
    // (it is a dialog, over whatever is open)
    if route == Route::About {
      return self.open_about(cx);
    }
    if route != self.main.route {
      let here = (self.main.route.clone(), self.main.list.logical_scroll_top());
      self.back.push(here);
      self.forward.clear();
    }
    self.show(route, None, window, cx);
  }

  fn show(
    &mut self,
    route: Route,
    at: Option<ListOffset>,
    window: &mut Window,
    cx: &mut Context<Self>,
  ) {
    self.close_suggestions(cx);
    self.close_layers();
    (self.copied, self.pointed) = (None, None);
    self.fill_boxes(&route, window, cx);
    self.remember(&route, cx);
    let serial = self.next_serial();
    let list = self.main.list.clone();
    let seen = self.main.route.section() == route.section() && self.has_side_list();
    self.main = View {
      // (the page before stays in sight until this one is made)
      page: self.main.page.clone(),
      list,
      ..new_view(serial, route)
    };
    if matches!(self.main.route, Route::Home | Route::Works) {
      self.main.page = Arc::new(Page::default());
      self.main.list.reset(0);
    }
    self.reveal(seen);
    self.load(Pane::Main, at, cx);
  }

  /// Another choice on the same page: it is shown in its place.
  pub fn choose(&mut self, pane: Pane, route: Route, window: &mut Window, cx: &mut Context<Self>) {
    match &route {
      Route::Word(WordView { work: Some(w), .. }) => {
        let slug = self.store.as_ref().and_then(|s| s.dictionary(*w));
        self.config.word_work = slug.map(|d| d.slug.clone());
        self.save_settings(cx);
      }
      Route::Sutra { work: Some(w), .. } => self.sutra_work = Some(*w),
      Route::Dhatu { work: Some(w), .. } => self.dhatu_work = Some(*w),
      _ => {}
    }
    let route = match route {
      Route::Dhatu {
        id,
        tab,
        prayoga,
        sanadi,
        upasargas,
        work: None,
        mark,
      } => Route::Dhatu {
        id,
        tab,
        prayoga,
        sanadi,
        upasargas,
        work: self.dhatu_work,
        mark,
      },
      r => r,
    };
    if pane == Pane::Main {
      self.fill_boxes(&route, window, cx);
    }
    self.pointed = None;
    let Some(v) = self.view_mut(pane) else { return };
    v.route = route;
    let at = v.list.logical_scroll_top();
    self.load(pane, Some(at), cx);
  }

  /// To the one before or after (a sūtra, a root, an entry), where this one is shown.
  pub fn turn(&mut self, pane: Pane, route: Route, window: &mut Window, cx: &mut Context<Self>) {
    if pane == Pane::Main {
      return self.go(route, window, cx);
    }
    self.pointed = None;
    let serial = self.next_serial();
    if let Some(v) = self.view_mut(pane) {
      *v = View {
        page: v.page.clone(),
        list: v.list.clone(),
        ..new_view(serial, route)
      };
      self.load(pane, None, cx);
    }
  }

  /// Follows a link of `from`: in place, or as the page (Ctrl, or what has no smaller form).
  pub fn follow(&mut self, from: Pane, route: Route, window: &mut Window, cx: &mut Context<Self>) {
    self.popup = None;
    let to = opens_in(&route);
    if to == Pane::Main || window.modifiers().secondary(cx) {
      return self.open_page(route, window, cx);
    }
    self.open(from, to, route, cx);
  }

  /// A route as a page of its own. A word's is the search for it.
  pub fn open_page(&mut self, route: Route, window: &mut Window, cx: &mut Context<Self>) {
    let route = match route {
      Route::Word(w) => Route::search(w.text),
      r => r,
    };
    self.go(route, window, cx)
  }

  fn open(&mut self, from: Pane, to: Pane, route: Route, cx: &mut Context<Self>) {
    let route = self.with_habits(route);
    self.pointed = None;
    let serial = self.next_serial();
    let Some(trail) = self.trail(to) else { return };
    // a link of the panel goes on its trail; one of anything else starts a new one
    if from != to {
      trail.clear();
    }
    if trail.last().is_none_or(|v| v.route != route) {
      trail.push(new_view(serial, route));
    }
    self.layers.retain(|l| *l != to);
    self.layers.push(to);
    self.load(to, None, cx);
  }

  pub fn press_spot(&mut self, from: Pane, go: &Go, window: &mut Window, cx: &mut Context<Self>) {
    match go {
      Go::Url(u) => cx.open_url(u),
      Go::Word(w) => self.follow(from, Route::word(w.clone()), window, cx),
      Go::Sutra(id) => self.follow(from, Route::sutra(id.clone()), window, cx),
    }
  }

  fn close_layers(&mut self) {
    self.side.clear();
    self.dialog.clear();
    self.layers.clear();
    self.popup = None;
  }

  pub fn close_pane(&mut self, pane: Pane, cx: &mut Context<Self>) {
    if let Some(t) = self.trail(pane) {
      t.clear();
    }
    self.layers.retain(|l| *l != pane);
    (self.popup, self.pointed) = (None, None);
    cx.notify();
  }

  /// Back along the trail of a panel, to its `n`th view; past its start it closes.
  pub fn back_to(&mut self, pane: Pane, n: usize, cx: &mut Context<Self>) {
    self.pointed = None;
    if n == 0 {
      return self.close_pane(pane, cx);
    }
    if let Some(t) = self.trail(pane) {
      t.truncate(n);
    }
    cx.notify();
  }

  /// Esc: what is on top goes.
  pub(crate) fn close_top(&mut self, cx: &mut Context<Self>) -> bool {
    if self.popup.take().is_some() {
      cx.notify();
      return true;
    }
    if self.about.is_some() {
      (self.about, self.upi_copied) = (None, false);
      cx.notify();
      return true;
    }
    match self.layers.last() {
      Some(l) => {
        self.close_pane(*l, cx);
        true
      }
      None => false,
    }
  }

  pub(crate) fn step_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
    if self.popup.take().is_some() {
      return cx.notify();
    }
    if let Some(l) = self.layers.last().copied() {
      let n = self.trail(l).map_or(0, |t| t.len());
      return self.back_to(l, n.saturating_sub(1), cx);
    }
    if let Some((route, at)) = self.back.pop() {
      let here = (self.main.route.clone(), self.main.list.logical_scroll_top());
      self.forward.push(here);
      self.show(route, Some(at), window, cx);
    }
  }

  pub(crate) fn step_forward(&mut self, window: &mut Window, cx: &mut Context<Self>) {
    if let Some((route, at)) = self.forward.pop() {
      let here = (self.main.route.clone(), self.main.list.logical_scroll_top());
      self.back.push(here);
      self.show(route, Some(at), window, cx);
    }
  }

  pub(crate) fn can_step(&self) -> (bool, bool) {
    (
      !self.back.is_empty() || !self.layers.is_empty(),
      !self.forward.is_empty(),
    )
  }

  /// The sūtra, root or entry beside the one on top.
  pub(crate) fn turn_page(&mut self, by: i64, window: &mut Window, cx: &mut Context<Self>) {
    let pane = self.top();
    let Some(v) = self.view(pane) else { return };
    let beside = match &v.route {
      Route::Sutra { .. } => v.page.blocks.iter().find_map(|b| match b {
        Block::Hero(h) => Some(if by < 0 { &h.prev } else { &h.next }.clone()?.1),
        _ => None,
      }),
      Route::Work { dict, seq } => {
        let n = self.store.as_ref().and_then(|s| s.dictionary(*dict));
        let n = n.map_or(0, |d| d.entry_count);
        let seq = seq + by;
        (0..n)
          .contains(&seq)
          .then_some(Route::Work { dict: *dict, seq })
      }
      Route::Dhatu { id, .. } => {
        let at = self.dhatus.iter().position(|d| d.0.id == *id);
        let next = at.and_then(|i| i.checked_add_signed(by as isize));
        next
          .and_then(|i| self.dhatus.get(i))
          .map(|d| Route::dhatu(d.0.id))
      }
      _ => None,
    };
    if let Some(r) = beside {
      self.turn(pane, r, window, cx);
    }
  }

  pub fn toggle_fold(&mut self, pane: Pane, block: usize, part: usize, cx: &mut Context<Self>) {
    if let Some(v) = self.view_mut(pane) {
      if !v.open.remove(&(block, part)) {
        v.open.insert((block, part));
      }
      v.list.remeasure_items(block..block + 1);
      cx.notify();
    }
  }

  pub fn point_at(
    &mut self,
    at: (Pane, usize, usize),
    spot: Option<usize>,
    cx: &mut Context<Self>,
  ) {
    let now = spot.map(|s| (at.0, at.1, at.2, s));
    // (leaving one text comes after entering the next)
    let mine = self.pointed.is_some_and(|p| (p.0, p.1, p.2) == at);
    if now != self.pointed && (now.is_some() || mine) {
      self.pointed = now;
      cx.notify();
    }
  }

  // ---- popups ----

  pub fn pop(&mut self, at: Point<Pixels>, kind: PopupKind, cx: &mut Context<Self>) {
    let serial = self.next_serial();
    self.popup = Some(Popup { serial, at, kind });
    cx.notify();
  }

  pub fn explain(&mut self, term: &str, at: Point<Pixels>, cx: &mut Context<Self>) {
    if let Some(t) = terms::lookup(term) {
      self.pop(at, PopupKind::Term(t), cx);
    }
  }

  pub(crate) fn close_popup(&mut self, serial: usize, window: &mut Window, cx: &mut Context<Self>) {
    if self.popup.as_ref().is_some_and(|p| p.serial == serial) {
      let works = matches!(self.popup.take().map(|p| p.kind), Some(PopupKind::Works));
      // other works were chosen: the results are of those
      if works && matches!(self.main.route, Route::Search { .. }) {
        let r = self.main.route.clone();
        self.choose(Pane::Main, r, window, cx);
      }
      cx.notify();
    }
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
    if *route == Route::Home {
      self.search.update(cx, |s, cx| s.set_value("", window, cx));
    }
    let section = route.section();
    if self.boxes_for != Some(section) {
      self.boxes_for = Some(section);
      self.filter_live.clear();
      let hint = match section {
        Section::Works => "Go to a headword…",
        Section::Sutras => "A sūtra or its number: 6.1.77",
        Section::Dhatus => "A root, its meaning or number",
        _ => "rAma, nadI… or a compound: rAjan puruSha",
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
      self.refilter_with(String::new(), section);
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
    if let Route::Noun { stem, .. } = route
      && let Some(text) = page::stem_text(stem)
    {
      self.filter_live.clear();
      self.filter.update(cx, |s, cx| {
        if s.value() != text.as_str() {
          s.set_value(text, window, cx);
        }
      });
    }
  }

  /// Keeps a search among the recent ones.
  fn remember(&mut self, route: &Route, cx: &mut Context<Self>) {
    if let Route::Search { q, .. } = route
      && self.config.recent.first() != Some(q)
      && !q.is_empty()
    {
      self.config.recent.retain(|r| r != q);
      self.config.recent.insert(0, q.clone());
      self.config.recent.truncate(12);
      self.save_settings(cx);
    }
  }

  /// Scrolls the side list to what is open: no more than needed, in a list already in sight.
  fn reveal(&mut self, seen: bool) {
    let ix = match &self.main.route {
      Route::Work { seq, .. } => Some(*seq as usize),
      Route::Sutra { id, .. } => self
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
      let how = if seen {
        ScrollStrategy::Nearest
      } else {
        ScrollStrategy::Center
      };
      self.rows.scroll_to_item(ix, how);
    }
  }

  // ---- search bar ----

  pub(crate) fn set_english(&mut self, on: bool, window: &mut Window, cx: &mut Context<Self>) {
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

  pub(crate) fn submit_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
    let picked = self
      .picked
      .and_then(|i| self.suggestions.get(i))
      .map(|s| s.headword.clone());
    let q = picked.unwrap_or_else(|| self.search.read(cx).value().trim().to_string());
    if !q.is_empty() {
      let english = self.english;
      self.go(Route::Search { q, english }, window, cx);
    }
  }

  pub(crate) fn search_key(
    &mut self,
    e: &KeyDownEvent,
    window: &mut Window,
    cx: &mut Context<Self>,
  ) {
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
      if !self.suggestions.is_empty() {
        self.close_suggestions(cx);
        cx.stop_propagation();
      }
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

  pub(crate) fn filter_key(
    &mut self,
    e: &KeyDownEvent,
    window: &mut Window,
    cx: &mut Context<Self>,
  ) {
    // An English work's headwords and English meanings are typed as they are; numbers too.
    let latin = match &self.main.route {
      Route::Work { dict, .. } => self
        .store
        .as_ref()
        .and_then(|s| s.dictionary(*dict))
        .is_some_and(|d| d.src_lang == "en"),
      _ => false,
    };
    let digit = e.keystroke.key_char.as_deref().is_some_and(|c| {
      c.chars()
        .all(|c| c.is_ascii_digit() || c == '.' || c == '+')
    });
    if !latin && !digit && type_key!(self.filter, self.filter_live, e, window, cx) {
      self.filter_changed(window, cx);
    }
  }

  pub(crate) fn tool_key(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
    let m = &e.keystroke.modifiers;
    if e.keystroke.key == "enter" && (m.control || m.platform) {
      self.run_tool(window, cx);
      cx.stop_propagation();
      return;
    }
    let _ = type_key!(self.tool, self.tool_live, e, window, cx);
  }

  fn filter_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
    match self.main.route.section() {
      Section::Sutras | Section::Dhatus => {
        self.refilter(cx);
        self.rows.scroll_to_item(0, ScrollStrategy::Top);
        cx.notify();
      }
      Section::Works => self.jump(window, cx),
      _ => {}
    }
  }

  pub(crate) fn filter_entered(&mut self, window: &mut Window, cx: &mut Context<Self>) {
    let to = match self.main.route.section() {
      Section::Nouns => {
        let stem = self.filter.read(cx).value().trim().to_string();
        let linga = match &self.main.route {
          Route::Noun { linga, .. } => *linga,
          _ => LingaId::Pum,
        };
        (!stem.is_empty()).then(|| Route::noun(&stem, linga))
      }
      Section::Sutras => {
        let first = self.shown.first().and_then(|i| self.sutras.get(*i));
        first.map(|s| self.with_habits(Route::sutra(s.0.id.clone())))
      }
      Section::Dhatus => {
        let first = self.shown.first().and_then(|i| self.dhatus.get(*i));
        first.map(|d| Route::dhatu(d.0.id))
      }
      _ => None,
    };
    if let Some(r) = to {
      self.go(r, window, cx);
    }
  }

  /// In a work: to the first entry of what is typed.
  fn jump(&mut self, window: &mut Window, cx: &mut Context<Self>) {
    let q = self.filter.read(cx).value().trim().to_string();
    let (Route::Work { dict, .. }, Some(s), false) = (&self.main.route, &self.store, q.is_empty())
    else {
      return;
    };
    let dict = *dict;
    if let Ok(Some(seq)) = s.browse_jump(dict, &q) {
      self.show(Route::Work { dict, seq }, None, window, cx);
      self.rows.scroll_to_item(seq as usize, ScrollStrategy::Top);
    }
  }

  pub(crate) fn refilter(&mut self, cx: &App) {
    let q = self.filter.read(cx).value().trim().to_string();
    self.refilter_with(q, self.main.route.section());
  }

  fn refilter_with(&mut self, q: String, section: Section) {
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
    self.shown = match section {
      Section::Sutras => (0..self.sutras.len())
        .filter(|i| {
          let (s, k) = &self.sutras[*i];
          self.adhyaya.is_none_or(|a| a == s.adhyaya)
            && self.pada.is_none_or(|p| p == s.pada)
            && (q.is_empty()
              || if is_number {
                number(&s.id).starts_with(&nq)
              } else {
                by_key(k)
              })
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

  pub(crate) fn run_tool(&mut self, window: &mut Window, cx: &mut Context<Self>) {
    let t = self.tool.read(cx).value().to_string();
    let to = match &self.main.route {
      Route::Join(_) => Route::Join(t),
      r => match r.section() {
        Section::Cheda => Route::Cheda(t),
        Section::Chandas => Route::Chandas(t),
        _ => Route::Split(t),
      },
    };
    self.go(to, window, cx);
  }

  // ---- settings ----

  pub(crate) fn set_zoom(&mut self, z: f32, cx: &mut Context<Self>) {
    self.config.zoom = (z * 20.).round() / 20.;
    self.config.zoom = self.config.zoom.clamp(0.7, 1.8);
    self.settings_changed(cx);
    for v in [&self.main]
      .into_iter()
      .chain(&self.side)
      .chain(&self.dialog)
    {
      v.list.remeasure();
    }
  }

  pub(crate) fn settings_changed(&mut self, cx: &mut Context<Self>) {
    theme::apply(self.config.look, self.config.zoom, cx);
    self.save_settings(cx);
    cx.notify();
  }

  pub(crate) fn save_settings(&self, cx: &mut Context<Self>) {
    // (the tests leave the reader's own settings alone)
    if cfg!(test) {
      return;
    }
    let c = self.config.clone();
    cx.background_executor()
      .spawn(async move { c.save() })
      .detach();
  }

  pub(crate) fn toggle_works(&mut self, slugs: Vec<String>, on: bool, cx: &mut Context<Self>) {
    self.config.works_off.retain(|s| !slugs.contains(s));
    if !on {
      self.config.works_off.extend(slugs);
    }
    self.settings_changed(cx);
  }

  pub fn copy(&mut self, at: (Pane, usize), text: String, cx: &mut Context<Self>) {
    cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(text));
    self.copied = Some(at);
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
}

/// The icon of something one can do.
pub fn act_icon(a: Act) -> gpui_kit::assets::IconName {
  use gpui_kit::assets::IconName as I;
  match a {
    Act::Forms => I::Table2,
    Act::Derive => I::GitBranch,
    Act::Search => I::Search,
    Act::Book => I::BookOpen,
    Act::Open => I::ArrowRight,
  }
}
