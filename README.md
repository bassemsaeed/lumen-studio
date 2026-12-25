# Lumen Studio

A lightweight, hardware-accelerated modern video editor and motion graphics NLE written in **Rust** (`wgpu` + `egui` + `cosmic-text` + `tiny-skia` + `cpal` + managed `ffmpeg`/VA-API pipelines).

Engineered for **fast, zero-bloat editing** on Intel Quick Sync / VA-API machines (including **Intel Core i7-7700 + Intel HD Graphics 630 + 16 GB RAM + 1280×1024 5:4 monitor + low free disk space** on Arch Linux / GNOME Wayland).

## Highlights

- **Zero Mandatory Disk Cache:** Bounded in-RAM LRU frame cache (default 512 MiB, configurable) + on-the-fly `1/1`, `1/2`, `1/4` preview decode scaling. Optional opt-in proxies for heavy 4K/AV1 footage.
- **Hardware-Accelerated VA-API Pipeline:** Automatic runtime probing of VA-API decode, `h264_vaapi`, and `hevc_vaapi` encode with graceful `libx264`/`libx265` fallback — zero C-bindgen version breakage across FFmpeg 6/7/8.
- **Non-Slop Typography & Motion Text:** OpenType/variable fonts (`cosmic-text`), rich inline spans, stackable fills/strokes/shadows/glow/auto-sizing pill backgrounds, text-on-path, per-char/word/line range animators with **Cubic-Bezier & Spring Physics** + velocity blur, and 6 editable creative presets (*Editorial Mask Reveal*, *Kinetic Word-Punch*, *Highlighter Pen Sweep*, *Odometer Counter*, *Typewriter*, *Auto-Sizing Lower-Third/Callout*).
- **Smart Captions:** `.srt`/`.vtt` import & export, active-word styling, global style sync.
- **Vector Shape Layers with Trim Paths:** Rectangle, Ellipse, Arrow, Line, Star, Polygon, Freeform Bezier, SVG import with animated start/end/offset stroke drawing.
- **Advanced Masking & Matte System:** Parametric shapes (per-corner radii, star points/inner radius, linear split, pill), Figma-UX Bezier Pen tool with vertex path morphing, multi-mask Booleans (`Add`/`Subtract`/`Intersect`/`Difference` + `Invert`), directional feather & expansion, Track Mattes (`Alpha`/`Luma`), and a pure-Rust pyramidal **Lucas-Kanade (KLT)** 2D/planar motion tracker.
- **Creative Transitions & Hot-Reloadable WGSL Shaders:** Optical whip pan, cross-zoom, directional blur dissolve, film burn/light leak, luma matte, onion-skin match-cut helper, and live hot-reloaded custom `.wgsl` transitions (`assets/shaders/`).
- **Deep Video/Image GPU Pipeline:** 2D + 2.5D perspective tilt / corner-pin, native YouTube Graphic Card controls (crop+feather, 4-corner radii, border, soft drop shadow), shutter-angle motion blur, 15 blend modes, reorderable 17-effect rack (incl. Chroma Key w/ spill suppression), full color grading (Exposure/Contrast/H-S-W-B/Temp/Tint/Vibrance/Sat, 3-way Lift/Gamma/Gain wheels, RGB+Luma curves, 8-band HSL qualifier, `.cube` 3D LUTs), Bezier speed ramping, and GPU video scopes (Waveform, Parade, Histogram, Vectorscope).
- **YouTube-Grade Audio Engine:** 48 kHz stereo `f32` lock-free mixer (`cpal` + `rtrb`), submix buses (`Dialogue`, `Music`, `SFX`, `Master`), Sidechain Auto-Ducking, ITU-R BS.1770-4 LUFS (`-14 LUFS` target) + VU meters, 9-node DSP rack (High-Pass, Parametric EQ w/ live FFT, Compressor, De-Esser, Noise Gate, Limiter, Reverb, Delay, Pitch Shift), spectral-flux Beat/Transient detector, and Auto-Silence jump-cut remover.
- **Polished `1280×1024`-Friendly UI:** 5 focused workspaces (`1`–`5`), collapsible drawers (`[`/`]`), fullscreen preview (`Tab`), custom-painted timeline, interactive Bezier Curve Graph Editor, `Ctrl+K` Command Palette.

## Arch Linux Setup

```bash
sudo pacman -S --needed rust ffmpeg intel-media-driver vulkan-intel mesa \
  alsa-lib libxkbcommon wayland fontconfig gtk3 pkgconf
```

Build and verify hardware acceleration:

```bash
cargo build --release
./target/release/lumen --check-vaapi
./target/release/lumen
```

## CLI Usage

```bash
lumen                                          # Launch editor
lumen --project path/to/project.lumen.json     # Open project
lumen --check-vaapi                            # Probe VA-API / encoder capabilities
lumen --headless-export in.lumen.json out.mp4  # Render project headlessly
```

## Key Shortcuts

| Key | Action |
| --- | --- |
| `Space` | Play / Pause |
| `J` / `K` / `L` | Shuttle reverse / Pause / Forward (press multiple times for 2x/4x/8x) |
| `Left` / `Right` | Step 1 frame (`Shift`: 10 frames) |
| `I` / `O` | Set In / Out mark |
| `V` / `C` (`B`) | Select / Razor tool |
| `S` / `Ctrl+K` | Split at playhead / Open Command Palette |
| `Shift+Delete` | Ripple delete selected clips |
| `Ctrl+Z` / `Ctrl+Shift+Z` | Undo / Redo |
| `Ctrl+S` | Save project |
| `1`–`5` | Switch workspace (`Edit`, `Motion & Mask`, `Color`, `Audio`, `Export`) |
| `[` / `]` | Toggle left / right drawer |
| `Tab` | Toggle fullscreen preview |
| `M` | Add marker at playhead |
| `P` | Toggle Bezier Pen tool (in viewport) |

## Workspace Layout

- `crates/lumen-model` — Timeline, keyframes, Bezier/Spring/Modifier animation, rich text, masks, color, LUT, SRT/VTT, FX, transitions, audio model, undo history, JSON project & presets
- `crates/lumen-audio` — Real-time 48 kHz mixer, submix buses, 9 DSP effects, sidechain ducking, LUFS/VU meters, FFT spectrum, beat & silence detection, `cpal` output + offline export mixer
- `crates/lumen-media` — VA-API probe, `ffprobe` metadata, bounded RAM LRU cache, streaming & scrub decoders, opt-in proxies, pyramidal KLT motion tracker, FFmpeg exporter + render queue
- `crates/lumen-render` — `wgpu` GPU compositor DAG, WGSL shaders, hot-reload watcher, `cosmic-text`/`tiny-skia` typography & vector Trim Paths & Bezier mask rasterizers, video scopes
- `crates/lumen-ui` — Modern dark-studio `egui` UI, zero-copy `wgpu` viewport, on-canvas gizmos, custom-painted timeline, curve graph editor, color wheels, mixer, command palette
- `crates/lumen-app` — Native Wayland/X11 binary, CLI, autosave & crash recovery
