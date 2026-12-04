# Parametrizable SVG Template Specification

`bannergen` compiles standard SVG files (editable in Figma/Inkscape or hand-authored by an agent) into safe-zone-aware covers using `data-*` attributes. All `data-*` attributes are stripped from the compiled output SVG.

## Template Directory Structure

Place custom templates in `./templates/<template-id>/` (or pass any directory or standalone `.svg` path to `--template`):

```text
templates/my-cover/
├── template.json   # Manifest (metadata, viewBox, contentBox, slots)
└── template.svg    # Standard SVG with bannergen data-* hooks
```

Inspect the exact manifest schema via `bannergen schema template`.

## Region System (`data-region`)

Divide every template into two top-level `<g>` regions inside a clean `1200×360` `viewBox`:

1. **`<g data-region="background">`**:
   - Scaled using **uniform cover scaling** to fill 100% of the target preset canvas (full bleed across 16:9 YouTube TV, 3:1 X, 5.9:1 LinkedIn Company, etc.) without distorting circles, dot patterns, or diagonal angles.
2. **`<g data-region="content">`**:
   - Uniformly scaled and centered inside the preset's `safe_area` using `contentBox` from `template.json` (e.g. `{"x": 40, "y": 30, "width": 1120, "height": 300}`).
   - Guarantees text, logos, and assets automatically clear every platform's avatar occlusion zones and mobile crops.

## Supported `data-*` Attributes

### Brand Tokens
- `data-brand-fill="<token>"` → sets `fill` from `brand.colors` (e.g. `background`, `surface`, `primary`, `secondary`, `accent`, `text`, `textMuted`, or `extra` keys).
- `data-brand-stroke="<token>"` → sets `stroke`.
- `data-brand-stop-color="<token>"` → sets `stop-color` inside `<linearGradient>` / `<radialGradient>` `<stop>` elements.
- `data-brand-flood-color="<token>"` → sets `flood-color` inside `<feDropShadow>` / `<feFlood>` SVG filter primitives.
- `data-brand-lighting-color="<token>"` → sets `lighting-color` inside `<feDiffuseLighting>` / `<feSpecularLighting>` SVG filter primitives.

### Conditionals
- `data-if="<key>"` → keeps the element only when slot/asset `<key>` is present and non-empty.
- `data-if="!<key>"` → keeps the element only when `<key>` is absent or empty (useful for fallback text when a logo is missing, e.g. `data-if="!logoLight"`).

### Text Slots (on `<text>` elements)
- `data-slot="<slot_id>"` — binds text content from `--set <slot_id>=...`, `profile.json` slots, or `template.json` default.
- `data-font="display|heading|body|mono"` — selects font family, weight, and style from `brand.typography` (`display` falls back to `heading` if unset).
- `data-text-transform="uppercase|lowercase|capitalize"` — transforms slot text **before** layout so line wrapping and auto-fit measure exact widths.
- `data-max-width="<px>"` — wrapping width in template coordinates (honors standard SVG `letter-spacing` in `px`/unitless or `em`).
- `data-max-lines="<n>"` — maximum wrapped lines before auto-fit or ellipsis truncation.
- `data-fit="shrink|truncate|none"` — `shrink` binary-searches font size down to `data-min-size` to fit within `data-max-lines`; `truncate` clips with `…`.
- `data-min-size="<px>"` — minimum allowed font size when `data-fit="shrink"`.
- `data-line-height="<multiplier>"` — line-height ratio (default `1.2`).
- Standard SVG `font-style="italic"` and `paint-order="stroke"` (for outlined display text) are preserved and supported.

### Asset Slots (on `<image>` elements)
- `data-asset-slot="<slot_id>"` — embeds user-provided asset (`--asset <slot_id>=path` or `profile.json` `assets`).
- `data-brand-asset="<asset_key>"` — embeds asset from `brand.assets` (e.g. `logoLight`, `mark`, `bgTexture`).
- `data-fit="cover|contain|stretch"` — maps to SVG `preserveAspectRatio` (`xMidYMid slice` / `xMidYMid meet` / `none`).
- `data-radius="<px>"` — auto-generates a rounded `<clipPath>` in `<defs>`.
- **Background assets:** `<image>` slots placed inside `<g data-region="background">` render full-bleed without triggering `EXCEEDS_SAFE_AREA` or `OVERLAPS_AVATAR_*` warnings (while still checking `LOW_RES_ASSET`).

