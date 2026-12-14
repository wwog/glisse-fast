//! Static glass rendering for GPUI 0.3.0.
//!
//! **Capability boundary:** GPUI 0.3.0 has no public element-level backdrop
//! filter and does not expose a way to sample already-painted pixels beneath
//! an element. This renderer therefore never claims real blur or refraction.
//! It paints a static material impression: tint film, cached procedural
//! grain/frost, inner shade, top/edge light and an outer drop shadow. The
//! press light is a cached radial texture, and every deformation is a
//! re-computed Bézier path, not a layout change.
//!
//! Layer order is fixed:
//! drop shadow → tint film → press light → grain → inner shadow →
//! top highlight → edge gradient → optional static dispersion.

#![deny(missing_debug_implementations)]

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
    sync::Arc,
};

use glass_texture::TextureKey;
use glass_theme::{Color, GlassRecipe, ThemeMode, hsla_from};
use gpui::{
    Background, Bounds, BoxShadow, Corners, Hsla, Path, PathBuilder, Pixels, Point, RenderImage,
    Styled, Window, canvas, hsla, linear_color_stop, linear_gradient, point, px, size,
};
use image::{Frame, ImageBuffer, Rgba};
use rubber_physics::{StretchGeometry, Vec2};

thread_local! {
    /// Textures live for the life of the thread. They are keyed by every
    /// input that changes pixels, so a pointer move never regenerates one.
    static TEXTURES: RefCell<HashMap<TextureKey, Arc<RenderImage>>> =
        RefCell::new(HashMap::new());
}

fn gpui_color(color: Color) -> Hsla {
    let (h, s, l, a) = hsla_from(color);
    hsla(h, s, l, a)
}

fn solid(color: Color) -> Background {
    Background::from(gpui_color(color))
}

fn transparent() -> Hsla {
    gpui_color(Color::TRANSPARENT)
}

fn render_image(data: glass_texture::TextureData) -> Arc<RenderImage> {
    let buffer: ImageBuffer<Rgba<u8>, Vec<u8>> =
        ImageBuffer::from_raw(data.width, data.height, data.rgba)
            .expect("texture dimensions and buffer length agree");
    Arc::new(RenderImage::new(vec![Frame::new(buffer)]))
}

fn texture(key: TextureKey) -> Arc<RenderImage> {
    TEXTURES.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some(image) = cache.get(&key) {
            return image.clone();
        }
        let image = render_image(key.generate());
        cache.insert(key, image.clone());
        image
    })
}

/// Cached static decoration for one frame. Only `Arc` clones are handed to
/// paint; the pixels are not recomputed.
#[derive(Clone, Debug, Default)]
pub struct PreparedGlass {
    grain: Option<Arc<RenderImage>>,
    glow: Option<Arc<RenderImage>>,
}

/// Static optics knobs exposed by GLISSE's `Glass` component. None of these
/// perform backdrop sampling; they shape the painted material only.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlassOptics {
    /// Width of the lit rim in points.
    pub bezel: f32,
    /// Depth multiplier for the inner shade.
    pub thickness: f32,
    /// Static magnifier cue: glow size and rim emphasis.
    pub zoom: f32,
    /// Saturation multiplier on the rim and dispersion edge.
    pub rim_saturation: f32,
    /// Frost strength impression. In GLISSE this also drives `backdrop-filter`;
    /// here it only scales the translucent film and grain (no sampling).
    pub blur: f32,
}

