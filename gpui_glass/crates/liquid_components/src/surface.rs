//! Shared surface builders. Components compose a `GlassPaint` here instead of
//! assembling their own shadows or highlight stacks.

use glass_render::{GlassOptics, GlassPaint, glass_element, glass_element_capturing};
use glass_theme::{Color, GlassRecipe, Theme};
use gpui::{
    AnyElement, Bounds, BoxShadow, Corners, Div, IntoElement, ParentElement, Pixels, Styled,
    Window, div, px,
};
use rubber_physics::{StretchGeometry, Vec2};
use std::cell::Cell;
use std::rc::Rc;

/// A convenient builder for the static material of one pane.
#[derive(Clone, Copy, Debug)]
pub struct GlassSurface {
    pub paint: GlassPaint,
}

impl GlassSurface {
    pub fn new(theme: &Theme) -> Self {
        Self {
            paint: GlassPaint::new(theme.glass_recipe(), theme.mode),
        }
    }

    pub fn glass(theme: &Theme) -> Self {
        Self::new(theme)
    }

    pub fn field(theme: &Theme) -> Self {
        Self {
            paint: GlassPaint::new(theme.field_recipe(), theme.mode),
        }
    }

    pub fn card(theme: &Theme) -> Self {
        let mut recipe = theme.sheet_recipe();
        recipe.face = theme.surface;
        Self {
            paint: GlassPaint::new(recipe, theme.mode).radius(20.0),
        }
    }

    pub fn clear(theme: &Theme) -> Self {
        Self {
            paint: GlassPaint::new(theme.clear_recipe(), theme.mode),
        }
    }

    pub fn recipe(theme: &Theme, recipe: GlassRecipe) -> Self {
        Self {
            paint: GlassPaint::new(recipe, theme.mode),
        }
    }

    pub fn radius(mut self, radius: f32) -> Self {
        self.paint = self.paint.radius(radius);
        self
    }

    pub fn capsule(mut self) -> Self {
        self.paint = self.paint.capsule();
        self
    }

    pub fn pressed(mut self, pressed: bool) -> Self {
        self.paint = self.paint.pressed(pressed);
        self
    }

    pub fn stretch(mut self, stretch: StretchGeometry) -> Self {
        self.paint = self.paint.stretch(stretch);
        self
    }

    pub fn glow(mut self, center: Vec2, amount: f32) -> Self {
        self.paint = self.paint.glow(center, amount);
        self
    }

    pub fn optics(mut self, optics: GlassOptics) -> Self {
        self.paint = self.paint.optics(optics);
        self
    }

    pub fn dispersion(mut self, on: bool) -> Self {
        self.paint = self.paint.dispersion(on);
        self
    }

    pub fn paint(self) -> GlassPaint {
        self.paint
    }

    /// An absolute background layer that records its laid-out bounds.
    pub fn layer(self, bounds: Rc<Cell<Option<Bounds<Pixels>>>>) -> impl IntoElement {
        glass_element_capturing(self.paint, bounds)
            .absolute()
            .inset_0()
    }

