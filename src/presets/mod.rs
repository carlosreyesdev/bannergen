use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub fn right(&self) -> f32 {
        self.x + self.width
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.height
    }

    pub fn contains_with_tolerance(&self, other: &Rect, tol: f32) -> bool {
        other.x >= self.x - tol
            && other.y >= self.y - tol
            && other.right() <= self.right() + tol
            && other.bottom() <= self.bottom() + tol
    }

    pub fn intersection(&self, other: &Rect) -> Option<Rect> {
        let x1 = self.x.max(other.x);
        let y1 = self.y.max(other.y);
        let x2 = self.right().min(other.right());
        let y2 = self.bottom().min(other.bottom());
        if x2 > x1 && y2 > y1 {
            Some(Rect::new(x1, y1, x2 - x1, y2 - y1))
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq)]
pub struct Circle {
    pub cx: f32,
    pub cy: f32,
    pub r: f32,
}

impl Circle {
    pub const fn new(cx: f32, cy: f32, r: f32) -> Self {
        Self { cx, cy, r }
    }

    pub fn intersects_rect(&self, rect: &Rect) -> bool {
        let closest_x = self.cx.clamp(rect.x, rect.right());
        let closest_y = self.cy.clamp(rect.y, rect.bottom());
        let dx = self.cx - closest_x;
        let dy = self.cy - closest_y;
        (dx * dx + dy * dy) < (self.r * self.r)
    }

