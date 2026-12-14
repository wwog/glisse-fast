//! A pixel-targeted reconstruction of the GLISSE web app's settings screen.
//!
//! The reference capture is the Aurora composer's **Run / Changes / Console**
//! toolbar with the Plan, Performance and Environment panels open. It is
//! rebuilt with the same `liquid_components` used by the gallery, so it is a
//! direct comparison target rather than a separate HTML mock:
//!
//! * header: clear-glass icon groups on the blue chrome;
//! * toolbar: a 56 pt `GlassSegmentedControl` with stacked icons;
//! * Plan: `GlassCheckbox` rows at 22 pt;
//! * Performance: `GlassSlider`, `GlassSwitch`, `GlassStepper`;
//! * Environment: a `GlassPanel` capsule;
//! * live performance card: painted chart, no sampled backdrop.
//!
//! Everything is painted at a fixed 430 × 775 reference size (the viewport
//! reported by the capture itself), centred in the host window. Widths shrink
//! on narrower phones; the height is the capture's.

use glass_theme::{Color, Theme};
use gpui::{
    Context, Font, FontFallbacks, IntoElement, ParentElement, Render, SharedString, Styled, Window,
    canvas, div, linear_color_stop, linear_gradient, prelude::*, px,
};
use liquid_components::{
    GlassCheckbox, GlassPanel, GlassSegmentedControl, GlassSlider, GlassStepper, GlassSurface,
    GlassSwitch, theme,
};

const PAGE_BG: u32 = 0x17171d;
const SECTION: u32 = 0x85858c;

pub struct ReferenceSettings {
    pub segmented: gpui::Entity<GlassSegmentedControl>,
    pub blur: gpui::Entity<GlassSlider>,
    pub wallpaper: gpui::Entity<GlassSwitch>,
    pub turns: gpui::Entity<GlassStepper>,
    pub stress: gpui::Entity<GlassSwitch>,
    pub checks: Vec<gpui::Entity<GlassCheckbox>>,
}

impl ReferenceSettings {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let check_labels = [
            ("Inspect the failing surface", true),
            ("Apply the smallest fix", true),
            ("Run the agent tests", true),
            ("Capture the result", false),
        ];
        let checks = check_labels
            .into_iter()
            .map(|(label, checked)| {
                cx.new(|_| {
                    GlassCheckbox::new(label, checked)
                        .label_size(11.5)
                        .label_gap(8.0)
                        .label_color(Color::rgba8(245, 245, 247, 204))
                        .label_color_checked(Color::rgba8(235, 235, 245, 143))
                        .strike(true)
                })
            })
            .collect();

        Self {
            segmented: cx.new(|_| {
                GlassSegmentedControl::new(["Run", "Changes", "Console"], 1)
                    .segment_width(68.0)
                    .height(52.0)
                    .icons(["◔", "☰", "▣"])
                    .selected_color(Color::hex(0x3b9aff))
                    // The capture was taken mid-press: show the same lifted
                    // lens so the two screens can be compared directly.
                    .preview_lift(1.0)
            }),
            blur: cx.new(|_| GlassSlider::new(36.0).fluid().track_inset(0.0)),
            wallpaper: cx.new(|_| GlassSwitch::new(true)),
            turns: cx.new(|_| GlassStepper::new(8).range(0, 20).show_value(false)),
            stress: cx.new(|_| GlassSwitch::new(false)),
            checks,
        }
    }
}

fn c(hex: u32) -> Color {
    Color::hex(hex)
}

fn hsla(color: Color) -> gpui::Hsla {
    let (h, s, l, a) = glass_theme::hsla_from(color);
    gpui::hsla(h, s, l, a)
}

fn text(value: impl Into<SharedString>, size: f32, color: Color) -> gpui::Div {
    div()
        .text_size(px(size))
        .line_height(px(size * 1.25))
        .text_color(hsla(color))
        .child(value.into())
}

/// Letterspaced section labels. GPUI 0.3.0 has no tracking style, so the
/// spacing is real flex space between characters.
fn tracked(value: &str, size: f32, color: Color, gap: f32) -> gpui::Div {
    div()
        .flex()
        .items_center()
        .gap(px(gap))
        .text_size(px(size))
        .line_height(px((size * 1.45).max(14.0)))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_color(hsla(color))
        .children(value.chars().map(|ch| div().child(ch.to_string())))
}

