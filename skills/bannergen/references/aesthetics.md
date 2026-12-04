# Aesthetic Playbook & Default Starters

Use this guide when translating a requested visual aesthetic into a custom `brand.json` + parametrizable SVG template (`./templates/<id>/`), or when guiding a user who does not have a brand manual yet.

All techniques below are verified against `bannergen`'s `resvg` + `cosmic-text` engine (including `data-backdrop-blur`, `data-noise`, `data-brand-flood-color`, `data-text-transform`, `font-style="italic"`, and `typography.display`).

---

## Quick Default Selector (For Users Without a Brand Guide)

When a user says "just make me something nice" without brand assets, ask 2–3 brief questions (role/goal, dark vs light preference, bold vs restrained), then propose 2–3 concrete directions from this table:

| User Profile / Goal | Recommended Default | Backup Direction |
|---|---|---|
| Senior engineer / open-source author | **Minimalism** or **Retro-Terminal** | **Modernism / Swiss** |
| Indie hacker / loud product launch / creator | **Neo-Brutalism** | **Glassmorphism** |
| AI / SaaS / design-engineering startup | **Glassmorphism** | **Modernism / Swiss** |
| Writer / designer / studio / architect | **Modernism / Swiss** | **Minimalism** |
| Music / gaming / streaming / creative coder | **Vaporwave / Synthwave** | **Neo-Brutalism** |
| Consumer app / hardware / tactile craft | **Skeuomorphism** or **Claymorphism** | **Glassmorphism** |

---

## 1. Minimalism

- **Vibe:** Quiet confidence, generous negative space, crisp typographic hierarchy, zero visual clutter.
- **Starter Palette (Dark / Light):**
  - Dark: `background: #09090B`, `surface: #18181B`, `primary: #27272A`, `secondary: #3F3F46`, `accent: #E4E4E7`, `text: #FAFAFA`, `textMuted: #A1A1AA`
  - Light: `background: #FAFAF9`, `surface: #F5F5F4`, `primary: #E7E5E4`, `secondary: #D6D3D1`, `accent: #18181B`, `text: #09090B`, `textMuted: #57534E`
- **Google Fonts Pairing:** `heading: Inter (600)` or `Instrument Serif (400)` · `body: Inter (400)` · `mono: JetBrains Mono (400)`
- **Key SVG Primitives:**
  - Single 1px hairline divider (`stroke-width="1"`, `stroke-opacity="0.35"`) or subtle corner crop marks.
  - Ultra-subtle paper/film grain (`data-noise="0.03"`) on background so flat dark/light canvases feel intentional rather than flat.
  - Generous margins inside `contentBox`; restrict copy to 1 headline + 1 short meta line.
- **Anti-patterns:** Adding glow blobs, thick borders, or >3 text slots (immediately breaks minimalism).

---

## 2. Modernism / Swiss International / Bauhaus

- **Vibe:** Architectural precision, asymmetric modular grids, bold geometric primaries, disciplined typography.
- **Starter Palette (Swiss Light):**
  - `background: #F4F1EA`, `surface: #E7E2D6`, `primary: #111111`, `secondary: #1D4ED8`, `accent: #DC2626`, `text: #0A0A0A`, `textMuted: #404040`
- **Google Fonts Pairing:** `display: Syne (700)` or `Archivo (800)` · `heading: Plus Jakarta Sans (700)` · `body: Inter (400)` · `mono: IBM Plex Mono (500)`
- **Key SVG Primitives:**
  - Visible 12-column or modular grid rules in `<g data-region="background">` (`stroke-width="1"`, `stroke-opacity="0.18"`).
  - Pure Bauhaus primitives (large clipped circle, quarter-arc, bold vertical color bar in `accent`/`secondary`) anchored cleanly to grid intersections.
  - Tight `data-line-height="1.05"`, left-aligned asymmetric composition, `data-text-transform="uppercase"` with tracked metadata (`letter-spacing="3"`).
  - Paper texture feel with `data-noise="0.045"` and `data-noise-frequency="0.9"`.
- **Anti-patterns:** Centered symmetric text over random shapes, soft drop shadows, or rounded pill buttons (`rx` should stay `0`).

---

## 3. Brutalism / Neo-Brutalism

- **Vibe:** High-energy, unapologetic, poster/zine punch, thick ink borders, hard offset shadows, sticker badges.
- **Starter Palette (Acid Poster):**
  - `background: #FEF9C3`, `surface: #FFFFFF`, `primary: #18181B`, `secondary: #A855F7`, `accent: #FF5733`, `text: #09090B`, `textMuted: #27272A`
  - (Dark variant: `background: #111111`, `surface: #1F1F1F`, `accent: #D9F99D`, `text: #FAFAFA`, `textMuted: #D4D4D8`)
