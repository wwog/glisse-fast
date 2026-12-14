//! GLISSE's colour and material tokens, transcribed from `src/styles.css`.
//!
//! The web implementation uses CSS custom properties. This crate is the same
//! table in Rust, so every GPUI component draws from one source of truth.
//! Colours are linear-free sRGB components in `0..=1`; alpha is straight
//! (not premultiplied).

#![deny(missing_debug_implementations)]

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ThemeMode {
    Light,
    Dark,
}

/// Straight-alpha sRGB colour. Small and `Copy`, so it can live in draw
/// descriptors without allocation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    pub const TRANSPARENT: Self = Self::rgba(0.0, 0.0, 0.0, 0.0);
    pub const WHITE: Self = Self::rgba(1.0, 1.0, 1.0, 1.0);
    pub const BLACK: Self = Self::rgba(0.0, 0.0, 0.0, 1.0);

    pub const fn rgba(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    pub const fn rgb8(r: u8, g: u8, b: u8) -> Self {
        Self::rgba8(r, g, b, 255)
    }

    pub const fn rgba8(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self::rgba(
            r as f32 / 255.0,
            g as f32 / 255.0,
            b as f32 / 255.0,
            a as f32 / 255.0,
        )
    }

    pub const fn hex(hex: u32) -> Self {
        Self::rgb8(
            ((hex >> 16) & 0xff) as u8,
            ((hex >> 8) & 0xff) as u8,
            (hex & 0xff) as u8,
        )
    }

    pub const fn with_alpha(self, a: f32) -> Self {
        Self { a, ..self }
    }

    pub fn scaled_alpha(self, factor: f32) -> Self {
        self.with_alpha((self.a * factor).clamp(0.0, 1.0))
    }

    pub fn opaque(self) -> Self {
        self.with_alpha(1.0)
    }

    pub fn mix(self, other: Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        Self {
            r: self.r + (other.r - self.r) * t,
            g: self.g + (other.g - self.g) * t,
            b: self.b + (other.b - self.b) * t,
            a: self.a + (other.a - self.a) * t,
        }
    }

    /// Source-over compositing, useful for stacked glass films.
    pub fn over(self, under: Self) -> Self {
        let a = self.a + under.a * (1.0 - self.a);
        if a <= f32::EPSILON {
            return Self::TRANSPARENT;
        }
        Self {
            r: (self.r * self.a + under.r * under.a * (1.0 - self.a)) / a,
            g: (self.g * self.a + under.g * under.a * (1.0 - self.a)) / a,
            b: (self.b * self.a + under.b * under.a * (1.0 - self.a)) / a,
            a,
        }
    }

    pub fn lighten(self, amount: f32) -> Self {
        self.mix(Self::WHITE.with_alpha(self.a), amount)
    }

    pub fn darken(self, amount: f32) -> Self {
        self.mix(Self::BLACK.with_alpha(self.a), amount)
    }

    /// Rough saturation shift in HSL, used by the rim-saturation token.
    pub fn saturate(self, amount: f32) -> Self {
        let max = self.r.max(self.g).max(self.b);
        let min = self.r.min(self.g).min(self.b);
        let l = (max + min) * 0.5;
        if max <= min {
            return self;
        }
        let gray = Self::rgba(l, l, l, self.a);
        gray.mix(self, amount.max(0.0))
    }

    pub fn luminance(self) -> f32 {
        0.2126 * self.r + 0.7152 * self.g + 0.0722 * self.b
    }

    pub fn to_array(self) -> [f32; 4] {
        [self.r, self.g, self.b, self.a]
    }

    pub fn to_rgba8(self) -> [u8; 4] {
        [
            (self.r.clamp(0.0, 1.0) * 255.0).round() as u8,
            (self.g.clamp(0.0, 1.0) * 255.0).round() as u8,
            (self.b.clamp(0.0, 1.0) * 255.0).round() as u8,
            (self.a.clamp(0.0, 1.0) * 255.0).round() as u8,
        ]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonVariant {
    /// Clear glass, GLISSE's default button.
    Glass,
    /// Accent-filled primary action.
    Filled,
    /// Tinted glass.
    Tinted,
    /// Red glass, white label.
    Destructive,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlSize {
    Small,
    Medium,
    Large,
}

impl ControlSize {
    pub const fn height(self) -> f32 {
        match self {
            Self::Small => 28.0,
            Self::Medium => 32.0,
            Self::Large => 40.0,
        }
    }

    pub const fn padding(self) -> f32 {
        match self {
            Self::Small => 12.0,
            Self::Medium => 14.0,
            Self::Large => 16.0,
        }
    }

    pub const fn font(self) -> f32 {
        match self {
            Self::Small | Self::Medium => 13.0,
            Self::Large => 14.0,
        }
    }
}

/// The blur/offset of a pane's outer shadow. GPUI 0.3.0 can render these as
/// real blurred shadows for rounded rects, unlike a stack of offset paths.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlassShadow {
    pub offset_y: f32,
    pub blur: f32,
    pub spread: f32,
}

impl Default for GlassShadow {
    fn default() -> Self {
        Self {
            offset_y: 1.0,
            blur: 3.0,
            spread: 0.0,
        }
    }
}

/// Everything the renderer needs for one pane of glass.
///
/// This is the static material only. Pointer light, deformation and spring
/// state are supplied separately by `glass_render` and `rubber_physics`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlassRecipe {
    pub face: Color,
    pub face_active: Color,
    pub edge: Color,
    pub rim: Color,
    pub rim_strength: f32,
    pub inner_shadow: Color,
    pub drop_shadow: Color,
    pub top_sheen: Color,
    pub bottom_shade: Color,
    pub label: Color,
    pub placeholder: Color,
    pub frost: f32,
    pub grain: f32,
    pub dispersion_edge: Color,
    /// Slight top-to-bottom tint gradient. Filled/destructive buttons are
    /// flat like GLISSE's; glass surfaces keep a whisper of shading.
    pub face_gradient: f32,
    pub shadow: GlassShadow,
}

impl GlassRecipe {
    /// A neutral recipe for a bare surface, used by the `Glass` builder.
    pub fn default_for(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Light => Theme::light().glass_recipe(),
            ThemeMode::Dark => Theme::dark().glass_recipe(),
        }
    }

    pub fn face_for(&self, pressed: bool) -> Color {
        if pressed { self.face_active } else { self.face }
    }
}