fn card_padded(theme: &Theme, padding: f32, content: impl IntoElement) -> gpui::Div {
    GlassPanel::card(theme)
        .radius(13.0)
        .padding(padding)
        .child(content)
        .render()
        .flex_none()
}

fn card(theme: &Theme, content: impl IntoElement) -> gpui::Div {
    card_padded(theme, 12.0, content)
}

/// A flatter glass capsule than the generic panel, matching the settings
/// page's Environment well: a single 7% white film with a hairline rim.
fn environment_well(theme: &Theme, content: impl IntoElement) -> gpui::Div {
    let mut recipe = theme.field_recipe();
    recipe.face = Color::WHITE.with_alpha(0.13);
    recipe.face_active = recipe.face;
    recipe.edge = Color::WHITE.with_alpha(0.07);
    recipe.rim_strength = 0.05;
    recipe.top_sheen = Color::WHITE.with_alpha(0.02);
    recipe.bottom_shade = Color::BLACK.with_alpha(0.0);
    recipe.face_gradient = 0.0;
    recipe.frost = 0.0;
    recipe.grain = 0.03;
    recipe.shadow = glass_theme::GlassShadow {
        offset_y: 0.0,
        blur: 0.0,
        spread: 0.0,
    };
    GlassPanel::surface(GlassSurface::recipe(theme, recipe))
        .capsule()
        .child(content)
        .render()
}

fn icon_group(theme: &Theme, width: f32, icons: [(&'static str, f32); 3]) -> gpui::Div {
    GlassPanel::surface(GlassSurface::clear(theme))
        .capsule()
        .size(width, 34.0)
        .child(
            div()
                .flex()
                .items_center()
                .justify_around()
                .size_full()
                .children(icons.into_iter().map(|(icon, nudge)| {
                    // Each glyph sits on its own small glass button inside
                    // the capsule, as the inspector's icon group does.
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(30.0))
                        .rounded_full()
                        .bg(hsla(Color::WHITE.with_alpha(0.055)))
                        .border_1()
                        .border_color(hsla(Color::WHITE.with_alpha(0.05)))
                        .text_size(px(15.0))
                        .line_height(px(18.0))
                        .relative()
                        .top(px(1.5 + nudge))
                        .text_color(hsla(Color::WHITE.with_alpha(0.78)))
                        .child(icon)
                })),
        )
        .render()
}

fn theme_group(theme: &Theme, width: f32) -> gpui::Div {
    GlassPanel::surface(GlassSurface::clear(theme))
        .capsule()
        .size(width, 34.0)
        .child(
            div()
                .flex()
                .items_center()
                .justify_around()
                .size_full()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(30.0))
                        .rounded_full()
                        .bg(hsla(Color::WHITE.with_alpha(0.055)))
                        .text_size(px(16.0))
                        .line_height(px(18.0))
                        .relative()
                        .top(px(4.0))
                        .text_color(hsla(Color::WHITE.with_alpha(0.92)))
                        .child("☀"),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(30.0))
                        .rounded_full()
                        .bg(hsla(Color::WHITE.with_alpha(0.025)))
                        .text_size(px(16.0))
                        .line_height(px(18.0))
                        .relative()
                        .top(px(4.0))
                        .text_color(hsla(Color::WHITE.with_alpha(0.34)))
                        .child("☀"),
                ),
        )
        .render()
}

fn close_circle(theme: &Theme, size: f32) -> gpui::Div {
    div()
        .flex()
        .items_center()
        .justify_center()
        .size(px(size))
        .rounded_full()
        .bg(hsla(Color::WHITE.with_alpha(0.14)))
        .text_size(px(size * 0.55))
        .text_color(hsla(theme.foreground.with_alpha(0.85)))
        .child("×")
}

fn switch_row(label: &str, switch: impl IntoElement) -> gpui::Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .h(px(28.0))
        .child(text(label, 11.5, Color::rgba8(245, 245, 247, 204)))
        .child(switch)
}