impl Default for GlassOptics {
    fn default() -> Self {
        Self {
            bezel: 1.0,
            thickness: 1.0,
            zoom: 1.0,
            rim_saturation: 1.0,
            blur: 1.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Radius {
    Fixed(f32),
    /// `min(width, height) / 2`, the SDF-style capsule GLISSE uses for buttons,
    /// switches, tab bars and pills.
    Capsule,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PressGlow {
    /// Normalized position inside the element (0..1).
    pub center: Vec2,
    /// 0..1/6, GLISSE's peak exposure.
    pub amount: f32,
}

impl Default for PressGlow {
    fn default() -> Self {
        Self {
            center: Vec2::new(0.5, 0.5),
            amount: 0.0,
        }
    }
}

/// Everything needed to paint one pane of glass.
#[derive(Clone, Copy, Debug)]
pub struct GlassPaint {
    pub recipe: GlassRecipe,
    pub optics: GlassOptics,
    pub radius: Radius,
    pub pressed: bool,
    pub stretch: StretchGeometry,
    pub glow: PressGlow,
    pub mode: ThemeMode,
    /// A static chromatic edge for lifted tab/segment lenses.
    pub dispersion: bool,
}

impl GlassPaint {
    pub fn new(recipe: GlassRecipe, mode: ThemeMode) -> Self {
        Self {
            recipe,
            optics: GlassOptics::default(),
            radius: Radius::Fixed(16.0),
            pressed: false,
            stretch: StretchGeometry::default(),
            glow: PressGlow::default(),
            mode,
            dispersion: false,
        }
    }

    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = Radius::Fixed(radius);
        self
    }

    pub fn capsule(mut self) -> Self {
        self.radius = Radius::Capsule;
        self
    }

    pub fn pressed(mut self, pressed: bool) -> Self {
        self.pressed = pressed;
        self
    }

    pub fn stretch(mut self, stretch: StretchGeometry) -> Self {
        self.stretch = stretch;
        self
    }

    pub fn glow(mut self, center: Vec2, amount: f32) -> Self {
        self.glow = PressGlow {
            center,
            amount: amount.clamp(0.0, 1.0 / 6.0),
        };
        self
    }

    pub fn optics(mut self, optics: GlassOptics) -> Self {
        self.optics = optics;
        self
    }

    pub fn recipe_with(mut self, recipe: GlassRecipe) -> Self {
        self.recipe = recipe;
        self
    }

    pub fn dispersion(mut self, dispersion: bool) -> Self {
        self.dispersion = dispersion;
        self
    }

    pub fn radius_for(&self, bounds: Bounds<Pixels>) -> f32 {
        let w: f32 = bounds.size.width.into();
        let h: f32 = bounds.size.height.into();
        match self.radius {
            Radius::Fixed(radius) => radius.max(0.0).min(w.min(h) * 0.5),
            Radius::Capsule => w.min(h) * 0.5,
        }
    }
}

/// Builds a rounded-rectangle path in window coordinates, deformable around
/// its centre. Control points are transformed with the vertices, so a pull
/// bends the shape instead of just scaling its bounding box.
pub fn rounded_path(
    bounds: Bounds<Pixels>,
    radius: f32,
    stretch: StretchGeometry,
    stroke_width: Option<Pixels>,
    offset: Point<Pixels>,
) -> Option<Path> {
    let center = bounds.center();
    rounded_path_around(bounds, radius, center, stretch, stroke_width, offset)
}

fn rounded_path_around(
    bounds: Bounds<Pixels>,
    radius: f32,
    center: Point<Pixels>,
    stretch: StretchGeometry,
    stroke_width: Option<Pixels>,
    offset: Point<Pixels>,
) -> Option<Path> {
    let stroke = stroke_width.map(|width| width.max(px(0.0)));
    let bounds = if let Some(width) = stroke {
        bounds.inset(width * 0.5)
    } else {
        bounds
    };
    let width: f32 = bounds.size.width.into();
    let height: f32 = bounds.size.height.into();
    if width <= 0.5 || height <= 0.5 {
        return None;
    }
    let radius = (radius - stroke.map(f32::from).unwrap_or(0.0))
        .max(0.0)
        .min(width * 0.5)
        .min(height * 0.5);

    let mut builder = match stroke {
        Some(width) => PathBuilder::stroke(width),
        None => PathBuilder::fill(),
    };

    let left = f32::from(bounds.origin.x);
    let top = f32::from(bounds.origin.y);
    let right = left + width;
    let bottom = top + height;
    let k = radius * 0.552_284_8;

    let map = |x: f32, y: f32| -> Point<Pixels> {
        let local = Vec2::new(x - f32::from(center.x), y - f32::from(center.y));
        let deformed = stretch.deform(local);
        point(
            center.x + px(deformed.x) + offset.x,
            center.y + px(deformed.y) + offset.y,
        )
    };

    builder.move_to(map(left + radius, top));
    builder.line_to(map(right - radius, top));
    builder.cubic_bezier_to(
        map(right, top + radius),
        map(right - radius + k, top),
        map(right, top + radius - k),
    );
    builder.line_to(map(right, bottom - radius));
    builder.cubic_bezier_to(
        map(right - radius, bottom),
        map(right, bottom - radius + k),
        map(right - radius + k, bottom),
    );
    builder.line_to(map(left + radius, bottom));
    builder.cubic_bezier_to(
        map(left, bottom - radius),
        map(left + radius - k, bottom),
        map(left, bottom - radius + k),
    );
    builder.line_to(map(left, top + radius));
    builder.cubic_bezier_to(
        map(left + radius, top),
        map(left, top + radius - k),
        map(left + radius - k, top),
    );
    builder.close();
    builder.build().ok()
}

/// Paint a solid rounded fill at a deformation.
pub fn fill_rounded(
    window: &mut Window,
    bounds: Bounds<Pixels>,
    radius: f32,
    color: Color,
    stretch: StretchGeometry,
) {
    if color.a <= 0.001 {
        return;
    }
    if let Some(path) = rounded_path(bounds, radius, stretch, None, Point::default()) {
        window.paint_path(path, solid(color));
    }
}

/// Paint a rounded stroke. The stroke is inset so it stays inside the pane.
pub fn stroke_rounded(
    window: &mut Window,
    bounds: Bounds<Pixels>,
    radius: f32,
    width: f32,
    color: Color,
    stretch: StretchGeometry,
) {
    if color.a <= 0.001 || width <= 0.0 {
        return;
    }
    if let Some(path) = rounded_path(bounds, radius, stretch, Some(px(width)), Point::default()) {
        window.paint_path(path, solid(color));
    }
}

/// Paint the full static material. Public so a component with custom
/// geometry can compose the same layers instead of forking the look.
pub fn paint_glass(
    window: &mut Window,
    bounds: Bounds<Pixels>,
    paint: &GlassPaint,
    prepared: &PreparedGlass,
) {
    let width: f32 = bounds.size.width.into();
    let height: f32 = bounds.size.height.into();
    if width <= 1.0 || height <= 1.0 {
        return;
    }
    let radius = paint.radius_for(bounds);
    let recipe = paint.recipe;
    let stretch = paint.stretch;
    let optics = paint.optics;

    // 1. Outer shadow. GPUI's rounded-quad shadow has a real blur, so a
    //    static pane gets the same soft contact/ambient shadow as GLISSE's
    //    CSS instead of a stack of hard-edged offset paths. During a pull the
    //    silhouette is no longer a rounded quad, so use one subtle path pass.
    if recipe.drop_shadow.a > 0.001 {
        if !stretch.is_deformed() {
            let shadow = BoxShadow::new(
                px(0.0),
                px(recipe.shadow.offset_y),
                gpui_color(recipe.drop_shadow),
            )
            .blur_radius(px(recipe.shadow.blur))
            .spread_radius(px(recipe.shadow.spread));
            window.paint_drop_shadows(bounds, Corners::all(px(radius)), &[shadow]);
        } else if let Some(path) =
            rounded_path(bounds, radius, stretch, None, point(px(0.0), px(2.0)))
        {
            window.paint_path(path, solid(recipe.drop_shadow.scaled_alpha(0.35)));
        }
    }

    // 2. Tint film. Dense enough to be material, not a plain opacity veil.
    let face = recipe.face_for(paint.pressed);
    if face.a > 0.001 {
        if let Some(path) = rounded_path(bounds, radius, stretch, None, Point::default()) {
            let top = face.lighten(recipe.face_gradient);
            let bottom = face.darken(recipe.face_gradient * 0.7);
            window.paint_path(
                path,
                linear_gradient(
                    180.0,
                    linear_color_stop(gpui_color(top), 0.0),
                    linear_color_stop(gpui_color(bottom), 1.0),
                ),
            );
        }
    }

    // 3. Static frost wash. This is an impression only; there is no sampling.
    if recipe.frost > 0.001 {
        let frost = (recipe.frost * (0.55 + 0.45 * (optics.blur.clamp(0.0, 2.0) / 2.0))).min(1.2);
        if let Some(path) = rounded_path(bounds, radius, stretch, None, Point::default()) {
            window.paint_path(
                path,
                linear_gradient(
                    180.0,
                    linear_color_stop(gpui_color(recipe.top_sheen.scaled_alpha(0.12 * frost)), 0.0),
                    linear_color_stop(
                        gpui_color(recipe.bottom_shade.scaled_alpha(0.06 * frost)),
                        1.0,
                    ),
                ),
            );
        }
    }

    // 4. Press light: cached gaussian texture, centred under the pointer and
    //    clamped to stay inside the pane so it cannot spill as a square.
    if paint.glow.amount > 0.001 {
        if let Some(glow) = &prepared.glow {
            let glow_size = (width.min(height) * 1.55 * optics.zoom).max(16.0);
            let margin = glow_size * 0.5 + 1.0;
            let mut cx = f32::from(bounds.origin.x) + width * paint.glow.center.x;
            let mut cy = f32::from(bounds.origin.y) + height * paint.glow.center.y;
            if width > margin * 2.0 {
                cx = cx.clamp(
                    f32::from(bounds.origin.x) + margin,
                    f32::from(bounds.origin.x) + width - margin,
                );
            } else {
                cx = f32::from(bounds.center().x);
            }
            if height > margin * 2.0 {
                cy = cy.clamp(
                    f32::from(bounds.origin.y) + margin,
                    f32::from(bounds.origin.y) + height - margin,
                );
            } else {
                cy = f32::from(bounds.center().y);
            }
            let glow_bounds = Bounds {
                origin: point(px(cx - glow_size * 0.5), px(cy - glow_size * 0.5)),
                size: size(px(glow_size), px(glow_size)),
            };
            let _ = window.paint_image(
                glow_bounds,
                glow_bounds,
                Corners::default(),
                glow.clone(),
                0,
                false,
            );
        }
    }

    // 5. Cached procedural grain. The image itself is generated once per size
    //    bucket and mode; this call only uploads/atlas-caches it.
    if let Some(grain) = &prepared.grain {
        let inset = px(0.75);
        let image_bounds = bounds.inset(inset);
        if image_bounds.size.width > px(1.0) && image_bounds.size.height > px(1.0) {
            let _ = window.paint_image(
                image_bounds,
                image_bounds,
                Corners::all(px((radius - 0.75).max(0.0))),
                grain.clone(),
                0,
                false,
            );
        }
    }

    // 6. Inner shade: GLISSE's inset 0 4px 10px, with GPUI's real inset
    //    shadow for the static silhouette. A pulled path keeps a narrow
    //    stroked fallback because the inset primitive is rounded-quad only.
    if recipe.inner_shadow.a > 0.001 && optics.thickness > 0.0 {
        if !stretch.is_deformed() {
            let inset = BoxShadow {
                color: gpui_color(recipe.inner_shadow),
                offset: point(px(0.0), px(4.0 * optics.thickness)),
                blur_radius: px(10.0 * optics.thickness),
                spread_radius: px(0.0),
                inset: true,
            };
            window.paint_inset_shadows(bounds, Corners::all(px(radius)), &[inset]);
        } else {
            let inner_alpha = (recipe.inner_shadow.a * 3.0 * optics.thickness).clamp(0.0, 0.55);
            let inset = 1.25 * optics.thickness.max(0.5);
            let width = (2.4 * optics.thickness).clamp(1.0, 6.0);
            if let Some(path) = rounded_path(
                bounds.inset(px(inset)),
                (radius - inset).max(0.0),
                stretch,
                Some(px(width)),
                Point::default(),
            ) {
                window.paint_path(
                    path,
                    linear_gradient(
                        180.0,
                        linear_color_stop(
                            gpui_color(recipe.inner_shadow.with_alpha(inner_alpha)),
                            0.0,
                        ),
                        linear_color_stop(transparent(), 0.62),
                    ),
                );
            }
        }
    }

    // 7. Top highlight. The rim is lit along its top, with a fainter counter
    //    light along the bottom, as GLISSE's field glass is.
    let shine = (recipe.rim_strength * 2.0 * optics.zoom).clamp(0.0, 1.0);
    if shine > 0.001 {
        let bezel = optics.bezel.max(0.5);
        if let Some(path) = rounded_path(bounds, radius, stretch, Some(px(bezel)), Point::default())
        {
            window.paint_path(
                path,
                linear_gradient(
                    180.0,
                    linear_color_stop(gpui_color(recipe.rim.with_alpha(0.20 * shine)), 0.0),
                    linear_color_stop(transparent(), 0.48),
                ),
            );
        }
        if let Some(path) = rounded_path(
            bounds,
            radius,
            stretch,
            Some(px(bezel * 0.8)),
            Point::default(),
        ) {
            window.paint_path(
                path,
                linear_gradient(
                    0.0,
                    linear_color_stop(transparent(), 0.52),
                    linear_color_stop(gpui_color(recipe.rim.with_alpha(0.08 * shine)), 1.0),
                ),
            );
        }
    }

    // 8. Edge gradient: a hairline that keeps the material attached to its
    //    silhouette, darker at the bottom where the pane is thickest.
    if recipe.edge.a > 0.001 {
        if let Some(path) = rounded_path(bounds, radius, stretch, Some(px(0.85)), Point::default())
        {
            window.paint_path(
                path,
                linear_gradient(
                    180.0,
                    linear_color_stop(
                        gpui_color(recipe.edge.with_alpha(recipe.edge.a * 0.45)),
                        0.0,
                    ),
                    linear_color_stop(gpui_color(recipe.edge), 1.0),
                ),
            );
        }
    }

    // 9. Static chromatic edge for lifted lenses. No displacement, no
    //    sampling: just two low-alpha temperature bands clipped to the rim.
    if paint.dispersion {
        if let Some(path) = rounded_path(bounds, radius, stretch, Some(px(1.0)), Point::default()) {
            let cool = recipe
                .dispersion_edge
                .saturate(optics.rim_saturation)
                .with_alpha(0.16);
            let warm = Color::rgba8(255, 180, 220, 46)
                .saturate(optics.rim_saturation)
                .with_alpha(0.12);
            window.paint_path(
                path,
                linear_gradient(
                    90.0,
                    linear_color_stop(gpui_color(cool), 0.0),
                    linear_color_stop(gpui_color(warm), 1.0),
                ),
            );
        }
    }
}

/// A canvas that paints the glass. Put it behind a component's label; it
/// never changes layout and may draw a few points outside its bounds while a
/// pull is resolving.
pub fn glass_element(paint: GlassPaint) -> gpui::Canvas<PreparedGlass> {
    canvas(
        move |bounds, _window, _cx| prepare(bounds, &paint),
        move |bounds, prepared: PreparedGlass, window, _cx| {
            paint_glass(window, bounds, &paint, &prepared);
        },
    )
}

/// Same renderer, but records the laid-out bounds for pointer math. The
/// bounds are the stable layout box; no deformation ever writes back into it.
pub fn glass_element_capturing(
    paint: GlassPaint,
    bounds_cell: Rc<Cell<Option<Bounds<Pixels>>>>,
) -> gpui::Canvas<PreparedGlass> {
    canvas(
        move |bounds, _window, _cx| {
            bounds_cell.set(Some(bounds));
            prepare(bounds, &paint)
        },
        move |bounds, prepared: PreparedGlass, window, _cx| {
            paint_glass(window, bounds, &paint, &prepared);
        },
    )
}

fn prepare(bounds: Bounds<Pixels>, paint: &GlassPaint) -> PreparedGlass {
    let width: f32 = bounds.size.width.into();
    let height: f32 = bounds.size.height.into();
    let mut prepared = PreparedGlass::default();

    if paint.recipe.grain > 0.001 && width >= 2.0 && height >= 2.0 {
        // `blur` is a static frost strength, not a multiplier: 14px of
        // backdrop blur must not turn the grain into television snow.
        let grain_strength = paint.recipe.grain * (0.55 + 0.45 * paint.optics.blur.clamp(0.0, 2.0));
        let key = TextureKey::grain(width, height, paint.mode, grain_strength, 0x6115_5EED);
        prepared.grain = Some(texture(key));
    }

    if paint.glow.amount > 0.001 {
        let strength = (paint.glow.amount * 4.0).clamp(0.0, 1.0);
        let key = TextureKey::glow(128, paint.mode, strength);
        prepared.glow = Some(texture(key));
    }

    prepared
}

/// Paint a cached texture directly. Used by the switch, slider and tab lens
/// for their own magnified static graphics.
pub fn cached_texture(key: TextureKey) -> Arc<RenderImage> {
    texture(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn radius_is_clamped_to_the_shorter_side() {
        let paint = GlassPaint::new(glass_theme::Theme::light().glass_recipe(), ThemeMode::Light)
            .radius(40.0);
        let bounds = Bounds {
            origin: point(px(0.0), px(0.0)),
            size: size(px(100.0), px(40.0)),
        };
        assert_eq!(paint.radius_for(bounds), 20.0);
        let capsule = paint.capsule();
        assert_eq!(capsule.radius_for(bounds), 20.0);
    }

    #[test]
    fn deformation_moves_path_control_points_not_layout() {
        let mut stretch = StretchGeometry::default();
        stretch.axis = Vec2::new(1.0, 0.0);
        stretch.scale_along = 1.2;
        stretch.scale_across = 0.9;
        stretch.strain = 0.2;
        let bounds = Bounds {
            origin: point(px(0.0), px(0.0)),
            size: size(px(100.0), px(40.0)),
        };
        let plain = rounded_path(
            bounds,
            20.0,
            StretchGeometry::default(),
            None,
            Point::default(),
        )
        .unwrap();
        let deformed = rounded_path(bounds, 20.0, stretch, None, Point::default()).unwrap();
        assert_ne!(format!("{:?}", plain), format!("{:?}", deformed));
        // The layout bounds are untouched: callers never receive a new size.
        assert_eq!(bounds.size.width, px(100.0));
    }
}

/// Convenience: the glass canvas as an absolute background layer.
pub fn glass_background(paint: GlassPaint) -> impl gpui::IntoElement {
    glass_element(paint).absolute().inset_0()
}