/// A full token set. Field names follow the CSS custom properties closely so
/// regressions can be diffed against `styles.css`.
#[derive(Clone, Debug)]
pub struct Theme {
    pub mode: ThemeMode,
    pub button: ButtonVariant,

    pub foreground: Color,
    pub muted: Color,

    pub glass: Color,
    pub glass_active: Color,
    pub glass_clear: Color,
    pub glass_clear_active: Color,
    pub sidebar_glass: Color,

    pub edge: Color,
    pub drop: Color,
    pub selection: Color,
    pub tab_selection: Color,
    pub tab_well: Color,
    pub tab_vivid: Color,
    pub lens: Color,
    pub lens_drop: Color,
    pub segment_track: Color,
    pub segment_thumb: Color,
    pub segment_label: Color,
    pub segment_lens: Color,

    pub surface: Color,
    pub surface_edge: Color,
    pub shadow: Color,
    pub highlight: Color,
    pub hover: Color,
    pub separator: Color,
    pub destructive: Color,
    pub track: Color,
    pub rail: Color,
    pub within: Color,
    pub within_active: Color,
    pub dialog_action: Color,
    pub dialog_action_active: Color,

    pub on: Color,
    pub fill: Color,
    pub ring: Color,
    pub lens_shine: f32,
    pub rim_shine: f32,

    pub field_glass: Color,
    pub field_glass_active: Color,
    pub field_saturate: f32,
    pub field_gain: f32,
    pub field_shine: f32,
    pub field_outline: Color,
    pub field_shade: Color,
    pub field_inner: Color,
    pub placeholder: Color,
    pub input_clear: Color,

