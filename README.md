# Clip Studio Hub

**An unofficial, redesigned home screen for Clip Studio Paint on Windows.**

![Home](docs/screenshots/home.png)

> **Not affiliated with CELSYS.** This is a personal design and engineering experiment.
> "Clip Studio", "Clip Studio Paint" and "CLIP STUDIO ASSETS" are trademarks of CELSYS, Inc.
> The Hub does not include, modify or redistribute any CELSYS software or content.

---

## What it is, in one paragraph

When you install Clip Studio Paint, you also get a launcher app called **CLIP STUDIO**: the window where
you see your artworks, open the painter, browse materials and visit the Assets store. Clip Studio Hub is
a from-scratch rethink of that window. It reads the same local catalogs that Clip Studio already keeps on
your PC, **only ever reading them, never writing**, and shows them in a faster, quieter interface:
instant search over thousands of materials, a dashboard of your drawing time, a 3D viewer, a command
palette, 28 languages, and a monochrome design that keeps the color for your art. It is a single small
`.exe` written in Rust that draws its whole interface on the CPU, so it starts in about 60 ms and uses
about 50 MB of memory.

## What it is not

- **Not a replacement for Clip Studio Paint.** Drawing still happens in Paint; the Hub opens it for you.
- **Not a crack, patch or account tool.** It never touches licenses, subscriptions, serial numbers or
  sign-in data. The account page is a read-only preview with links to the official site.
- **Not able to change your files.** It has no code path that writes to CELSYS folders, `.clip` files,
  brushes or materials. Renaming or hiding an artwork happens *inside the Hub only* (see below).

---

## Screens and features

### Home
The landing page answers "what was I doing?" in one look.

- **Greeting and summary**: date, number of artworks, total drawing time recorded by Paint.
- **Quick actions**: new canvas (starts Clip Studio Paint), all projects, my brushes, Clip Studio Assets.
- **Pick up where you left off**: the most recently edited artwork, large, with its edit time, hours of
  work and whether it is synced to the cloud. *Continue in Paint* opens it; *Show in folder* reveals it.
- **Recent**: the next five artworks with relative times ("4 h ago") and hours spent.
- **From the community**: today's top free materials from CLIP STUDIO ASSETS, live. The list is cached on
  disk, so after the first load it also works offline.
- **Stat tiles**: artworks and how many are synced, hours drawn, materials and brushes, cloud space.
- **Drawing activity**: a 26-week heatmap with one cell per day you created or edited an artwork, plus
  active days, current streak and the busiest day. Hover a cell to see its date and count.
- **Where your time went**: the artworks with the most drawing hours, as bars.
- **News**: release notes and announcements, with unread markers.

### Projects
![Projects](docs/screenshots/projects.png)

- Every artwork on this PC and in Clip Studio's cloud, as a **grid** or a **list**, filtered by *All /
  This PC / Cloud*.