- **Google Fonts Pairing:** `display: Space Grotesk (700)` or `Bricolage Grotesque (800)` · `heading: Space Grotesk (700)` · `body: Public Sans (500)` · `mono: Space Mono (700)`
- **Key SVG Primitives:**
  - **Hard offset shadow** (zero blur): duplicate the card `<rect>` offset by `+7px, +7px` filled with solid `#09090B`, then place the main `<rect>` on top with `rx="0"` and `stroke="#09090B" stroke-width="3.5"`.
  - **Tilted sticker badge:** `<g transform="translate(880, 56) rotate(-3)">` with thick border + `data-text-transform="uppercase"`.
  - **Outlined display text:** `stroke="#09090B" stroke-width="3" paint-order="stroke"` for loud punchy headlines.
  - Optional halftone dot `<pattern>` or subtle risograph `data-noise="0.06"` in background.
- **Anti-patterns:** Blurry shadows, delicate `1px` borders, muted low-contrast pastel text on pastel cards (always keep ink contrast ≥7:1).

---

## 4. Vaporwave / Synthwave

- **Vibe:** Retro-futuristic 80s/90s nostalgia, neon twilight horizons, chrome/laser glows, italic speed typography.
- **Starter Palette (Outrun Dusk):**
  - `background: #0B061F`, `surface: #1A0B3B`, `primary: #FF2A85`, `secondary: #7C3AED`, `accent: #00F0FF`, `text: #FFFFFF`, `textMuted: #C4B5FD`
- **Google Fonts Pairing:** `display: Orbitron (800)` or `Russo One (400)` · `heading: Exo 2 (700, style: "italic")` · `body: Space Grotesk (400)` · `mono: VT323 (400)` or `Share Tech Mono (400)`
- **Key SVG Primitives:**
  - **Sliced retro sun:** circle filled with a yellow→magenta `<linearGradient>`, sliced using an SVG `<mask>` (white full circle + black horizontal bars that thicken toward the bottom) so the gaps stay strictly inside the sun silhouette without dark overhangs.
  - **Perspective laser grid:** converging `<line>` rays from horizon `(600, 210)` + exponentially spaced horizontal lines in `accent` (`stroke-opacity="0.45"`).
  - **Neon glow filter with brand tokens:**
    ```xml
    <filter id="vw-glow" x="-30%" y="-30%" width="160%" height="160%">
      <feDropShadow dx="0" dy="0" stdDeviation="6" data-brand-flood-color="accent" flood-color="#00F0FF" flood-opacity="0.85" />
    </filter>
    ```
  - **CRT scanlines:** 4px tall `<pattern>` with a 1px dark horizontal bar at `fill-opacity="0.22"` + light VHS grain (`data-noise="0.05"`).
  - Italic uppercase display headline (`font-style="italic"`, `data-text-transform="uppercase"`, `letter-spacing="4"`).
- **Anti-patterns:** Putting neon cyan text directly over a bright magenta/yellow sun (kills readability — place a dark translucent strip or keep the sun behind/beside the text block).

---

## 5. Glassmorphism

- **Vibe:** Modern Apple/spatial UI depth, luminous ambient mesh backgrounds, frosted translucent panels with specular edges.
- **Starter Palette (Luminous Dark Glass):**
  - `background: #060918`, `surface: #111827`, `primary: #6366F1`, `secondary: #EC4899`, `accent: #38BDF8`, `text: #F8FAFC`, `textMuted: #CBD5E1`
- **Google Fonts Pairing:** `heading: Plus Jakarta Sans (700)` · `body: Inter (400)` · `mono: JetBrains Mono (400)`
- **Key SVG Primitives:**
  - **Rich `<g data-region="background">`:** dark base + 3–4 large overlapping radial-gradient color orbs (`primary`, `secondary`, `accent`) and optional crisp diagonal light bands so the blur behind the glass has clear color variation to refract.
  - **True frosted glass panel in `<g data-region="content">`:**
    ```xml
    <linearGradient id="glass-edge" x1="0%" y1="0%" x2="100%" y2="100%">
      <stop offset="0%" stop-color="#FFFFFF" stop-opacity="0.50" />
      <stop offset="50%" stop-color="#FFFFFF" stop-opacity="0.12" />
      <stop offset="100%" stop-color="#FFFFFF" stop-opacity="0.32" />
    </linearGradient>

    <rect
      x="56" y="38" width="760" height="284" rx="24"
      data-backdrop-blur="20"
      data-backdrop-saturate="1.35"
      data-noise="0.035"
      fill="#FFFFFF" fill-opacity="0.11"
      stroke="url(#glass-edge)" stroke-width="1.5"
    />
    ```
  - Keep `data-backdrop-blur` shapes directly inside `<g data-region="content">` (no extra ancestor `transform`) for exact sub-pixel alignment across all presets.
- **Anti-patterns:** Putting a glass card over a completely flat single-color background (nothing visible to blur!), or using high white opacity (`>0.28`) on dark text.

---

## 6. Neumorphism / Claymorphism