    pub wallpaper_top: Color,
    pub wallpaper_middle: Color,
    pub wallpaper_bottom: Color,
    pub wallpaper_blob: Color,
}

impl Default for Theme {
    fn default() -> Self {
        Self::light()
    }
}

impl Theme {
    pub fn light() -> Self {
        let selection = Color::rgba8(0, 0, 0, 26);
        Self {
            mode: ThemeMode::Light,
            button: ButtonVariant::Glass,
            foreground: Color::rgba8(0, 0, 0, 224),
            muted: Color::rgba8(60, 60, 67, 153),
            glass: Color::rgba8(255, 255, 255, 153),
            glass_active: Color::rgba8(236, 236, 240, 217),
            glass_clear: Color::rgba8(255, 255, 255, 36),
            glass_clear_active: Color::rgba8(255, 255, 255, 71),
            sidebar_glass: Color::rgba8(227, 226, 225, 153),
            edge: Color::rgba8(0, 0, 0, 20),
            drop: Color::rgba8(0, 0, 0, 15),
            selection,
            tab_selection: selection,
            tab_well: Color::TRANSPARENT,
            tab_vivid: Color::rgba8(0, 0, 0, 20),
            lens: Color::rgba8(0, 0, 0, 8),
            lens_drop: Color::rgba8(0, 0, 0, 28),
            segment_track: Color::rgba8(118, 118, 128, 31),
            segment_thumb: Color::WHITE,
            segment_label: Color::BLACK,
            segment_lens: Color::rgba8(0, 0, 0, 8),
            surface: Color::rgba8(250, 250, 252, 219),
            surface_edge: Color::rgba8(0, 0, 0, 20),
            shadow: Color::rgba8(25, 25, 35, 31),
            highlight: Color::rgba8(60, 60, 67, 23),
            hover: Color::rgba8(0, 0, 0, 13),
            separator: Color::rgba8(60, 60, 67, 38),
            destructive: Color::hex(0xff383c),
            track: Color::rgba8(59, 59, 66, 77),
            rail: Color::rgba8(0, 0, 0, 26),
            within: Color::rgba8(0, 0, 0, 15),
            within_active: Color::rgba8(0, 0, 0, 28),
            dialog_action: Color::rgba8(0, 0, 0, 26),
            dialog_action_active: Color::rgba8(0, 0, 0, 43),
            on: Color::hex(0x34c759),
            fill: Color::hex(0x0088ff),
            ring: Color::rgba8(0, 0, 0, 102),
            lens_shine: -1.5,
            rim_shine: 0.30,
            field_glass: Color::rgba8(252, 252, 252, 128),
            field_glass_active: Color::rgba8(236, 236, 240, 204),
            field_saturate: 1.95,
            field_gain: 1.0,
            field_shine: 0.50,
            field_outline: Color::rgba8(0, 0, 0, 15),
            field_shade: Color::rgba8(0, 0, 0, 18),
            field_inner: Color::rgba8(0, 0, 0, 5),
            placeholder: Color::rgba8(0, 0, 0, 128),
            input_clear: Color::rgba8(0, 0, 0, 128),
            wallpaper_top: Color::hex(0xdfe7f5),
            wallpaper_middle: Color::hex(0xc8d5ec),
            wallpaper_bottom: Color::hex(0xe9e3ef),
            wallpaper_blob: Color::rgba8(255, 255, 255, 150),
        }
    }

