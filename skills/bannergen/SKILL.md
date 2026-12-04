---
name: bannergen
description: Generate safe-zone-aware social profile cover banners (X/Twitter headers, LinkedIn personal and company covers, YouTube channel banners, Facebook covers, GitHub profile banners, Bluesky, Twitch, Discord) from brand guidelines, user assets, and parametrizable SVG templates using the `bannergen` CLI. Use when creating or updating profile headers, turning brand manuals/tokens into `brand.json`, authoring custom parametrizable SVG cover templates, or visually auditing cover safe zones and avatar occlusions.
---

# bannergen — Social Profile Cover Banner Generator

Use `bannergen` to produce deterministic, brand-consistent profile cover banners across social networks without losing text or logos behind profile avatars or responsive crops.

## Prerequisites

Check that the CLI is installed:

```bash
command -v bannergen || echo "missing"
```

If missing and working inside the `bannergen` repo, install or run via Cargo:

```bash
cargo install --path .
```

All commands support `--json` for structured machine-readable output. Output paths (`--out`) resolve against the current working directory (`cwd`); asset/font paths declared inside `brand.json` or `profile.json` resolve relative to that JSON/YAML file's directory.

## Context & Token Hygiene (Avoid Auto-Compaction & HTTP 413)

- **NEVER `read`, `cat`, or `grep` compiled `.svg` files in `./dist/`** — they embed full base64 PNGs (`data-backdrop-blur`, raster photos, `--avatar`) that can dump tens or hundreds of thousands of tokens into context in one turn. Only inspect/edit *source* templates under `./templates/<id>/template.svg`.
- **Use selective visual QA (do not open images unnecessarily):**
  - **Built-in templates with `warnings: []`:** Skip opening images unless the user asks for visual review — `bannergen` already validates safe areas, avatar occlusions, `SLOT_OVERLAP`, `TEXT_TRUNCATED`, and WCAG contrast deterministically in JSON.
  - **Custom templates or layout changes:** Open **only** `contact-sheet-guides.jpg` (never open individual preset PNGs in parallel). When comparing multiple template variants, inspect **at most 1–2 contact sheets per turn** so request payloads stay well below HTTP body limits (`413`).
- **Load references on demand** — only read `aesthetics.md` if the user lacks brand direction, and `svg-template-spec.md` only when authoring a custom template.
- **Prefer concise CLI discovery** — use plain-text `bannergen presets list` (~600 B vs 8 KB `--json`), inspect only the specific preset/template you need, and run `bannergen schema ...` only if validation fails.

## End-to-End Agent Workflow

Follow this 6-step loop whenever generating profile covers for a user or brand:

### 1. Discover Direction or Ingest Brand Guidelines → `brand.json`

**Case A — User already has brand guidelines or tokens:**
Read any brand manual, style guide, Tailwind/CSS variables, Figma tokens, website, or prompt notes supplied by the user.

**Case B — User has no Brand Kit or visual direction yet (guided defaults):**
Ask 2–3 quick questions (role/goal, target platforms, dark vs light & bold vs restrained vibe), then consult [references/aesthetics.md](references/aesthetics.md) to propose 2–3 concrete aesthetic directions (e.g., *Minimalism*, *Modernism / Swiss*, *Neo-Brutalism*, *Glassmorphism*, *Vaporwave*, *Retro-Terminal*) with ready-to-use palettes and Google Fonts pairings. Once the user picks a direction (or asks for your best default), materialize it into `brand.json`.

Then validate and sync fonts:

- Create or update `brand.json` (or `.yaml`). Consult [references/brand-kit-spec.md](references/brand-kit-spec.md) if you need token mapping details (or `bannergen schema brand` only if validation fails).
- Validate the brand kit (and any named themes):
  ```bash
  bannergen brand validate ./brand.json --json
  bannergen brand validate ./brand.json --theme light --json
  ```
- If Google Fonts are declared (`"google": true`), pre-cache them:
  ```bash
  bannergen fonts sync ./brand.json --json
  ```