fn sparkline(theme: Theme) -> impl IntoElement {
    let fill = theme.fill;
    let rail = theme.fill.with_alpha(0.12);
    div().w(px(132.0)).h(px(30.0)).child(
        canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                glass_render::fill_rounded(
                    window,
                    bounds,
                    4.0,
                    rail,
                    rubber_physics::StretchGeometry::default(),
                );
                let values = [
                    0.38, 0.33, 0.28, 0.30, 0.25, 0.23, 0.31, 0.27, 0.24, 0.29, 0.20, 0.34, 0.30,
                    0.35, 0.31, 0.36, 0.30, 0.33,
                ];
                let mut builder = gpui::PathBuilder::stroke(px(1.6));
                for (index, value) in values.iter().enumerate() {
                    let x = f32::from(bounds.origin.x)
                        + f32::from(bounds.size.width) * index as f32 / (values.len() - 1) as f32;
                    let y = f32::from(bounds.origin.y)
                        + f32::from(bounds.size.height) * (0.12 + value * 2.0);
                    let point = gpui::point(px(x), px(y));
                    if index == 0 {
                        builder.move_to(point);
                    } else {
                        builder.line_to(point);
                    }
                }
                if let Ok(path) = builder.build() {
                    window.paint_path(path, hsla(fill));
                }
            },
        )
        .size_full(),
    )
}

fn panel_heading(theme: &Theme, label: &str, close: Option<gpui::Div>) -> gpui::Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .h(px(22.0))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(div().size(px(6.0)).rounded_full().bg(hsla(theme.on)))
                .child(tracked(label, 9.0, c(0x8d8d96), 0.63)),
        )
        .when_some(close, |this, button| this.child(button))
}

impl Render for ReferenceSettings {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = theme(cx);
        let viewport = f32::from(window.viewport_size().width);
        let width = viewport.clamp(320.0, 430.0);