- **Vibe:** Soft extruded or puffy 3D surfaces, friendly tactile geometry, calm monochrome (neumorphism) or playful pastel depth (claymorphism).
- **Starter Palette:**
  - Neumorphism (Soft Light): `background: #E6ECF2`, `surface: #E6ECF2`, `primary: #CBD5E1`, `secondary: #FFFFFF`, `accent: #3B82F6`, `text: #1E293B`, `textMuted: #64748B`
  - Claymorphism (Playful): `background: #EEF2FF`, `surface: #FFFFFF`, `primary: #818CF8`, `secondary: #F472B6`, `accent: #4F46E5`, `text: #1E1B4B`, `textMuted: #4338CA`
- **Google Fonts Pairing:** `heading: Nunito (800)` or `Fredoka (600)` · `body: Plus Jakarta Sans (500)` · `mono: JetBrains Mono (400)`
- **Key SVG Primitives:**
  - **Dual opposing shadows** (top-left highlight + bottom-right shade) using chained `<feDropShadow>` primitives inside `<filter x="-30%" y="-30%" width="160%" height="160%">`:
    ```xml
    <filter id="neu-raise" x="-30%" y="-30%" width="160%" height="160%">
      <feDropShadow dx="-8" dy="-8" stdDeviation="10" flood-color="#FFFFFF" flood-opacity="0.85" result="hi" />
      <feDropShadow dx="10" dy="10" stdDeviation="12" flood-color="#94A3B8" flood-opacity="0.45" />
    </filter>
    ```
  - **Claymorphism puffy pill/card:** large `rx="32..40"`, subtle top-to-bottom linear gradient on the surface, plus a crisp inner top specular rim (`<rect>` inset by 3px with white gradient stroke).
- **Anti-patterns:** Weak contrast on neumorphic text (neumorphism often fails WCAG — always keep `text` dark charcoal `#1E293B` or `#0F172A`, never medium gray).

---

## 7. Skeuomorphism / Tactile Craft

- **Vibe:** Physical materials (brushed aluminum, stitched leather, matte hardware, letterpress paper, embossed badges).
- **Starter Palette (Warm Hardware / Leather):**
  - `background: #1C1917`, `surface: #292524`, `primary: #44403C`, `secondary: #78716C`, `accent: #D97706`, `text: #FAFAF9`, `textMuted: #A8A29E`
- **Google Fonts Pairing:** `display: Fraunces (700)` · `heading: DM Sans (700)` · `body: Inter (400)` · `mono: JetBrains Mono (500)`
- **Key SVG Primitives:**
  - **Multi-stop metallic/bevel gradients** (5–6 stops alternating subtle highlights & midtones) + 1px inner top highlight line (`#FFFFFF`, `stroke-opacity="0.22"`) and 1px bottom dark bevel (`#000000`, `stroke-opacity="0.45"`).
  - **Stitched trim:** inset `<rect>` with `fill="none" stroke-dasharray="6 5" stroke-width="1.5" stroke-opacity="0.45"`.
  - **Tactile surface texture:** either procedural `data-noise="0.08"` (`data-noise-frequency="1.2"`) OR a real high-res raster texture (`paper`, `brushed-metal`, `leather`) placed inside `<g data-region="background">` via `<image data-asset-slot="bgTexture" data-fit="cover" opacity="0.35" />` (never triggers safe-area warnings).
  - **Embossed/debossed text:** subtle 1px vertical `<feDropShadow dx="0" dy="1.5" stdDeviation="0.5" flood-color="#000000" flood-opacity="0.6" />`.
- **Anti-patterns:** Over-rendering fake photorealistic objects in pure SVG paths — combine clean geometric bevels with subtle noise or raster texture overlays instead.

---

## 8. Retro-Terminal / Blueprint / Technical Editorial

- **Vibe:** Developer-native, CAD schematics, CLI dashboards, phosphor CRT or architectural cyanotype blueprints.
- **Starter Palette:**
  - Terminal Dark: `background: #090D0B`, `surface: #111916`, `primary: #1A2E25`, `secondary: #064E3B`, `accent: #22C55E`, `text: #ECFDF5`, `textMuted: #6EE7B7`
  - Blueprint: `background: #0C2D57`, `surface: #123B6E`, `primary: #1E4E8C`, `secondary: #38BDF8`, `accent: #F8FAFC`, `text: #FFFFFF`, `textMuted: #BAE6FD`
- **Google Fonts Pairing:** `heading: JetBrains Mono (700)` or `IBM Plex Mono (700)` · `body: IBM Plex Sans (400)` · `mono: Fira Code (400)`
- **Key SVG Primitives:**
  - Fine minor/major drafting grid (`<pattern>` 20px minor + 100px major) in `<g data-region="background">`.
  - Terminal window chrome (3 status dots + monospace path bar `~/profile — bannergen`) or blueprint dimension ticks / crosshair markers (`+`).
  - Subtle phosphor glow (`data-brand-flood-color="accent"`, `stdDeviation="3"`, `flood-opacity="0.45"`) and optional `data-noise="0.04"`.
- **Anti-patterns:** Tiny 10px monospace paragraphs (social covers are viewed on phones — keep mono metadata ≥15–16px in template coordinates).