    /// An absolute background layer.
    pub fn background(self) -> impl IntoElement {
        glass_element(self.paint).absolute().inset_0()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlassVariant {
    Regular,
    Clear,
}

/// The public `Glass` surface. It is the same pane as [`GlassPanel`], with
/// builders for GLISSE's blur/bezel/thickness/zoom/rim-saturation knobs.
pub type Glass = GlassPanel;

/// A static pane of glass with content. The canvas is an absolute child, so
/// content never affects the material's geometry and the material never
/// changes the layout box.
pub struct GlassPanel {
    paint: GlassPaint,
    padding: Option<f32>,
    width: Option<f32>,
    height: Option<f32>,
    min_width: Option<f32>,
    min_height: Option<f32>,
    children: Vec<AnyElement>,
}

impl GlassPanel {
    pub fn new(theme: &Theme) -> Self {
        Self {
            paint: GlassSurface::new(theme).paint(),
            padding: None,
            width: None,
            height: None,
            min_width: None,
            min_height: None,
            children: Vec::new(),
        }
    }

    /// The opaque-ish frosted card GLISSE uses for settings/content surfaces.
    /// Because GPUI cannot blur the page behind it, the face is more opaque
    /// than the CSS 0.86 token so the wallpaper doesn't read through as sharp
    /// blobs. This is a deliberate no-backdrop compensation.
    pub fn card(theme: &Theme) -> Self {
        let mut recipe = theme.sheet_recipe();
        recipe.face = match theme.mode {
            glass_theme::ThemeMode::Dark => Color::rgba8(28, 28, 33, 247),
            glass_theme::ThemeMode::Light => theme.surface.with_alpha(0.97),
        };
        recipe.face_active = recipe.face;
        // The reference settings cards are flat: one face colour, a hairline
        // rim, and no top-to-bottom sheen. The glossy gradient of the generic
        // sheet read as a separate material next to them.
        recipe.edge = theme.surface_edge.scaled_alpha(0.55);
        recipe.drop_shadow = theme.drop;
        recipe.frost = 0.16;
        recipe.grain = 0.05;
        recipe.top_sheen = Color::WHITE.with_alpha(0.012);
        recipe.bottom_shade = Color::BLACK.with_alpha(0.0);
        recipe.face_gradient = 0.0;
        recipe.shadow = glass_theme::GlassShadow {
            offset_y: 1.0,
            blur: 3.0,
            spread: 0.0,
        };
        Self {
            paint: GlassPaint::new(recipe, theme.mode).radius(20.0),
            padding: None,
            width: None,
            height: None,
            min_width: None,
            min_height: None,
            children: Vec::new(),
        }
    }

    pub fn surface(surface: GlassSurface) -> Self {
        Self {
            paint: surface.paint(),
            padding: None,
            width: None,
            height: None,
            min_width: None,
            min_height: None,
            children: Vec::new(),
        }
    }

    pub fn recipe(mut self, recipe: GlassRecipe, mode: glass_theme::ThemeMode) -> Self {
        self.paint = GlassPaint::new(recipe, mode);
        self
    }

    pub fn radius(mut self, radius: f32) -> Self {
        self.paint = self.paint.radius(radius);
        self
    }

    pub fn capsule(mut self) -> Self {
        self.paint = self.paint.capsule();
        self
    }

    pub fn padding(mut self, padding: f32) -> Self {
        self.padding = Some(padding);
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }

    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.width = Some(width);
        self.height = Some(height);
        self
    }

    pub fn min_width(mut self, width: f32) -> Self {
        self.min_width = Some(width);
        self
    }

    pub fn min_height(mut self, height: f32) -> Self {
        self.min_height = Some(height);
        self
    }

    /// Static optics: rim width, inner shade depth, static magnifier cue and
    /// rim saturation. These never sample the backdrop.
    pub fn optics(mut self, optics: GlassOptics) -> Self {
        self.paint = self.paint.optics(optics);
        self
    }

    pub fn blur(mut self, blur: f32) -> Self {
        self.paint.optics.blur = blur;
        self
    }

    pub fn bezel(mut self, bezel: f32) -> Self {
        self.paint.optics.bezel = bezel;
        self
    }

    pub fn thickness(mut self, thickness: f32) -> Self {
        self.paint.optics.thickness = thickness;
        self
    }

    pub fn zoom(mut self, zoom: f32) -> Self {
        self.paint.optics.zoom = zoom;
        self
    }

    pub fn rim_saturation(mut self, saturation: f32) -> Self {
        self.paint.optics.rim_saturation = saturation;
        self
    }

    pub fn variant(self, variant: GlassVariant) -> Self {
        match variant {
            GlassVariant::Regular => self,
            GlassVariant::Clear => self.clear(),
        }
    }

    /// SwiftUI's clear glass, as GLISSE exposes it.
    pub fn clear(mut self) -> Self {
        let mode = self.paint.mode;
        let mut recipe = GlassRecipe::default_for(mode);
        let (face, active) = match mode {
            glass_theme::ThemeMode::Light => (
                glass_theme::Color::WHITE.with_alpha(0.14),
                glass_theme::Color::WHITE.with_alpha(0.28),
            ),
            glass_theme::ThemeMode::Dark => (
                glass_theme::Color::WHITE.with_alpha(0.12),
                glass_theme::Color::WHITE.with_alpha(0.24),
            ),
        };
        recipe.face = face;
        recipe.face_active = active;
        recipe.frost = 0.15;
        recipe.grain = 0.20;
        self.paint = self.paint.recipe_with(recipe);
        self
    }

    /// A tint film, opaque enough to read as coloured material.
    pub fn tint(mut self, color: glass_theme::Color) -> Self {
        let mut recipe = self.paint.recipe;
        recipe.face = color.with_alpha(0.86);
        recipe.face_active = color.with_alpha(0.95);
        recipe.rim = color.lighten(0.35).with_alpha(0.5);
        recipe.edge = color.with_alpha(0.3);
        recipe.label = glass_theme::Color::WHITE;
        self.paint = self.paint.recipe_with(recipe);
        self
    }

    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.children.push(child.into_any_element());
        self
    }

