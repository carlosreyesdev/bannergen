# Brand Kit Specification (`brand.json` / `brand.yaml`)

Use `bannergen schema brand` to print the authoritative JSON Schema directly from the binary.

## Converting a Brand Manual to `brand.json`

When a user supplies brand guidelines (PDF, Markdown, CSS variables, Tailwind config, Figma tokens, or website), map them into the 7 semantic color roles:

| Token | Role | Contrast Guidance |
|---|---|---|
| `background` | Base canvas fill | Usually darkest (dark theme) or lightest (light theme) neutral |
| `surface` | Cards, badges, gradient stops, subtle grid | Slight elevation from `background` |
| `primary` | Brand structural fill / mid-stop | Harmonizes with `background` |
| `secondary` | Secondary structural fill / subtle accents | Supports `primary` |
| `accent` | High-emphasis highlights, CTAs, handles, dividers | ≥3.0:1 against `background` |
| `text` | Headlines and primary copy | ≥4.5:1 (prefer ≥7.0:1) against `background` and `surface` |
| `textMuted` | Subheadlines, metadata, subtle dot patterns | ≥3.0:1 (prefer ≥4.5:1) against `background` |

Any extra brand colors can be stored under `colors.extra` (e.g. `"coral": "#FB7185"`) and referenced via `data-brand-fill="coral"`.

## Typography

Each role (optional `display`, `heading`, `body`, optional `mono`) supports `"family"`, `"file"`, `"weight"`, `"style"` (`"normal"` | `"italic"`), and `"google"`:

```json
"typography": {
  "display": { "family": "Playfair Display", "weight": 700, "style": "italic", "google": true },
  "heading": { "family": "Space Grotesk", "weight": 700, "google": true },
  "body": { "family": "Inter", "weight": 400, "google": true },
  "mono": { "family": "JetBrains Mono", "weight": 400, "google": true }
}
```

- `display` is optional (templates requesting `data-font="display"` fall back to `heading` when omitted).
- `"style": "italic"` downloads the italic face (`:ital,wght@1,{weight}`) when `"google": true`, shapes text with italic metrics in `cosmic-text`, and emits `font-style="italic"` in SVG.

Resolution order:
1. Local `.ttf`/`.otf` path in `"file"` (resolved relative to `brand.json`).
2. If `"file"` is omitted and `"google": true`, `bannergen` downloads and caches the TTF from Google Fonts (`~/.cache/bannergen/fonts/` or `BANNERGEN_CACHE_DIR`).
3. Embedded fallback fonts (`Noto Sans` 400/700, `Fira Code` 400) + system fonts.

Pass `--offline` (or set `BANNERGEN_OFFLINE=1`) to forbid network fetches.

## Assets & Named Themes (`light` / `dark`)

Store brand logos, marks, or reusable background textures under `assets` (paths resolved relative to `brand.json`):

```json
"assets": {
  "logoLight": "./assets/logo-light.svg",
  "logoDark": "./assets/logo-dark.svg",
  "mark": "./assets/mark.svg",
  "bgTexture": "./assets/paper-grain.png"
},
"themes": {
  "light": {
    "colors": {
      "primary": "#E2E8F0",
      "secondary": "#CBD5E1",
      "accent": "#0284C7",
      "background": "#F8FAFC",
      "surface": "#E2E8F0",
      "text": "#0F172A",
      "textMuted": "#475569"
    },
    "assets": {
      "logoLight": "./assets/logo-dark.svg"
    }
  }
}
```

Overriding `"logoLight"` inside `themes.light.assets` allows all built-in templates referencing `data-brand-asset="logoLight"` to automatically swap to a dark-ink logo when rendering with `--theme light`.

Always validate both default and named themes:

```bash
bannergen brand validate ./brand.json --json
bannergen brand validate ./brand.json --theme light --json
```