    pub fn dark() -> Self {
        Self {
            mode: ThemeMode::Dark,
            button: ButtonVariant::Glass,
            foreground: Color::WHITE,
            muted: Color::rgba8(235, 235, 245, 153),
            glass: Color::rgba8(40, 40, 40, 158),
            glass_active: Color::rgba8(70, 70, 70, 158),
            glass_clear: Color::rgba8(255, 255, 255, 31),
            glass_clear_active: Color::rgba8(255, 255, 255, 61),
            sidebar_glass: Color::rgba8(19, 19, 19, 158),
            edge: Color::rgba8(255, 255, 255, 20),
            drop: Color::TRANSPARENT,
            selection: Color::rgba8(255, 255, 255, 37),
            tab_selection: Color::TRANSPARENT,
            tab_well: Color::rgba8(0, 0, 0, 64),
            tab_vivid: Color::rgba8(255, 255, 255, 46),
            lens: Color::rgba8(255, 255, 255, 14),
            lens_drop: Color::TRANSPARENT,
            segment_track: Color::TRANSPARENT,
            segment_thumb: Color::rgba8(235, 235, 245, 77),
            segment_label: Color::WHITE,
            segment_lens: Color::TRANSPARENT,
            surface: Color::rgba8(28, 28, 31, 219),
            surface_edge: Color::rgba8(255, 255, 255, 33),
            shadow: Color::rgba8(0, 0, 0, 97),
            highlight: Color::rgba8(235, 235, 245, 33),
            hover: Color::rgba8(255, 255, 255, 26),
            separator: Color::rgba8(235, 235, 245, 41),
            destructive: Color::hex(0xff4245),
            track: Color::rgba8(235, 235, 245, 77),
            rail: Color::rgba8(255, 255, 255, 26),
            within: Color::rgba8(255, 255, 255, 23),
            within_active: Color::rgba8(255, 255, 255, 43),
            dialog_action: Color::rgba8(255, 255, 255, 38),
            dialog_action_active: Color::rgba8(255, 255, 255, 61),
            on: Color::hex(0x30d158),
            fill: Color::hex(0x0091ff),
            ring: Color::rgba8(255, 255, 255, 128),
            lens_shine: 1.0,
            rim_shine: 0.13,
            field_glass: Color::rgba8(110, 110, 110, 89),
            field_glass_active: Color::rgba8(150, 150, 150, 102),
            field_saturate: 1.7,
            field_gain: 1.1,
            field_shine: 0.27,
            field_outline: Color::rgba8(0, 0, 0, 51),
            field_shade: Color::rgba8(0, 0, 0, 51),
            field_inner: Color::TRANSPARENT,
            placeholder: Color::rgba8(255, 255, 255, 168),
            input_clear: Color::rgba8(255, 255, 255, 140),
            wallpaper_top: Color::hex(0x11131a),
            wallpaper_middle: Color::hex(0x1b2130),
            wallpaper_bottom: Color::hex(0x251c2b),
            wallpaper_blob: Color::rgba8(110, 130, 255, 46),
        }
    }

    pub fn toggle(&self) -> Self {
        match self.mode {
            ThemeMode::Light => Self::dark(),
            ThemeMode::Dark => Self::light(),
        }
    }

    pub fn x(&self) -> f32 {
        match self.mode {
            ThemeMode::Light => 1.0,
            ThemeMode::Dark => 0.75,
        }
    }

    /// Plain glass over a colourful background.
    pub fn glass_recipe(&self) -> GlassRecipe {
        self.recipe_from(self.glass, self.glass_active)
    }

    /// Apple's "clear" glass: more of what is behind it, minimal frost.
    pub fn clear_recipe(&self) -> GlassRecipe {
        let mut recipe = self.recipe_from(self.glass_clear, self.glass_clear_active);
        recipe.frost = 0.15;
        recipe.grain = 0.20;
        recipe
    }

    /// The material every control uses for its field/rim (buttons, inputs,
    /// segmented controls, tab bars).
    pub fn field_recipe(&self) -> GlassRecipe {
        let mut recipe = self.recipe_from(self.field_glass, self.field_glass_active);
        recipe.rim_strength = self.field_shine;
        recipe.edge = self.field_outline;
        recipe.inner_shadow = self.field_inner;
        recipe.drop_shadow = self.drop;
        recipe.frost = 0.30;
        recipe.grain = 0.18;
        recipe
    }

