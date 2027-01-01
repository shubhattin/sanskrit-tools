# Sanskrit Tools for the desktop (alpha)

> [!WARNING]
> **Experimental, not actively maintained for now.** This app is an experiment beside the website, which is
> the main project. It is not kept in sync with it: features, fixes and data may lag behind.
> **Agents:** do not update `desktop/` along with changes to the website unless asked to.

The dictionaries and the grammar tools of the website, offline: Linux, Windows and macOS. No account;
the only request it makes is for new releases (About → Check for updates automatically). Rust and GPUI ([gpui-kit](https://crates.io/crates/gpui-kit)), typing by
[Lipi Lekhika](https://lipilekhika.in), grammar by vidyut. The AI parts of the website are not in it.

## Run it here

```sh
bun run desktop:data     # the local Postgres (bun run seed) → desktop/data, half a minute
bun run desktop:fetch    # or, without a database: download the pinned data release
bun run desktop          # cargo run
```

`sanskrit-tools धर्म` opens with a search, `--open <kind>:<text>` another screen (`src/main.rs`), and
`--check` reads the data and loads every kind of screen without a window.

The app looks for its data (`dict.db`) in `$SANSKRIT_TOOLS_DATA`, then in `data/` next to the program
(on macOS also the bundle's `Resources/data`), and in debug builds in `desktop/data/`. Settings:
`sanskrit-tools/config.json` in the system's config folder.

## Finding one's way

Links open in place, and the page stays: a word, an entry, a sūtra or a derivation in the panel at the
side, which keeps its trail; declensions, conjugations and other tables in a dialog, the form one came
from marked. Every Sanskrit word of a text can be clicked, also those the source does not link, and so
can the sūtras it cites (`Pāṇ. vi, 4, 38`, `P. I. 1. 14`, `पा॰ ६.१.१०१`). Dotted names are grammar terms
that explain themselves.

| Keys | |
|---|---|
| Esc | closes what is on top |
| Alt ← → (or the mouse's buttons) | back along the panel's trail, then the pages; forward |
| Alt ↑ ↓ | the sūtra, root or entry before or after |
| Ctrl click (⌘ click) | opens a link as the page |
| Ctrl K, Alt X | the search bar; Sanskrit or English |
| Ctrl + − 0 | text size |

## How it is made

This folder is a Cargo workspace of its own, so the web build never sees GPUI. It uses the web crate
without its `server` feature: `translit`, `vidyut` and `paradigm_layout`.

| | |
|---|---|
| `store/` | `dict-store`: the data and all lookups, no UI. `schema.rs` the SQLite file, `export.rs` Postgres → file, `search.rs` the API's search (**mirrors `src/routes/search.rs`: change both**), `english.rs` full text with Postgres' ranking, `trgm.rs` "did you mean", `grammar.rs` sandhi splits, `cards.rs` what a form can be (the website's grammar card), `markup.rs` entry HTML → text with its links, `terms.rs` the glossary, `page/` every screen as data (`Route` → `Page` of `Block`s) |
| `src/` | the window: `app.rs` (its state: page, panel, dialog, getting about), `layers.rs` (the frame, the panel, the dialog, popups), `chrome.rs` (rail, search bar, side lists, tool boxes), `screens.rs` (first screen, works, about), `blocks.rs` (how a block looks, in any of the three), `rich.rs` (linked text, a font per script), `ui.rs`, `typing.rs`, `theme.rs` |
| `packaging/` | the packages: a Linux AppImage (`tools.env` pins appimagetool and its runtime), a Windows zip, and a zip of the macOS app per chip |

Screens are made off the UI thread by `page::load`, a pure function; tabs and choices are links to
other routes. `opens_in` in `app.rs` says which routes open over the page. To look at a layout, name it:
`sanskrit-tools --open sa:रामेण --over noun:राम --over derive:राम`.

`store/src/terms.json` is the website's glossary: after changing `frontend/src/lib/grammar-terms.ts`
run `bun desktop/scripts/terms.ts`. `shivasutra.json` and `pratyahara.json` are ashtadhyayi.com's.

`scripts/parity.py` compares the store with a running web API on the same database, query by query.
Run it after changing search on either side.

Fonts: Inter (subset of the 4.1 release to Latin, Greek and signs) and Noto for the scripts. A face
without a Latin `m` is passed over by GPUI on Linux, so use Noto's "full" builds;
`scripts/symbols-font.py` makes the small font for `√` and other signs they lack, `scripts/arch-svg.py`
the letters of the first screen.

## Tests

```sh
cd desktop
cargo test --workspace                 # uses desktop/data when it is there, else skips what needs it
REQUIRE_DATA=1 cargo test --workspace  # fails without the data
```

## Release

1. Data, only when it changed: `bun run desktop:data --version <n>`, then `bun run desktop:archive`
   (writes `data-release.env`) and publish the archive as `desktop-data@v<n>` (the script says how). A
   change of `schema.rs` needs a new `SCHEMA_VERSION` and a new data release.
2. Set the version in `desktop/Cargo.toml`. To try the packages first: Actions → Release Desktop App →
   Run workflow (a dry run by default; the packages are that run's artifacts). Commits and pull requests
   only get the quick check of `desktop_ci.yml`.
3. After the merge: `git tag desktop@v<version> && git push origin desktop@v<version>`. A version with
   a suffix (`0.1.0-alpha.1`) becomes a pre-release.

The Windows program is not signed and the macOS app not notarized: both systems ask before the first
start.

**Build speed.** `desktop_ci.yml` keeps one cache of compiled dependencies per system (Linux,
Windows, macOS on Apple silicon; the Intel build borrows the last), on `main` only: its `warm` job fills it when
`Cargo.lock` or the toolchain changes, and weekly. Pull requests and releases only read it, so a
release compiles the app's own crates and not GPUI and the rest. A dry run on another branch finds
no cache and builds everything.