Fix any `errors` (missing files, invalid colors) and address low-contrast `warnings` before rendering.

### 2. Inspect Presets and Templates

List presets and templates concisely (plain text avoids dumping 8+ KB of unused preset geometry into context), then inspect only what you will use:

```bash
bannergen presets list
bannergen templates list
bannergen templates inspect personal-brand
```

Built-in templates:
- `personal-brand`: Developer/creator profile cover (optional badge, headline, subheadline, handle, right-side photo or brand logo).
- `company-cover`: Startup/company cover (logo or wordmark, 1-line value prop, proof line, CTA pill).
- `creator-spotlight`: Launch/promotion cover (eyebrow badge, announcement headline, hook, directional CTA, showcase card).
- `minimal-editorial`: Centered Swiss typographic cover with architectural frame lines and optional brand mark (great for GitHub profile READMEs).

If the user wants a distinct aesthetic (e.g. Neo-Brutalism, Glassmorphism, Vaporwave, Swiss Modernism, Skeuomorphism, Retro-Terminal) or custom layout, create a custom parametrizable template in `./templates/<custom-id>/` (`template.svg` + `template.json`) following [references/svg-template-spec.md](references/svg-template-spec.md) and the SVG recipes in [references/aesthetics.md](references/aesthetics.md).

### 3. Draft Cover Copy & `profile.json`

Profile covers have limited vertical space and must be scannable in <2 seconds:
- Keep `headline` short and punchy (ideally 3–7 words, ≤48 chars).
- Keep `subheadline` to 1 short line (≤68 chars).
- Put handles/domains/CTAs in their dedicated slot (`handle`, `cta`, `meta`).
- Match the tone and `dos`/`donts` from `brand.json`.
- For multi-platform packs, write a `profile.json` (inspect schema via `bannergen schema profile`) and use `overrides.<preset>` when a specific platform needs tighter copy, a different template, a `light` theme, or a per-platform `scale`.
- **Always set `"scale": 2` at the top level of `profile.json` (and `"overrides": { "youtube-channel": { "scale": 1 } }` when YouTube is included)** so final PNG exports are HiDPI/Retina-crisp without inflating YouTube's already-large 2560×1440 canvas.

### 4. Render QA Pass (`--guides --contact-sheet`)

Always run a QA pass **first** with `--guides` and `--contact-sheet` (and `--avatar <path>` if the user provided their profile photo). Use `--scale 1` during QA iterations for speed — `contact-sheet-guides.jpg` renders each card directly from the compiled vector SVG into a compact ~250–350 KB JPEG:

```bash
bannergen pack ./profile.json \
  --scale 1 \
  --guides \
  --contact-sheet \
  --format png \
  --out ./dist/qa \
  --json
```

Or for single-platform iteration:

```bash
bannergen render \
  --brand ./brand.json \
  --template personal-brand \
  --preset x-header \
  --set headline="Building deterministic AI tools" \
  --set subheadline="Rust · TypeScript · Open Source" \
  --set handle="@handle · site.dev" \
  --avatar ./assets/avatar.png \
  --scale 1 \
  --guides \
  --contact-sheet \
  --out ./dist/qa \
  --json
```

### 5. Inspect Warnings & Selective Visual Review

1. Check the `warnings` array in the JSON output for every preset:
   - `EXCEEDS_SAFE_AREA`
   - `OVERLAPS_AVATAR_DESKTOP` / `OVERLAPS_AVATAR_MOBILE` / `OVERLAPS_AVATAR_ALL`
   - `SLOT_OVERLAP` (two foreground text/asset slots colliding)
   - `TEXT_TRUNCATED`
   - `LOW_RES_ASSET`
   - `FONT_RESOLVE_WARNING`