    pub fn overlap_depth(&self, rect: &Rect) -> f32 {
        let closest_x = self.cx.clamp(rect.x, rect.right());
        let closest_y = self.cy.clamp(rect.y, rect.bottom());
        let dist = ((self.cx - closest_x).powi(2) + (self.cy - closest_y).powi(2)).sqrt();
        (self.r - dist).max(0.0)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum OcclusionShape {
    Circle(Circle),
    Rect(Rect),
}

impl OcclusionShape {
    pub fn intersects_rect(&self, rect: &Rect) -> bool {
        match self {
            OcclusionShape::Circle(c) => c.intersects_rect(rect),
            OcclusionShape::Rect(r) => r.intersection(rect).is_some(),
        }
    }

    pub fn overlap_pixels(&self, rect: &Rect) -> f32 {
        match self {
            OcclusionShape::Circle(c) => c.overlap_depth(rect),
            OcclusionShape::Rect(r) => r
                .intersection(rect)
                .map(|i| i.width.min(i.height))
                .unwrap_or(0.0),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct OcclusionZone {
    pub id: String,
    pub label: String,
    pub device: String,
    pub shape: OcclusionShape,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ViewportGuide {
    pub id: String,
    pub label: String,
    pub rect: Rect,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum LayoutFamily {
    Wide,
    UltraWide,
    CanvasCenter,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct Preset {
    pub id: String,
    pub name: String,
    pub platform: String,
    pub width: u32,
    pub height: u32,
    pub layout_family: LayoutFamily,
    pub safe_area: Rect,
    pub viewports: Vec<ViewportGuide>,
    pub avatar_occlusions: Vec<OcclusionZone>,
    pub notes: String,
}

pub fn all_presets() -> Vec<Preset> {
    vec![
        Preset {
            id: "x-header".into(),
            name: "X / Twitter Profile Header".into(),
            platform: "X (Twitter)".into(),
            width: 1500,
            height: 500,
            layout_family: LayoutFamily::Wide,
            safe_area: Rect::new(360.0, 65.0, 1080.0, 370.0),
            viewports: vec![ViewportGuide {
                id: "mobile-crop".into(),
                label: "Mobile visible band".into(),
                rect: Rect::new(0.0, 55.0, 1500.0, 390.0),
            }],
            avatar_occlusions: vec![
                OcclusionZone {
                    id: "avatar-desktop".into(),
                    label: "Avatar (desktop)".into(),
                    device: "desktop".into(),
                    shape: OcclusionShape::Circle(Circle::new(175.0, 485.0, 145.0)),
                },
                OcclusionZone {
                    id: "avatar-mobile".into(),
                    label: "Avatar (mobile)".into(),
                    device: "mobile".into(),
                    shape: OcclusionShape::Circle(Circle::new(140.0, 470.0, 125.0)),
                },
            ],
            notes: "3:1 cover. Bottom-left circular avatar overlaps desktop/mobile; top and bottom edges crop slightly on mobile.".into(),
        },
        Preset {
            id: "linkedin-personal".into(),
            name: "LinkedIn Personal Profile Cover".into(),
            platform: "LinkedIn".into(),
            width: 1584,
            height: 396,
            layout_family: LayoutFamily::Wide,
            safe_area: Rect::new(400.0, 36.0, 1124.0, 324.0),
            viewports: vec![],
            avatar_occlusions: vec![
                OcclusionZone {
                    id: "avatar-desktop".into(),
                    label: "Avatar (desktop)".into(),
                    device: "desktop".into(),
                    shape: OcclusionShape::Circle(Circle::new(180.0, 355.0, 145.0)),
                },
                OcclusionZone {
                    id: "avatar-mobile".into(),
                    label: "Avatar (mobile)".into(),
                    device: "mobile".into(),
                    shape: OcclusionShape::Circle(Circle::new(185.0, 325.0, 175.0)),
                },
            ],
            notes: "4:1 cover. Left avatar covers a wide arc on mobile; keep main messaging right-aligned or centered in safe area.".into(),
        },
        Preset {
            id: "linkedin-company".into(),
            name: "LinkedIn Company Page Cover".into(),
            platform: "LinkedIn".into(),
            width: 1128,
            height: 191,
            layout_family: LayoutFamily::UltraWide,
            safe_area: Rect::new(196.0, 20.0, 892.0, 151.0),
            viewports: vec![],
            avatar_occlusions: vec![OcclusionZone {
                id: "logo-desktop".into(),
                label: "Company logo (desktop)".into(),
                device: "desktop".into(),
                shape: OcclusionShape::Rect(Rect::new(24.0, 96.0, 136.0, 95.0)),
            }],
            notes: "Ultra-panoramic (~5.9:1) company banner with square logo overlap at bottom-left.".into(),
        },
        Preset {
            id: "youtube-channel".into(),
            name: "YouTube Channel Banner".into(),
            platform: "YouTube".into(),
            width: 2560,
            height: 1440,
            layout_family: LayoutFamily::CanvasCenter,
            safe_area: Rect::new(547.0, 538.0, 1466.0, 364.0),
            viewports: vec![
                ViewportGuide {
                    id: "tv".into(),
                    label: "TV full canvas (2560x1440)".into(),
                    rect: Rect::new(0.0, 0.0, 2560.0, 1440.0),
                },
                ViewportGuide {
                    id: "desktop-max".into(),
                    label: "Desktop max (2560x423)".into(),
                    rect: Rect::new(0.0, 508.5, 2560.0, 423.0),
                },
                ViewportGuide {
                    id: "tablet".into(),
                    label: "Tablet (1855x423)".into(),
                    rect: Rect::new(352.5, 508.5, 1855.0, 423.0),
                },
                ViewportGuide {
                    id: "mobile-all-devices".into(),
                    label: "All devices / Mobile safe (1546x423)".into(),
                    rect: Rect::new(507.0, 508.5, 1546.0, 423.0),
                },
            ],
            avatar_occlusions: vec![],
            notes: "Full 16:9 canvas for TV, but all critical text and logos MUST sit inside the centered 1546x423 all-devices safe band.".into(),
        },
        Preset {
            id: "facebook-profile".into(),
            name: "Facebook Personal Profile Cover".into(),
            platform: "Facebook".into(),
            width: 851,
            height: 315,
            layout_family: LayoutFamily::Wide,
            safe_area: Rect::new(140.0, 26.0, 571.0, 165.0),
            viewports: vec![ViewportGuide {
                id: "mobile".into(),
                label: "Mobile visible width (640x315)".into(),
                rect: Rect::new(105.5, 0.0, 640.0, 315.0),
            }],
            avatar_occlusions: vec![
                OcclusionZone {
                    id: "avatar-desktop".into(),
                    label: "Avatar (desktop)".into(),
                    device: "desktop".into(),
                    shape: OcclusionShape::Circle(Circle::new(112.0, 285.0, 90.0)),
                },
                OcclusionZone {
                    id: "avatar-mobile".into(),
                    label: "Avatar (mobile center)".into(),
                    device: "mobile".into(),
                    shape: OcclusionShape::Circle(Circle::new(425.5, 290.0, 88.0)),
                },
            ],
            notes: "Desktop places avatar bottom-left while mobile centers the avatar at the bottom; keep content in the upper center safe band.".into(),
        },
        Preset {
            id: "facebook-page".into(),
            name: "Facebook Page Cover".into(),
            platform: "Facebook".into(),
            width: 820,
            height: 312,
            layout_family: LayoutFamily::Wide,
            safe_area: Rect::new(116.0, 28.0, 588.0, 256.0),
            viewports: vec![ViewportGuide {
                id: "mobile".into(),
                label: "Mobile visible width (640x312)".into(),
                rect: Rect::new(90.0, 0.0, 640.0, 312.0),
            }],
            avatar_occlusions: vec![],
            notes: "Desktop shows 820x312; mobile crops left and right edges to ~640px wide.".into(),
        },
        Preset {
            id: "github-profile".into(),
            name: "GitHub Profile README Banner".into(),
            platform: "GitHub".into(),
            width: 1280,
            height: 320,
            layout_family: LayoutFamily::Wide,
            safe_area: Rect::new(56.0, 32.0, 1168.0, 256.0),
            viewports: vec![],
            avatar_occlusions: vec![],
            notes: "4:1 header banner for GitHub profile READMEs. No avatar overlap; full safe width available.".into(),
        },
        Preset {
            id: "bluesky-header".into(),
            name: "Bluesky Profile Header".into(),
            platform: "Bluesky".into(),
            width: 1500,
            height: 500,
            layout_family: LayoutFamily::Wide,
            safe_area: Rect::new(350.0, 60.0, 1090.0, 380.0),
            viewports: vec![],
            avatar_occlusions: vec![OcclusionZone {
                id: "avatar-desktop".into(),
                label: "Avatar (desktop/mobile)".into(),
                device: "desktop".into(),
                shape: OcclusionShape::Circle(Circle::new(165.0, 480.0, 140.0)),
            }],
            notes: "3:1 header similar to X with circular avatar overlap at bottom-left.".into(),
        },
        Preset {
            id: "twitch-banner".into(),
            name: "Twitch Profile Banner".into(),
            platform: "Twitch".into(),
            width: 1200,
            height: 480,
            layout_family: LayoutFamily::Wide,
            safe_area: Rect::new(120.0, 80.0, 960.0, 320.0),
            viewports: vec![],
            avatar_occlusions: vec![],
            notes: "2.5:1 channel banner; edges scale responsively on ultrawide monitors.".into(),
        },
        Preset {
            id: "discord-profile".into(),
            name: "Discord Profile Banner".into(),
            platform: "Discord".into(),
            width: 600,
            height: 240,
            layout_family: LayoutFamily::Wide,
            safe_area: Rect::new(180.0, 26.0, 396.0, 188.0),
            viewports: vec![],
            avatar_occlusions: vec![OcclusionZone {
                id: "avatar".into(),
                label: "Avatar".into(),
                device: "all".into(),
                shape: OcclusionShape::Circle(Circle::new(86.0, 224.0, 74.0)),
            }],
            notes: "Compact 2.5:1 banner for Discord Nitro profiles with circular avatar bottom-left.".into(),
        },
    ]
}

pub fn get_preset(id: &str) -> Option<Preset> {
    all_presets().into_iter().find(|p| p.id == id)
}