### Surface & Raster Effects (on SVG shape elements)
- `data-backdrop-blur="<px>"` — renders **true frosted-glass backdrop blur** behind any shape (`<rect>`, `<circle>`, `<ellipse>`, `<path>`, `<polygon>`). `bannergen` rasterizes `<g data-region="background">` once, applies a fast 3-pass Gaussian-approximating blur scaled to the preset, clips it to the element's exact geometry, and embeds it behind the element (works in PNG, WebP, JPG, and exported SVG across all aspect ratios).
- `data-backdrop-saturate="<factor>"` — optional saturation multiplier (`0.0..3.0`, default `1.0`; e.g. `1.25–1.4` for vivid macOS/iOS glass) used alongside `data-backdrop-blur`.
- `data-noise="<0.0..1.0>"` — adds deterministic monochrome film grain / tactile paper texture clipped to the element's exact `SourceAlpha` (preserves `rx`/`ry` rounded corners). Works both on dedicated overlay shapes (no `fill`) and combined on filled/glass shapes.
- `data-noise-frequency="<f>"` (default `0.75`) and `data-noise-seed="<int>"` (default `2`) — tune grain coarseness and deterministic seed.

Example frosted glass card combining backdrop blur, saturation, and subtle grain:

```xml
<rect
  x="60" y="42" width="680" height="276" rx="24"
  data-backdrop-blur="18"
  data-backdrop-saturate="1.35"
  data-noise="0.04"
  fill="#FFFFFF" fill-opacity="0.12"
  stroke="#FFFFFF" stroke-opacity="0.30" stroke-width="1.5"
/>
```

## Minimal Starter Skeleton

```xml
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1200 360" width="1200" height="360">
  <defs>
    <linearGradient id="bg" x1="0%" y1="0%" x2="100%" y2="100%">
      <stop offset="0%" data-brand-stop-color="background" stop-color="#020617" />
      <stop offset="100%" data-brand-stop-color="surface" stop-color="#0F172A" />
    </linearGradient>
  </defs>

  <g data-region="background">
    <rect x="0" y="0" width="1200" height="360" fill="url(#bg)" />
  </g>

  <g data-region="content">
    <text
      x="56" y="150" font-size="56"
      data-slot="headline" data-font="heading"
      data-max-width="820" data-max-lines="2"
      data-fit="shrink" data-min-size="30"
      data-brand-fill="text" fill="#F8FAFC"
    >Headline goes here</text>

    <text
      x="56" y="244" font-size="24"
      data-slot="subheadline" data-font="body"
      data-max-width="780" data-max-lines="2"
      data-fit="shrink" data-min-size="16"
      data-brand-fill="textMuted" fill="#94A3B8"
    >Short supporting subtitle</text>
  </g>
</svg>
```

## Authoring Rules

- Do **not** use `<foreignObject>` or CSS Flexbox (`resvg` renders pure SVG 1.1/2).
- Keep all `<g data-region="content">` elements strictly inside `contentBox` (`x: 40..1160`, `y: 30..330`) so `bannergen` never triggers `EXCEEDS_SAFE_AREA`.
- Give every `<defs>` id a unique template prefix (e.g. `my-bg-grad`) to avoid collisions.
- When authoring custom `<filter>` effects (`feDropShadow`, `feGaussianBlur`), expand filter bounds (`x="-25%" y="-25%" width="150%" height="150%"`) so `resvg` does not clip glows or soft shadows, and avoid huge blur radii on full-canvas layers (`2560×1440` YouTube renders stay snappy with moderate radii).
- Place `data-backdrop-blur` shapes directly inside `<g data-region="content">` (or un-transformed `<g data-if="...">` wrappers) so the inverse canvas projection aligns pixel-for-pixel with `<g data-region="background">`.
- Keep default placeholder colors and text inside the SVG so the file still previews cleanly in Figma or a browser.