2. **Decide whether to open images:**
   - **Built-in templates with `warnings: []`:** You can proceed straight to Step 6 without opening images (unless the user explicitly requested a visual check).
   - **Custom templates, layout edits, or any remaining warnings:** Open **only** `./dist/qa/contact-sheet-guides.jpg` (at most 1–2 contact sheets per turn when comparing multiple variants — never open individual preset PNGs in parallel) and run through [references/cover-qa-checklist.md](references/cover-qa-checklist.md):
     - Confirm no text or logo sits under red avatar occlusion zones or outside the cyan `SAFE AREA` dashed box.
     - Verify YouTube content stays cleanly inside the centered `1546×423` mobile/all-devices safe band.
     - Verify hierarchy, line breaks, visual balance, and contrast.
3. If anything fails or feels cramped, batch all copy/layout/override fixes together and re-run Step 4 until clean.

### 6. Export Clean Finals (HiDPI `@2x` Defaults)

**Do not skip `--scale` on final exports.** Default CLI `--scale` is `1` (exact preset dimensions) for backwards compatibility, which looks softer on Retina/HiDPI displays and after social-network recompression. For crisp production PNGs:

- **Multi-platform `pack`:** Set `"scale": 2` in `profile.json` with `"overrides": { "youtube-channel": { "scale": 1 } }` (YouTube is already 2560×1440), then run without overriding `--scale`:
  ```bash
  bannergen pack ./profile.json \
    --contact-sheet \
    --format png,svg \
    --out ./dist \
    --json
  ```
- **Single-platform `render`:** Always pass `--scale 2` for X, LinkedIn, GitHub, Facebook, Bluesky, Twitch, and Discord (use `--scale 1` only for `youtube-channel` or when a strict 1× pixel dimension is required):
  ```bash
  bannergen render \
    --brand ./brand.json \
    --template personal-brand \
    --preset x-header \
    --scale 2 \
    --format png,svg \
    --out ./dist \
    --json
  ```
- **Light-mode variant** (especially useful for `github-profile` README `<picture>` dark/light switching):
  ```bash
  bannergen render \
    --brand ./brand.json \
    --theme light \
    --template minimal-editorial \
    --preset github-profile \
    --scale 2 \
    --format png,svg \
    --out ./dist \
    --json
  ```

### Sharpness & Raster Quality Options

| Flag / `profile.json` key | Default | Recommended Use |
|---|---|---|
| `--scale <0.25..=4.0>` / `"scale"` | `1` (CLI) | Use **`2`** (`@2x`, 192 DPI `pHYs`) for final PNGs on all presets except `youtube-channel` (`1`, 2560×1440). Use `1` for fast QA passes. |
| `--supersample <1..=4>` / `"supersample"` | auto | Omit to use smart auto (`2×` linear-space Mitchell-Netravali SSAA when `scale < 2`, `1×` at `@2x`). Pass `--supersample 2` with `--scale 1` if strict 1× dimensions are required, or `--supersample 1` for fastest drafts. |
| `--no-dither` / `"dither": false` | dither ON | Keep enabled (default) to suppress 8-bit banding on dark gradients without touching flat solids or procedural grain. |

Report the generated file paths, final pixel dimensions (`width×height`), and any relevant notes clearly to the user. (Once Step 5 QA passed with zero warnings, you do not need to re-open all individual final PNGs or compiled `.svg` files.)

## References

- [references/brand-kit-spec.md](references/brand-kit-spec.md) — Converting brand manuals & design tokens into `brand.json`, themes, and fonts.
- [references/svg-template-spec.md](references/svg-template-spec.md) — Authoring custom parametrizable SVG templates (including `data-backdrop-blur`, `data-noise`, filter tokens, and expressive typography).
- [references/aesthetics.md](references/aesthetics.md) — Art direction playbook & starter defaults for 8 aesthetics (Minimalism, Modernism/Swiss, Brutalism, Vaporwave, Glassmorphism, Neumorphism/Claymorphism, Skeuomorphism, Retro-Terminal).
- [references/cover-qa-checklist.md](references/cover-qa-checklist.md) — Platform safe-zone rules, warning codes, and visual QA review checklist.