    fn recipe_from(&self, face: Color, active: Color) -> GlassRecipe {
        GlassRecipe {
            face,
            face_active: active,
            edge: self.edge,
            rim: Color::WHITE,
            rim_strength: self.rim_shine,
            inner_shadow: Color::rgba8(0, 0, 0, 18),
            drop_shadow: self.drop,
            top_sheen: Color::rgba8(255, 255, 255, 56),
            bottom_shade: Color::rgba8(0, 0, 0, 12),
            label: self.foreground,
            placeholder: self.placeholder,
            frost: 0.35,
            grain: 0.22,
            face_gradient: 0.03,
            shadow: GlassShadow::default(),
            dispersion_edge: if self.mode == ThemeMode::Light {
                Color::rgba8(255, 255, 255, 90)
            } else {
                Color::rgba8(255, 255, 255, 46)
            },
        }
    }

    pub fn button_recipe(&self, variant: ButtonVariant, tint: Option<Color>) -> GlassRecipe {
        match variant {
            ButtonVariant::Glass => {
                let mut recipe = self.field_recipe();
                recipe.label = self.foreground;
                recipe
            }
            ButtonVariant::Filled => {
                let face = tint.unwrap_or(self.fill);
                let mut recipe = self.field_recipe();
                recipe.face = face;
                recipe.face_active = face.mix(Color::BLACK.with_alpha(face.a), 0.15);
                recipe.label = Color::WHITE;
                recipe.top_sheen = Color::WHITE.with_alpha(0.10);
                recipe.bottom_shade = Color::BLACK.with_alpha(0.05);
                recipe.face_gradient = 0.0;
                recipe.frost = 0.0;
                recipe.grain = 0.0;
                recipe
            }
            ButtonVariant::Tinted => {
                let tint = tint.unwrap_or(self.fill);
                // GLISSE tints a button's label; the glass itself only takes
                // the faintest wash of colour, not a plastic fill.
                let mut recipe = self.field_recipe();
                recipe.face = self.field_glass.mix(tint, 0.12);
                recipe.face_active = self.field_glass_active.mix(tint, 0.18);
                recipe.label = tint;
                recipe.rim = Color::WHITE;
                recipe.rim_strength = self.field_shine;
                recipe.edge = self.field_outline;
                recipe.top_sheen = Color::WHITE.with_alpha(0.08);
                recipe.bottom_shade = Color::BLACK.with_alpha(0.04);
                recipe.dispersion_edge = tint.lighten(0.35).with_alpha(0.22);
                recipe.face_gradient = 0.02;
                recipe.frost = 0.30;
                recipe.grain = 0.16;
                recipe
            }
            ButtonVariant::Destructive => {
                let face = self.destructive;
                let mut recipe = self.field_recipe();
                recipe.face = face.with_alpha(0.86);
                recipe.face_active = face
                    .mix(Color::BLACK.with_alpha(face.a), 0.15)
                    .with_alpha(0.86);
                recipe.label = Color::WHITE;
                recipe.top_sheen = Color::WHITE.with_alpha(0.08);
                recipe.bottom_shade = Color::BLACK.with_alpha(0.05);
                recipe.face_gradient = 0.0;
                recipe.frost = 0.0;
                recipe.grain = 0.0;
                recipe
            }
        }
    }

    pub fn menu_recipe(&self) -> GlassRecipe {
        let mut recipe = self.glass_recipe();
        recipe.face = match self.mode {
            ThemeMode::Light => Color::rgba8(250, 250, 252, 196),
            ThemeMode::Dark => Color::rgba8(34, 34, 37, 196),
        };
        recipe.face_active = recipe.face;
        recipe.drop_shadow = self.shadow;
        recipe.frost = 0.55;
        recipe.grain = 0.30;
        recipe.shadow = GlassShadow {
            offset_y: 12.0,
            blur: 40.0,
            spread: 0.0,
        };
        recipe
    }

