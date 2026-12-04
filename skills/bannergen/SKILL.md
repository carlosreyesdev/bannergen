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

## End-to-End Agent Workflow

Follow this 6-step loop whenever generating profile covers for a user or brand:

### 1. Discover Direction or Ingest Brand Guidelines → `brand.json`

**Case A — User already has brand guidelines or tokens:**
Read any brand manual, style guide, Tailwind/CSS variables, Figma tokens, website, or prompt notes supplied by the user.

**Case B — User has no Brand Kit or visual direction yet (guided defaults):**
Ask 2–3 quick questions (role/goal, target platforms, dark vs light & bold vs restrained vibe), then consult [references/aesthetics.md](references/aesthetics.md) to propose 2–3 concrete aesthetic directions (e.g., *Minimalism*, *Modernism / Swiss*, *Neo-Brutalism*, *Glassmorphism*, *Vaporwave*, *Retro-Terminal*) with ready-to-use palettes and Google Fonts pairings. Once the user picks a direction (or asks for your best default), materialize it into `brand.json`.

Then validate and sync fonts:

- Inspect the exact schema on demand:
  ```bash
  bannergen schema brand
  ```
- Create or update `brand.json` (or `.yaml`). See [references/brand-kit-spec.md](references/brand-kit-spec.md) for color token mapping, WCAG contrast targets, `themes` (`light`/`dark`), `typography.display`, `style: "italic"`, and `"google": true` font setup.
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

Discover exact platform dimensions, safe areas, and available templates:

```bash
bannergen presets list --json
bannergen templates list --json
bannergen templates inspect personal-brand --json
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
- For multi-platform packs, write a `profile.json` (inspect schema via `bannergen schema profile`) and use `overrides.<preset>` when a specific platform needs tighter copy, a different template, or a `light` theme.

### 4. Render QA Pass (`--guides --contact-sheet`)

Always run a QA pass **first** with `--guides` and `--contact-sheet` (and `--avatar <path>` if the user provided their profile photo):

```bash
bannergen pack ./profile.json \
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
  --guides \
  --contact-sheet \
  --out ./dist/qa \
  --json
```

### 5. Inspect Warnings & Review Contact Sheet Visually

1. Check the `warnings` array in the JSON output for every preset:
   - `EXCEEDS_SAFE_AREA`
   - `OVERLAPS_AVATAR_DESKTOP` / `OVERLAPS_AVATAR_MOBILE`
   - `TEXT_TRUNCATED`
   - `LOW_RES_ASSET`
   - `FONT_RESOLVE_WARNING`
2. Open `./dist/qa/contact-sheet-guides.png` (using your image reading / vision tool) and run through [references/cover-qa-checklist.md](references/cover-qa-checklist.md):
   - Confirm no text or logo sits under red avatar occlusion zones or outside the cyan `SAFE AREA` dashed box.
   - Verify YouTube content stays cleanly inside the centered `1546×423` mobile/all-devices safe band.
   - Verify hierarchy, line breaks, visual balance, and contrast.
3. If anything fails or feels cramped, tighten copy, tweak `overrides`, adjust template geometry, and re-run Step 4 until clean.

### 6. Export Clean Finals

Once QA passes with zero unresolved issues, render clean production assets without `--guides`:

```bash
bannergen pack ./profile.json \
  --contact-sheet \
  --format png,svg \
  --out ./dist \
  --json
```

If the user also wants a light-mode variant (especially useful for `github-profile` README `<picture>` dark/light switching):

```bash
bannergen render \
  --brand ./brand.json \
  --theme light \
  --template minimal-editorial \
  --preset github-profile \
  --format png,svg \
  --out ./dist \
  --json
```

Report the generated file paths and any relevant notes clearly to the user.

## References

- [references/brand-kit-spec.md](references/brand-kit-spec.md) — Converting brand manuals & design tokens into `brand.json`, themes, and fonts.
- [references/svg-template-spec.md](references/svg-template-spec.md) — Authoring custom parametrizable SVG templates (including `data-backdrop-blur`, `data-noise`, filter tokens, and expressive typography).
- [references/aesthetics.md](references/aesthetics.md) — Art direction playbook & starter defaults for 8 aesthetics (Minimalism, Modernism/Swiss, Brutalism, Vaporwave, Glassmorphism, Neumorphism/Claymorphism, Skeuomorphism, Retro-Terminal).
- [references/cover-qa-checklist.md](references/cover-qa-checklist.md) — Platform safe-zone rules, warning codes, and visual QA review checklist.
