# Social Cover QA Checklist & Warning Reference

## Platform Safe-Zone Cheat Sheet

| Preset | Logical Canvas (1×) | Recommended Final `--scale` | Final Output | Safe Area | Key Platform Hazard |
|---|---|---|---|---|---|
| `x-header` | 1500×500 | `2` (`@2x`) | 3000×1000 | 360,65 · 1080×370 | Circular avatar bottom-left + slight top/bottom crop on mobile |
| `linkedin-personal` | 1584×396 | `2` (`@2x`) | 3168×792 | 400,36 · 1124×324 | Large avatar overlap bottom-left (wider arc on mobile) |
| `linkedin-company` | 1128×191 | `2` (`@2x`) | 2256×382 | 196,20 · 892×151 | Ultra-panoramic (~5.9:1); keep copy ultra-concise |
| `youtube-channel` | 2560×1440 | `1` (`@1x`) | 2560×1440 | 547,538 · 1466×364 | Already 2.5K; keep critical content inside centered 1546×423 strip |
| `facebook-profile` | 851×315 | `2` (`@2x`) | 1702×630 | 140,26 · 571×165 | Desktop avatar is bottom-left, **mobile avatar is bottom-center** |
| `facebook-page` | 820×312 | `2` (`@2x`) | 1640×624 | 116,28 · 588×256 | Left and right edges crop on mobile (640px wide) |
| `github-profile` | 1280×320 | `2` (`@2x`) | 2560×640 | 56,32 · 1168×256 | No avatar occlusion; generate both dark & `--theme light` |
| `bluesky-header` | 1500×500 | `2` (`@2x`) | 3000×1000 | 350,60 · 1090×380 | Circular avatar bottom-left |
| `twitch-banner` | 1200×480 | `2` (`@2x`) | 2400×960 | 120,80 · 960×320 | Responsive side crop on narrower viewports |
| `discord-profile` | 600×240 | `2` (`@2x`) | 1200×480 | 180,26 · 396×188 | Compact canvas with circular avatar bottom-left |

## Warning Codes & Remediation

| Code | Meaning | Fix |
|---|---|---|
| `EXCEEDS_SAFE_AREA` | Rendered slot bounding box extends outside the preset's safe rectangle | Shorten text, lower `data-max-width`, or move element inside `contentBox` |
| `OVERLAPS_AVATAR_DESKTOP` / `OVERLAPS_AVATAR_MOBILE` / `OVERLAPS_AVATAR_ALL` | Slot intersects a desktop/mobile/universal avatar occlusion zone | Ensure content lives inside `<g data-region="content">` and stays within `contentBox` |
| `SLOT_OVERLAP` | Two foreground slots (text or asset) collide with each other | Increase vertical/horizontal spacing between slots, shorten multi-line `headline`, or lower `font-size` / `data-max-width` |
| `TEXT_TRUNCATED` | Text still overflowed `data-max-lines` at `data-min-size` and was clipped with `…` | Tighten copy (preferred) or raise `data-max-lines` / lower `data-min-size` |
| `LOW_RES_ASSET` | User photo/image is smaller than 75% of the target slot dimensions | Request a higher-resolution source image or use an SVG vector asset |
| `FONT_RESOLVE_WARNING` | Configured local or Google Font could not be loaded (fell back to embedded font) | Verify local path, run `bannergen fonts sync ./brand.json`, or disable `--offline` |

## Visual Inspection Checklist (on `contact-sheet-guides.jpg`)

For custom templates or layout changes (built-in templates with `warnings: []` do not require opening images), inspect `contact-sheet-guides.jpg` and verify:
1. **Zero collisions:** No text, badge, or logo touches red avatar circles/rects or crosses cyan `SAFE AREA` lines.
2. **Readability at thumbnail scale:** Headline stands out immediately; subheadline and handle don't blend into the background.
3. **Line breaks & spacing:** No awkward single-word orphans, no vertical collision between multi-line `headline` and `subheadline`.
4. **Logo contrast:** Light logo on dark background, dark logo on light theme (`--theme light`).
5. **Cross-platform consistency:** All platforms in the pack look unmistakably like the same brand while respecting each platform's proportions.
6. **Sharpness & HiDPI export readiness:** Confirm final exports use `--scale 2` (or `"scale": 2` in `profile.json`, with `scale: 1` override on `youtube-channel`) and check dark gradients for clean, band-free rendering.