- **Your own folders too**: `.clip` and `.psd` files in folders you choose (Settings → *Folders with
  artwork*; a `D:\` drive is suggested on first run) show up next to the catalog, with their real
  preview, canvas size, resolution and layer count. A catalog entry whose file was moved is matched to
  the file's new location, so nothing is listed twice.
- **Multi-select** like a file manager: Ctrl-click, Shift-click ranges, Ctrl+A.
- **Rename in Hub** (F2) and **Hide from Hub** (Del): stored in the Hub's own settings file, never in
  your `.clip` files. Clip Studio itself keeps showing the original names.
- **Preview in 3D** (Space): the artwork as a physical card you can turn.
- Right-click menu with open in Paint, favorite, show in folder, rename, hide, 3D preview.

![Projects as a list](docs/screenshots/projects-list.png)

### Materials
![Materials](docs/screenshots/materials.png)

- All installed and downloaded materials (brushes, images and textures, 3D models, poses, balloons,
  frame templates, auto actions), counted per type.
- **Instant search by name or tag**: searching all ~1,700 materials takes about 15–20 microseconds, so
  results update on every keystroke.
- A detail panel with tags, origin (included with Clip Studio or downloaded), *Show in folder*, *Use in
  Paint* and *Preview in 3D*.

### 3D viewer
![3D viewer](docs/screenshots/preview3d.png)

A real 3D viewer built into the Hub, with its own small CPU rasterizer (depth buffer, perspective-correct
textures, key, fill and rim lighting, smooth edges when the view is still).

- **Opens real model files**: `.glb` and `.gltf` (glTF 2.0: node transforms, base-color factors and
  textures, vertex colors), `.obj` (with `.mtl` colors) and `.stl` (binary and text).
- Three ways to open one: the *Open 3D file* button, **dragging the file onto the window**, or Windows
  *Open with → Clip Studio Hub*.
- **Clip Studio's 3D primitives** (cube, prism, pyramid, sphere, plane, cylinder, cone) are shown as real
  geometry, rebuilt from their names.
- Drag to turn (with inertia), scroll to zoom, double-click to reset; a slow turntable starts when idle.
- **Show mesh** overlays the wireframe; **Swap up axis** fixes files saved with Z pointing up (Blender,
  3D printing). The header shows the format and the vertex and triangle counts.
- Artworks (2D) are shown as a turnable card with lighting and thickness.

![Primitives](docs/screenshots/primitives.png)

> Models downloaded from CLIP STUDIO ASSETS and Clip Studio's own figures are stored **encrypted** by
> CELSYS. The Hub respects that protection: for those it shows the thumbnail and says why.

### Command palette (Ctrl+K)
![Command palette](docs/screenshots/palette.png)

One search box for artworks, materials and commands, keyboard-driven (↑ ↓ Enter Esc).

### Top bar
- Command search, cloud usage, GOLD / CLIPPY points (preview), notifications with an unread badge.
- **Paint status**: a live *Paint open / Paint closed* indicator (checked every 3 seconds on a
  background thread). Click it while Paint is closed to start Paint.
- **Keyboard shortcuts** button, settings, account, and custom window controls (the Hub draws its own
  title bar).

### Keyboard shortcuts (F1)
![Shortcuts](docs/screenshots/keys.png)

| Key | Action |
|---|---|
| Ctrl K | Search artworks, materials and commands |
| F1 | Show the shortcut sheet |
| Esc | Close a panel or dialog |
| Ctrl A / Shift / Ctrl | Select all, add a range, add or remove one (Projects) |
| F2 | Rename in Hub |
| Space | Preview in 3D |
| Del | Hide from Hub |

### Settings
![Settings](docs/screenshots/settings.png)

- **28 languages**, starting in your Windows language: English, 日本語, Português, Español, Français,
  Deutsch, Italiano, Nederlands, Polski, Русский, Українська, Türkçe, Čeština, 한국어, 简体中文, 繁體中文,
  Tiếng Việt, Bahasa Indonesia, Bahasa Melayu, Filipino, Svenska, Norsk bokmål, Dansk, Suomi, Magyar,
  Română, Ελληνικά, Български. Dates, month names and number separators follow each language, and
  Chinese fonts are only loaded when you pick Chinese.
- **Theme**: system, light or dark.
- **Reduce motion**: turns off transitions and the 3D turntable.
- Notices about updates when the Hub opens.

---

## Safety and privacy

| | |
|---|---|
| CELSYS install folder, `.clip` files, brushes, materials | **Read only.** SQLite catalogs are opened with `SQLITE_OPEN_READ_ONLY`. |
| `.clip` / `.psd` files in your folders | **Read only.** A `.clip`'s embedded database is copied to a temp file, queried read-only, and the copy is deleted. A `.psd` preview is decoded from its merged image. Previews are cached in `%LOCALAPPDATA%\ClipStudioHub\thumbs`. |
| Account, license, subscription, sign-in data | **Never read, never written.** |
| What the Hub writes | Its own settings in `%APPDATA%\ClipStudioHub\state.json` (language, theme, hidden or renamed artworks) and an image cache under `%LOCALAPPDATA%`. |
| Network | Only the public CLIP STUDIO ASSETS pages and their images, for the community picks. No telemetry, no accounts. Set `HUB_NO_WEB=1` to turn the network off entirely. |
| Paint status | One Windows process snapshot every 3 s, looking for `CLIPStudioPaint.exe`. Nothing is injected or attached. |

---

## How it works

- **Rust** with [egui](https://github.com/emilk/egui) 0.38 for the interface, `winit` for the window and
  `softbuffer` to show pixels. **No GPU**: a custom software renderer (`src/soft.rs`) rasterizes egui's
  triangles on the CPU. That saves the 60–80 MB a GPU driver maps into every OpenGL process.
- The renderer only repaints **what changed** (damage tracking with per-mesh fingerprints) and splits the
  frame into **horizontal bands on parallel threads**. Each band skips triangles outside its rows, and
  fixed-point vertex setup is done once per frame, not once per band.
- **Fonts** are memory-mapped straight from `C:\Windows\Fonts` (Segoe UI, Yu Gothic, Malgun Gothic,
  Microsoft YaHei / JhengHei), so they cost no copy.
- **Data**: Clip Studio's own SQLite catalogs (`rusqlite`, read-only) for artworks and materials;
  thumbnails decode on worker threads.
- **Translations**: English, Japanese and Portuguese sit inline in the code (`tr(en, ja, pt)`); the other
  25 languages are JSON tables in `i18n/`, keyed by the English text, embedded in the binary and parsed
  lazily the first time a language is used.

### Measured performance
Demo mode, 1600 × 1000 window, software rendering, from `--bench`:

| | |
|---|---|
| First frame | ~62 ms |
| Average frame | ~7.4 ms (p95 ~11 ms) |
| Private memory | ~51 MB |
| Search across 1,709 materials | ~15 µs |

---

## Build and run

Requirements: Windows 10 or 11 and a recent stable [Rust](https://rustup.rs) toolchain.

```powershell
cargo build --release
.\target\release\clip-studio-hub.exe
```

With Clip Studio installed, the Hub reads your real catalogs. Without it, or to try it safely:

| Option | What it does |
|---|---|
| `--demo` | Generated artworks and materials instead of your catalogs |
| `--lang <code>` | Force a language (`en`, `ja`, `pt`, `de`, `zh-CN`, …) |
| `--theme light` | Start in the light theme |
| `<file.glb / .obj / .stl>` | Open a 3D file at start (also how *Open with* works) |
| `--shot <dir>` | Visit every screen and save a PNG of each (with `--px 1440x900 --ppp 1`) |
| `--bench <dir>` | Run a scripted session and write timing and memory metrics as JSON |
| `HUB_NO_WEB=1` | Environment variable: no network access at all |

Tests: `cargo test --release` (the 3D primitive test writes PNGs when `HUB_RENDER_DIR` is set).

### Translations
```powershell
node i18n/extract.mjs              # collect every tr(...) string into i18n/catalog.json
node i18n/check.mjs de fr zh-CN    # check tables: missing keys, {} placeholders, line breaks
```

## Project layout

```
src/
  main.rs       app state, window, top bar, side rail, modals, shortcuts, screenshot and bench modes
  pages.rs      Home, Projects, Materials, Account pages
  assets.rs     CLIP STUDIO ASSETS browser and offline cache
  data.rs       read-only catalog loading, demo data, dates, Hub settings
  localfiles.rs .clip / .psd folder scan, previews and canvas info (read-only), folder picker
  model3d.rs    3D file loaders (glTF/GLB, OBJ, STL), primitives, CPU rasterizer, file dialog
  preview3d.rs  3D window: camera, input, stage, card view
  soft.rs       software renderer for egui
  theme.rs      design tokens, palettes, fonts
  widgets.rs    buttons, cards, language grid, number formatting
  i18n.rs       languages, lookup, dates and number separators
  thumbs.rs     thumbnail decoding and cache
  web.rs        Assets feed, images, disk cache
  disk.rs       storage use
  icons.rs      vector icon set
i18n/           25 translation tables + extract and check scripts
docs/           screenshots (demo mode, no real artworks)
```

---

*Screenshots use demo mode: generated artwork, no real files, network off.*
