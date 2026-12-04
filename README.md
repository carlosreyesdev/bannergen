# bannergen

Safe-zone-aware SVG social profile cover banner generator CLI written in Rust.

Generates consistent profile cover banners across X, LinkedIn, YouTube, Facebook, GitHub, Bluesky, Twitch, and Discord from a single **Brand Kit** (`brand.json`/`brand.yaml`), user assets, and parametrizable SVG templates — with native **safe-area composition**, **avatar-occlusion detection**, and **`--guides` visual QA overlays**.

## Features (Phase 1)

- **Single pure-Rust binary** with built-in templates, presets, and fallback fonts (`Noto Sans`, `Fira Code`, SIL OFL) embedded directly in the executable.
- **10 social profile cover presets** with exact dimensions, responsive viewport crops (e.g. YouTube TV / Desktop / Tablet / Mobile), and desktop/mobile avatar occlusion zones.
- **Parametrizable SVG templates** (`data-brand-*`, `data-slot`, `data-asset-slot`, `data-brand-asset`, `data-if`, `data-region="background|content"`).
- **Real text shaping & auto-fit** via `cosmic-text` (`rustybuzz` + `swash`) with word wrapping, min/max auto-shrinking, and ellipsis truncation warnings.
- **Exact geometric collision inspection** via `usvg::Tree` bounding boxes (`EXCEEDS_SAFE_AREA`, `OVERLAPS_AVATAR_DESKTOP`, `OVERLAPS_AVATAR_MOBILE`).
- **`--guides` + `--avatar` overlay** for fast visual QA by humans or vision-capable agents.
- **Parallel multi-platform rendering** (`bannergen pack`) with `rayon` and `--json` output across all commands.

## Quick start

```bash
# Build / install locally
cargo install --path .

# Initialize starter brand.json & profile.json in current directory
bannergen init

# Validate your Brand Kit (schema, files, WCAG contrast)
bannergen brand validate ./examples/brand.json

# Render a full multi-platform cover pack with QA guides
bannergen pack ./examples/profile.json --guides --format png,svg --out ./dist

# Render final clean covers
bannergen pack ./examples/profile.json --format png,webp --out ./dist
```

## CLI reference

```bash
bannergen presets list [--json]
bannergen presets inspect youtube-channel [--json]
bannergen templates list [--json]
bannergen templates inspect personal-brand [--json]
bannergen schema <brand|profile|template>
bannergen brand validate <brand.json|yaml> [--json]
bannergen render --brand <file> --template <id|path> --preset <id,...> \
  [--set key=value] [--asset key=path] [--avatar path] [--guides] \
  [--format png,svg,webp,jpg] [--out ./dist] [--json]
bannergen pack <profile.json|yaml> [--presets ...] [--guides] [--out ./dist] [--json]
```

## Path resolution rules

- Output paths (`--out`) and `init` always resolve relative to the **current working directory (`cwd`)** where `bannergen` is executed.
- Relative asset/font paths declared *inside* `brand.json` or `profile.json` resolve relative to that config file's directory, so you can invoke `bannergen` from anywhere without breaking asset references.
