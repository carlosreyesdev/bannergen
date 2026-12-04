# bannergen

Safe-zone-aware SVG social profile cover banner generator CLI written in Rust.

Generates consistent profile cover banners across X, LinkedIn, YouTube, Facebook, GitHub, Bluesky, Twitch, and Discord from a single **Brand Kit** (`brand.json`/`brand.yaml`), user assets, and parametrizable SVG templates — with native **safe-area composition**, **avatar-occlusion detection**, **theme variants (`light`/`dark`)**, **Google Fonts caching**, and **`--guides` + `--contact-sheet` visual QA**.

## Features

- **Single pure-Rust binary** with built-in templates, presets, and fallback fonts (`Noto Sans`, `Fira Code`, SIL OFL) embedded directly in the executable.
- **10 social profile cover presets** with exact dimensions, responsive viewport crops (e.g. YouTube TV / Desktop / Tablet / Mobile), and desktop/mobile avatar occlusion zones.
- **Parametrizable SVG templates** (`data-brand-*` including SVG filter colors, `data-slot`, `data-asset-slot`, `data-brand-asset`, `data-if` with `!` negation, `data-region="background|content"`, real frosted-glass `data-backdrop-blur` / `data-backdrop-saturate`, and procedural `data-noise`).
- **Real text shaping & auto-fit** via `cosmic-text` (`rustybuzz` + `swash`) with word wrapping, min/max auto-shrinking, ellipsis truncation warnings, `display`/`heading`/`body`/`mono` roles, `italic`, `letter-spacing`, and `data-text-transform`.
- **Exact geometric collision inspection** via `usvg::Tree` bounding boxes (`EXCEEDS_SAFE_AREA`, `OVERLAPS_AVATAR_DESKTOP`, `OVERLAPS_AVATAR_MOBILE`, `OVERLAPS_AVATAR_ALL`, `SLOT_OVERLAP`).
- **Named Brand Kit themes (`light` / `dark` / custom)** overriding colors and logos per theme (`--theme light` or per-preset in `profile.json`).
- **Visual QA suite:** `--guides` + `--avatar` overlays and `--contact-sheet` (compact 1600px JPEG grid rasterizing each card directly from vector SVG with warning badges).
- **Crisp HiDPI rasterization:** `--scale 2` (`@2x` Retina export with PNG `pHYs` DPI metadata), automatic linear-space Mitchell-Netravali supersampling (`--supersample`), Lanczos3 pre-downsampling for large raster assets, pixel-snapped region transforms, and monotonic anti-banding dithering on dark gradients.
- **Google Fonts auto-fetch & local cache:** set `"google": true` on any `typography` entry in `brand.json`, pre-sync via `bannergen fonts sync`, or run fully offline with `--offline` / `BANNERGEN_OFFLINE=1`.
- **Parallel multi-platform rendering** (`bannergen pack`) with `rayon` and `--json` output across all commands.

## Quick start

```bash
# Build / install locally
cargo install --path .

# Initialize starter brand.json & profile.json in current directory
bannergen init

# Validate your Brand Kit (base or named theme)
bannergen brand validate ./examples/brand.json
bannergen brand validate ./examples/brand.json --theme light

# Render a full multi-platform cover pack with QA guides + contact sheet
bannergen pack ./examples/profile.json --guides --contact-sheet --out ./dist

# Render light-theme covers cleanly at @2x HiDPI
bannergen render \
  --brand ./examples/brand.json \
  --theme light \
  --template personal-brand \
  --preset x-header,github-profile \
  --scale 2 \
  --contact-sheet \
  --out ./dist
```

## CLI reference

```bash
bannergen init [--dir <path>] [--force] [--json]
bannergen presets list [--json]
bannergen presets inspect youtube-channel [--json]
bannergen templates list [--json]
bannergen templates inspect personal-brand [--json]
bannergen schema <brand|profile|template>
bannergen brand validate <brand.json|yaml> [--theme <name>] [--json]
bannergen fonts sync <brand.json|yaml> [--offline] [--json]
bannergen fonts clear-cache [--json]
bannergen render --brand <file> [--theme <name>] [--template <id|path>] --preset <id,...> \
  [--set key=value] [--asset key=path] [--avatar path] [--guides] [--contact-sheet] \
  [--scale <0.25..4>] [--supersample <1..4>] [--no-dither] \
  [--format png,svg,webp,jpg] [--out ./dist] [--name <stem>] [--offline] [--json]
bannergen pack <profile.json|yaml> [--theme <name>] [--presets ...] [--avatar path] [--guides] \
  [--contact-sheet] [--scale <0.25..4>] [--supersample <1..4>] [--no-dither] \
  [--format png,svg,webp,jpg] [--out ./dist] [--offline] [--json]
```

## Path resolution rules

- Output paths (`--out`) and `init` always resolve relative to the **current working directory (`cwd`)** where `bannergen` is executed.
- Relative asset/font paths declared *inside* `brand.json` or `profile.json` resolve relative to that config file's directory, so you can invoke `bannergen` from anywhere without breaking asset references.

## Agent Skill

This repository includes an Agent Skill at `skills/bannergen/SKILL.md` (with specifications in `skills/bannergen/references/`) compatible with Claude Code, Codex, pi, and other Agent Skills-compatible agents.

Install locally by symlinking into your agent skills directory:

```bash
mkdir -p ~/.agents/skills
ln -s "$(pwd)/skills/bannergen" ~/.agents/skills/bannergen
```

Once connected, an agent can ingest brand manuals/tokens into `brand.json`, choose or author custom parametrizable SVG templates, run `--guides --contact-sheet` QA loops, and export final production covers across all platforms.

## Releases

Tagging `vX.Y.Z` triggers `.github/workflows/release.yml` to build and publish precompiled binaries (`linux-x86_64`, `macos-aarch64`, `macos-x86_64`, `windows-x86_64`) with `SHA256SUMS.txt` to GitHub Releases.