        let header = div()
            .relative()
            .flex()
            .items_center()
            .w_full()
            .h(px(54.0))
            .flex_none()
            .px(px(16.0))
            .gap(px(10.0))
            .bg(linear_gradient(
                180.0,
                linear_color_stop(hsla(c(0x022776)), 0.0),
                linear_color_stop(hsla(c(0x03408c)), 1.0),
            ))
            .child(div().absolute().inset_0().bg(linear_gradient(
                90.0,
                linear_color_stop(hsla(Color::BLACK.with_alpha(0.0)), 0.0),
                linear_color_stop(hsla(Color::BLACK.with_alpha(0.58)), 1.0),
            )))
            .child(
                GlassPanel::surface(GlassSurface::clear(&theme))
                    .radius(11.0)
                    .size(34.0, 34.0)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .size_full()
                            .text_size(px(16.0))
                            .relative()
                            .top(px(4.0))
                            .text_color(hsla(Color::WHITE.with_alpha(0.9)))
                            .child("☰"),
                    )
                    .render(),
            )
            .child(
                div()
                    .text_size(px(16.0))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(hsla(Color::WHITE))
                    .child("Aurora"),
            )
            .child(div().flex_1())
            .child(icon_group(
                &theme,
                118.0,
                [("◎", 2.5), ("☰", 0.0), ("◔", 1.5)],
            ))
            .child(theme_group(&theme, 76.0));

        let segmented = div()
            .relative()
            .w_full()
            .h(px(82.0))
            .flex_none()
            .child(
                div()
                    .absolute()
                    .left(px(0.0))
                    .right(px(0.0))
                    .top(px(12.0))
                    .pr(px(33.0))
                    .flex()
                    .justify_center()
                    .child(self.segmented.clone()),
            )
            .child(
                div()
                    .absolute()
                    .right(px(11.0))
                    .top(px(24.0))
                    .child(close_circle(&theme, 30.0)),
            );

        let plan = card(
            &theme,
            div()
                .flex()
                .flex_col()
                .gap(px(7.0))
                .pb(px(4.0))
                .child(tracked("PLAN", 9.5, c(SECTION), 0.65).mb(px(2.0)))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(7.0))
                        .children(self.checks.iter().cloned()),
                ),
        );

        let blur_header = div()
            .flex()
            .items_center()
            .justify_between()
            .child(text("Window blur", 11.0, Color::rgba8(245, 245, 247, 204)))
            .child(text("17px", 11.0, Color::rgba8(235, 235, 245, 143)));

        let turns_row = div()
            .flex()
            .items_center()
            .h(px(32.0))
            .child(text("Max turns", 11.5, Color::rgba8(245, 245, 247, 204)))
            .child(div().flex_1())
            .child(self.turns.clone())
            .child(div().w(px(30.0)).flex().justify_end().child(text(
                "8",
                11.0,
                Color::rgba8(235, 235, 245, 143),
            )));

        let performance = card(
            &theme,
            div()
                .flex()
                .flex_col()
                .gap(px(7.0))
                .child(tracked("PERFORMANCE", 9.5, c(SECTION), 0.65).mb(px(2.0)))
                .child(blur_header)
                .child(self.blur.clone())
                .child(switch_row("Move the wallpaper", self.wallpaper.clone()))
                .child(turns_row),
        );

        let environment = card(
            &theme,
            div()
                .flex()
                .flex_col()
                .gap(px(7.0))
                .child(tracked("ENVIRONMENT", 9.5, c(SECTION), 0.65).mb(px(2.0)))
                .child(environment_well(
                    &theme,
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .h(px(42.0))
                        .px(px(14.0))
                        .child(
                            div()
                                .text_size(px(16.0))
                                .line_height(px(18.0))
                                .text_color(hsla(Color::WHITE.with_alpha(0.72)))
                                .child("⊕"),
                        )
                        .child(text("glisse · Node 24", 13.0, c(0xf2f2f7))),
                )),
        )
        .mb(px(10.0));

        let live = GlassPanel::card(&theme)
            .radius(14.0)
            .padding(0.0)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .px(px(11.0))
                    .pt(px(9.0))
                    .pb(px(10.0))
                    .child(panel_heading(
                        &theme,
                        "PERFORMANCE",
                        Some(close_circle(&theme, 22.0)),
                    ))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .mt(px(4.0))
                            .h(px(30.0))
                            .child(
                                div()
                                    .flex()
                                    .items_end()
                                    .gap(px(3.0))
                                    .child(
                                        div()
                                            .text_size(px(26.0))
                                            .line_height(px(26.0))
                                            .font_weight(gpui::FontWeight::MEDIUM)
                                            .text_color(hsla(theme.on))
                                            .child("60"),
                                    )
                                    .child(
                                        div()
                                            .pb(px(2.0))
                                            .text_size(px(8.0))
                                            .line_height(px(10.0))
                                            .font_weight(gpui::FontWeight::MEDIUM)
                                            .text_color(hsla(c(0x67676f)))
                                            .child("FPS"),
                                    ),
                            )
                            .child(sparkline(theme.clone())),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .mt(px(4.0))
                            .child(text("16.7 ms", 8.5, c(0x67676f)))
                            .child(text("0 slow", 8.5, c(0x67676f)))
                            .child(text("0 long", 8.5, c(0x67676f))),
                    )
                    .child(div().mt(px(3.0)).child(text(
                        "DPR 3 · 430×775 · main 0.0ms",
                        8.0,
                        c(0x67676f),
                    )))
                    .child(
                        div()
                            .mt(px(6.0))
                            .h(px(1.0))
                            .w_full()
                            .bg(hsla(theme.foreground.with_alpha(0.08))),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .mt(px(6.0))
                            .h(px(26.0))
                            .child(text("Stress React", 9.5, Color::rgba8(235, 235, 245, 143)))
                            .child(self.stress.clone()),
                    ),
            )
            .render()
            .flex_none();

        let content = div()
            .flex()
            .flex_col()
            .flex_none()
            .gap(px(16.0))
            .px(px(16.0))
            .pt(px(3.0))
            .child(plan)
            .child(performance)
            .child(environment)
            .child(live);

        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(hsla(c(0x0a0a0c)))
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .w(px(width))
                    .h(px(775.0))
                    .overflow_hidden()
                    .bg(hsla(c(PAGE_BG)))
                    .font(Font {
                        family: "Inter".into(),
                        fallbacks: Some(FontFallbacks::from_fonts(vec![
                            "Noto Sans Symbols 2".to_string(),
                        ])),
                        ..Default::default()
                    })
                    .child(header)
                    .child(segmented)
                    .child(content),
            )
    }
}

pub fn is_reference_screen() -> bool {
    #[cfg(target_family = "wasm")]
    {
        web_sys::window()
            .and_then(|window| window.location().search().ok())
            .map(|search| search.contains("screen=reference"))
            .unwrap_or(false)
    }
    #[cfg(not(target_family = "wasm"))]
    {
        false
    }
}