    pub fn sheet_recipe(&self) -> GlassRecipe {
        let mut recipe = self.glass_recipe();
        recipe.face = self.surface;
        recipe.face_active = self.surface;
        recipe.edge = self.surface_edge;
        recipe.drop_shadow = self.shadow;
        recipe.frost = 0.45;
        recipe.grain = 0.24;
        recipe.shadow = GlassShadow {
            offset_y: 16.0,
            blur: 48.0,
            spread: 0.0,
        };
        recipe
    }

    pub fn dialog_recipe(&self) -> GlassRecipe {
        let mut recipe = self.sheet_recipe();
        recipe.face = self.surface;
        recipe
    }

    pub fn sidebar_recipe(&self) -> GlassRecipe {
        let mut recipe = self.recipe_from(self.sidebar_glass, self.sidebar_glass);
        recipe.frost = 0.40;
        recipe.grain = 0.16;
        recipe
    }

    pub fn accent(&self) -> Color {
        self.fill
    }

    pub fn control_size(&self, size: ControlSize) -> (f32, f32, f32) {
        (size.height(), size.padding(), size.font())
    }

    pub fn selection_text(&self) -> Color {
        match self.mode {
            ThemeMode::Light => self.fill.darken(0.12),
            ThemeMode::Dark => self.fill.lighten(0.18),
        }
    }
}

/// Convert to GPUI's `Hsla`. Kept here as a formula rather than a dependency
/// so the theme crate stays free of GPUI.
pub fn hsla_from(color: Color) -> (f32, f32, f32, f32) {
    let r = color.r.clamp(0.0, 1.0);
    let g = color.g.clamp(0.0, 1.0);
    let b = color.b.clamp(0.0, 1.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) * 0.5;
    let delta = max - min;
    let s = if delta <= f32::EPSILON {
        0.0
    } else {
        delta / (1.0 - (2.0 * l - 1.0).abs()).max(f32::EPSILON)
    };
    let h = if delta <= f32::EPSILON {
        0.0
    } else if max == r {
        ((g - b) / delta).rem_euclid(6.0) / 6.0
    } else if max == g {
        ((b - r) / delta + 2.0) / 6.0
    } else {
        ((r - g) / delta + 4.0) / 6.0
    };
    (h, s, l, color.a)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn light_and_dark_tokens_are_distinct() {
        let light = Theme::light();
        let dark = Theme::dark();
        assert_ne!(light.foreground, dark.foreground);
        assert_eq!(light.glass.r, 1.0);
        assert!(dark.glass.r < 0.3);
        assert_eq!(light.mode, ThemeMode::Light);
        assert_eq!(dark.mode, ThemeMode::Dark);
    }

    #[test]
    fn alpha_is_straight_and_compositing_is_sane() {
        let half_white = Color::WHITE.with_alpha(0.5);
        let over_black = half_white.over(Color::BLACK);
        assert!((over_black.r - 0.5).abs() < 1e-5);
        assert_eq!(over_black.a, 1.0);
    }

    #[test]
    fn button_variants_have_distinct_films() {
        let theme = Theme::light();
        let glass = theme.button_recipe(ButtonVariant::Glass, None);
        let filled = theme.button_recipe(ButtonVariant::Filled, None);
        let tinted = theme.button_recipe(ButtonVariant::Tinted, Some(theme.on));
        let destructive = theme.button_recipe(ButtonVariant::Destructive, None);
        assert_ne!(glass.face, filled.face);
        assert_ne!(filled.face, tinted.face);
        assert_ne!(destructive.face, filled.face);
        assert_eq!(destructive.label, Color::WHITE);
    }

    #[test]
    fn hsla_round_trip_for_primary_channels() {
        let (h, s, l, a) = hsla_from(Color::hex(0x0088ff));
        assert!((h - 0.5833).abs() < 0.01, "hue {h}");
        assert!(s > 0.9);
        assert!((l - 0.5).abs() < 0.01);
        assert_eq!(a, 1.0);
    }

    #[test]
    fn size_tokens_match_glisse() {
        assert_eq!(ControlSize::Small.height(), 28.0);
        assert_eq!(ControlSize::Medium.height(), 32.0);
        assert_eq!(ControlSize::Large.height(), 40.0);
    }
}