    pub fn children(mut self, children: impl IntoIterator<Item = impl IntoElement>) -> Self {
        self.children
            .extend(children.into_iter().map(|child| child.into_any_element()));
        self
    }

    pub fn render(self) -> Div {
        let mut content = div().flex().flex_col().w_full().min_w(px(0.0));
        if let Some(padding) = self.padding {
            content = content.p(px(padding));
        }
        content = content.children(self.children);

        let mut root = div()
            .relative()
            .flex()
            .flex_col()
            .child(glass_element(self.paint).absolute().inset_0())
            .child(content);
        if let Some(width) = self.width {
            root = root.w(px(width));
        }
        if let Some(height) = self.height {
            root = root.h(px(height));
        }
        if let Some(width) = self.min_width {
            root = root.min_w(px(width));
        }
        if let Some(height) = self.min_height {
            root = root.min_h(px(height));
        }
        root
    }
}

impl IntoElement for GlassPanel {
    type Element = AnyElement;

    fn into_element(self) -> Self::Element {
        self.render().into_any_element()
    }
}

/// A small helper for the repeated "absolute canvas behind content" pattern.
pub fn glass_stack(
    surface: GlassSurface,
    bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    content: impl IntoElement,
) -> Div {
    div().relative().child(surface.layer(bounds)).child(content)
}

/// Text with the GLISSE foreground colour.
pub fn label(text: impl Into<gpui::SharedString>, size: f32, color: glass_theme::Color) -> Div {
    div()
        .text_size(px(size))
        .text_color(hsla_from(color))
        .child(text.into())
}

pub fn hsla_from(color: glass_theme::Color) -> gpui::Hsla {
    let (h, s, l, a) = glass_theme::hsla_from(color);
    gpui::hsla(h, s, l, a)
}

/// Center content in a fixed square, used by icon-only buttons and knobs.
pub fn centered(size: f32) -> Div {
    div().flex().items_center().justify_center().size(px(size))
}

/// A GLISSE switch/slider thumb: white knob at rest, clear glass lens when
/// lifted, with the track showing through as a magnified band.
pub fn paint_thumb(
    window: &mut Window,
    bounds: Bounds<Pixels>,
    lift: f32,
    accent: glass_theme::Color,
    shadow: glass_theme::Color,
) {
    let lift = lift.clamp(0.0, 1.0);
    let radius = f32::from(bounds.size.height) * 0.5;
    // A real blurred shadow, not a stack of offset paths. Lifting the thumb
    // grows the shadow the way GLISSE's lens does.
    if shadow.a > 0.001 {
        let blurred = BoxShadow::new(
            px(0.0),
            px(2.0 + 3.0 * lift),
            crate::surface::hsla_from(shadow.with_alpha(shadow.a * (0.55 + 0.45 * lift))),
        )
        .blur_radius(px(8.0 + 8.0 * lift));
        window.paint_drop_shadows(bounds, Corners::all(px(radius)), &[blurred]);
    }

    let face = glass_theme::Color::WHITE.with_alpha(0.97 * (1.0 - lift) + 0.14 * lift);
    glass_render::fill_rounded(
        window,
        bounds,
        radius,
        face,
        rubber_physics::StretchGeometry::default(),
    );

    if lift > 0.001 {
        // The magnified track seen through the lifted lens. This is a painted
        // optical cue, not a sample of the pixels underneath.
        let band_width = f32::from(bounds.size.width) * (0.72 + 0.1 * lift);
        let band_height = 6.0 + 2.0 * lift;
        let band = Bounds {
            origin: gpui::point(
                bounds.center().x - px(band_width * 0.5),
                bounds.center().y - px(band_height * 0.5),
            ),
            size: gpui::size(px(band_width), px(band_height)),
        };
        glass_render::fill_rounded(
            window,
            band,
            band_height * 0.5,
            accent.with_alpha(0.32 * lift),
            rubber_physics::StretchGeometry::default(),
        );
    }

    // Rim, then the two specular arcs GLISSE's thumb shadow carries.
    glass_render::stroke_rounded(
        window,
        bounds,
        radius,
        1.4,
        glass_theme::Color::WHITE.with_alpha(0.56),
        rubber_physics::StretchGeometry::default(),
    );
    glass_render::stroke_rounded(
        window,
        bounds.inset(px(1.2)),
        (radius - 1.2).max(0.0),
        1.0,
        glass_theme::Color::WHITE.with_alpha(0.50),
        rubber_physics::StretchGeometry::default(),
    );
}
