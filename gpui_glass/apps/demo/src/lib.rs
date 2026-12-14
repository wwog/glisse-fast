use std::{borrow::Cow, rc::Rc};

use glass_theme::{ButtonVariant, Color, Theme};
use gpui::{
    App, Bounds, Context, Font, FontFallbacks, Hsla, IntoElement, ParentElement, Render,
    SharedString, Styled, Window, WindowBounds, WindowOptions, div, linear_color_stop,
    linear_gradient, prelude::*, px, size,
};
use liquid_components::{
    Glass, GlassBackButton, GlassBadge, GlassButton, GlassCalendar, GlassCheckbox, GlassChip,
    GlassColorSwatches, GlassDatePicker, GlassDialog, GlassDock, GlassInput, GlassKnob,
    GlassListSection, GlassListTile, GlassMenu, GlassMenuItem, GlassNavigationBar,
    GlassPageIndicator, GlassPanel, GlassPicker, GlassProgressBar, GlassProgressRing, GlassRadio,
    GlassRangeSlider, GlassRating, GlassSearchField, GlassSegmentedControl, GlassSheet,
    GlassSidebar, GlassSlider, GlassSpinner, GlassStepper, GlassSwitch, GlassTab, GlassTabBar,
    GlassThemeGlobal, GlassTimePicker, GlassToast, GlassToolbar, set_theme, theme,
};

pub mod reference;

pub struct Demo {
    pub theme_button: gpui::Entity<GlassButton>,
    pub continue_button: gpui::Entity<GlassButton>,
    pub delete_button: gpui::Entity<GlassButton>,
    pub tinted_button: gpui::Entity<GlassButton>,
    pub sheet_button: gpui::Entity<GlassButton>,
    pub wifi: gpui::Entity<GlassSwitch>,
    pub haptics: gpui::Entity<GlassSwitch>,
    pub volume: gpui::Entity<GlassSlider>,
    pub segmented: gpui::Entity<GlassSegmentedControl>,
    pub input: gpui::Entity<GlassInput>,
    pub search: gpui::Entity<GlassSearchField>,
    pub menu: gpui::Entity<GlassMenu>,
    pub tabs: gpui::Entity<GlassTabBar>,
    pub sheet: gpui::Entity<GlassSheet>,
    pub picker: gpui::Entity<GlassPicker>,
    pub date: gpui::Entity<GlassDatePicker>,
    pub time: gpui::Entity<GlassTimePicker>,
    pub calendar: gpui::Entity<GlassCalendar>,
    pub checkbox: gpui::Entity<GlassCheckbox>,
    pub radio: gpui::Entity<GlassRadio>,
    pub stepper: gpui::Entity<GlassStepper>,
    pub chips: Vec<gpui::Entity<GlassChip>>,
    pub range: gpui::Entity<GlassRangeSlider>,
    pub knob: gpui::Entity<GlassKnob>,
    pub rating: gpui::Entity<GlassRating>,
    pub swatches: gpui::Entity<GlassColorSwatches>,
    pub spinner: gpui::Entity<GlassSpinner>,
    pub dock: gpui::Entity<GlassDock>,
    pub view: usize,
    pub selected_tab: usize,
    pub dialog_open: bool,
    pub toast_open: bool,
    pub sheet_open: bool,
    pub status: SharedString,
}

impl Demo {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let demo = cx.entity();

        let theme_button = {
            let demo = demo.clone();
            cx.new(|_| {
                GlassButton::icon_only("◐").on_action(move |_, cx| {
                    demo.update(cx, |_, cx| {
                        let next = theme(cx).toggle();
                        set_theme(cx, next);
                        cx.notify();
                    });
                })
            })
        };

        let continue_button = {
            let demo = demo.clone();
            cx.new(|_| {
                GlassButton::new("Continue")
                    .variant(ButtonVariant::Filled)
                    .icon("→")
                    .on_action(move |_, cx| {
                        demo.update(cx, |this, cx| {
                            this.sheet_open = true;
                            this.sheet.update(cx, |sheet, cx| sheet.show(cx));
                            cx.notify();
                        });
                    })
            })
        };

        let sheet_button = {
            let demo = demo.clone();
            cx.new(|_| {
                GlassButton::new("Open sheet")
                    .icon("▤")
                    .on_action(move |_, cx| {
                        demo.update(cx, |this, cx| {
                            this.sheet_open = true;
                            this.sheet.update(cx, |sheet, cx| sheet.show(cx));
                            cx.notify();
                        });
                    })
            })
        };

        let delete_button = {
            let demo = demo.clone();
            cx.new(|_| {
                GlassButton::new("Delete")
                    .variant(ButtonVariant::Destructive)
                    .icon("⌫")
                    .on_action(move |_, cx| {
                        demo.update(cx, |this, cx| {
                            this.dialog_open = true;
                            cx.notify();
                        });
                    })
            })
        };

        let tinted_button = {
            let demo = demo.clone();
            cx.new(|_| {
                GlassButton::new("Tinted")
                    .variant(ButtonVariant::Tinted)
                    .tint(Color::hex(0x8b5cf6))
                    .on_action(move |_, cx| {
                        demo.update(cx, |this, cx| {
                            this.status = "Tinted action".into();
                            cx.notify();
                        });
                    })
            })
        };

        let wifi = {
            let demo = demo.clone();
            cx.new(|_| {
                GlassSwitch::new(true).on_change(move |checked, _, cx| {
                    demo.update(cx, |this, cx| {
                        this.status = if checked { "Wi-Fi on" } else { "Wi-Fi off" }.into();
                        cx.notify();
                    });
                })
            })
        };

        let haptics = cx.new(|_| GlassSwitch::new(false));
        let volume = cx.new(|_| GlassSlider::new(62.0).width(320.0).compact_thumb(true));
        let segmented = {
            let demo = demo.clone();
            cx.new(|_| {
                GlassSegmentedControl::new(["Day", "Week", "Month"], 1)
                    .segment_width(73.0)
                    .on_change(move |index, _, cx| {
                        demo.update(cx, |this, cx| {
                            this.view = index;
                            cx.notify();
                        });
                    })
            })
        };

        let input = cx.new(|cx| GlassInput::new("Your name", cx).width(300.0));
        let search = cx.new(|cx| GlassSearchField::search("Search components", cx).width(300.0));

        let menu = {
            let demo = demo.clone();
            cx.new(|_| {
                GlassMenu::new(
                    "Actions",
                    [
                        GlassMenuItem::new("New window").icon("＋"),
                        GlassMenuItem::new("Duplicate").icon("⧉"),
                        GlassMenuItem::new("Rename").icon("✎"),
                        GlassMenuItem::new("Move to Trash")
                            .icon("⌫")
                            .separator_before()
                            .destructive(),
                    ],
                )
                .on_select(move |index, _, cx| {
                    demo.update(cx, |this, cx| {
                        this.status = format!("Menu item {index}").into();
                        cx.notify();
                    });
                })
            })
        };

        let tabs = {
            let demo = demo.clone();
            cx.new(|_| {
                GlassTabBar::new(
                    [
                        GlassTab::new("Home").icon("◉"),
                        GlassTab::new("Studio").icon("✦"),
                        GlassTab::new("Settings").icon("⚙"),
                    ],
                    0,
                )
                .on_change(move |index, _, cx| {
                    demo.update(cx, |this, cx| {
                        this.selected_tab = index;
                        cx.notify();
                    });
                })
            })
        };

        let sheet = {
            let demo = demo.clone();
            cx.new(|_| {
                let mut sheet = GlassSheet::new("Quick Settings").size(560.0, 360.0).body([
                    "The sheet follows the hand with rubber resistance.",
                    "Pull it past 120 pt, or flick it down, to dismiss.",
                    "Everything behind it keeps the same static glass recipe.",
                ]);
                sheet.on_dismiss = Some(Rc::new(move |_, cx| {
                    demo.update(cx, |this, cx| {
                        this.sheet_open = false;
                        cx.notify();
                    });
                }));
                sheet
            })
        };

        let picker =
            cx.new(|_| GlassPicker::new(["Small", "Medium", "Large", "Extra Large", "Display"], 1));
        let date = cx.new(|_| GlassDatePicker::new(2026, 12, 12));
        let time = cx.new(|_| GlassTimePicker::new(9, 41));
        let calendar = cx.new(|_| GlassCalendar::new(2026, 12, 12));

        let checkbox = cx.new(|_| GlassCheckbox::new("Reduce motion", false));
        let radio = cx.new(|_| GlassRadio::new(["Automatic", "Light", "Dark"], 0));
        let stepper = cx.new(|_| GlassStepper::new(3).range(1, 9));
        let chips = vec![
            cx.new(|_| GlassChip::new("Liquid", true)),
            cx.new(|_| GlassChip::new("Spring", false)),
            cx.new(|_| GlassChip::new("Static", false)),
        ];
        let range = cx.new(|_| GlassRangeSlider::new(0.2, 0.72).width(240.0));
        let knob = cx.new(|_| GlassKnob::new(0.64).size(68.0));
        let rating = cx.new(|_| GlassRating::new(4));
        let swatches = cx.new(|_| {
            GlassColorSwatches::new(
                vec![
                    Color::hex(0x0088ff),
                    Color::hex(0x8b5cf6),
                    Color::hex(0xff375f),
                    Color::hex(0xff9f0a),
                    Color::hex(0x30d158),
                ],
                0,
            )
        });

        let spinner = cx.new(|_| GlassSpinner::new().size(20.0));

        let dock = cx.new(|_| {
            GlassDock::new(["✦", "☰", "◈", "⌘", "✎", "⚙"]).on_select(|index, _, _| {
                let _ = index;
            })
        });

        Self {
            theme_button,
            continue_button,
            delete_button,
            tinted_button,
            sheet_button,
            wifi,
            haptics,
            volume,
            segmented,
            input,
            search,
            menu,
            tabs,
            sheet,
            picker,
            date,
            time,
            calendar,
            checkbox,
            radio,
            stepper,
            chips,
            range,
            knob,
            rating,
            swatches,
            spinner,
            dock,
            view: 1,
            selected_tab: 0,
            dialog_open: false,
            toast_open: true,
            sheet_open: false,
            status: "Ready".into(),
        }
    }
}

fn heading(theme: &Theme, title: &str, subtitle: &str) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap(px(2.0))
        .child(
            div()
                .text_size(px(16.0))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(hsla(theme.foreground))
                .child(title.to_string()),
        )
        .child(
            div()
                .text_size(px(11.0))
                .text_color(hsla(theme.muted))
                .child(subtitle.to_string()),
        )
}

pub fn hsla(color: Color) -> Hsla {
    let (h, s, l, a) = glass_theme::hsla_from(color);
    gpui::hsla(h, s, l, a)
}

fn row(gap: f32) -> gpui::Div {
    div().flex().items_center().gap(px(gap))
}

impl Render for Demo {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = theme(cx);
        let viewport_width = f32::from(window.viewport_size().width);
        let wide = viewport_width >= 760.0;
        let card_min_width = if wide { 560.0 } else { 0.0 };
        let page_padding = if wide { 16.0 } else { 10.0 };
        let page_gap = if wide { 16.0 } else { 10.0 };
        let entity = cx.entity();

        let sidebar = GlassSidebar::new("Workspace")
            .items(["Overview", "Components", "Materials", "Motion", "Settings"])
            .selected(1)
            .render(&theme);

        let navbar = GlassNavigationBar::new("Aurora")
            .subtitle("Liquid glass · GPUI 0.3.0")
            .leading_icon("✦")
            .trailing("⌘K")
            .render(&theme);

        let toolbar = GlassToolbar::new(["Select", "Arrange", "Appearance"])
            .title("Studio")
            .selected(0)
            .render(&theme);

        let back = GlassBackButton::new().label("Overview").render(&theme);

        let buttons = if wide {
            row(14.0)
                .child(self.continue_button.clone())
                .child(self.sheet_button.clone())
                .child(self.delete_button.clone())
                .child(self.tinted_button.clone())
                .child(self.theme_button.clone())
        } else {
            div()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(
                    row(10.0)
                        .child(self.continue_button.clone())
                        .child(self.sheet_button.clone()),
                )
                .child(
                    row(10.0)
                        .child(self.delete_button.clone())
                        .child(self.tinted_button.clone())
                        .child(self.theme_button.clone()),
                )
        };
        let controls_card = GlassPanel::card(&theme)
            .radius(24.0)
            .padding(18.0)
            .min_width(card_min_width)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(16.0))
                    .child(heading(&theme, "Controls", "Press, pull, release"))
                    .child(buttons)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .flex_wrap()
                            .gap(px(20.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(10.0))
                                    .child(self.wifi.clone())
                                    .child(
                                        div()
                                            .text_size(px(13.0))
                                            .text_color(hsla(theme.foreground))
                                            .child("Wi-Fi"),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(10.0))
                                    .child(self.haptics.clone())
                                    .child(
                                        div()
                                            .text_size(px(13.0))
                                            .text_color(hsla(theme.foreground))
                                            .child("Haptics"),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(hsla(theme.muted))
                                    .child("Volume"),
                            )
                            .child(self.volume.clone()),
                    )
                    .child(
                        // The weekday selector shares the tab bar's width and
                        // centre line, so their right margins are the same.
                        div()
                            .w_full()
                            .flex()
                            .justify_center()
                            .child(self.segmented.clone()),
                    )
                    .child(self.search.clone())
                    .child(self.input.clone()),
            );

        let overlays_card = GlassPanel::card(&theme).radius(24.0).padding(18.0).child(
            div()
                .flex()
                .flex_col()
                .gap(px(14.0))
                .child(heading(&theme, "Overlays", "Menus, sheets and toasts"))
                .child(
                    row(12.0).child(self.menu.clone()).child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(hsla(theme.muted))
                                    .child("Status"),
                            )
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .text_color(hsla(theme.foreground))
                                    .child(self.status.clone()),
                            ),
                    ),
                )
                .child(
                    GlassListSection::new("Recent")
                        .tile(
                            GlassListTile::new("Aurora")
                                .subtitle("Liquid glass workspace")
                                .icon("✦")
                                .trailing("Now"),
                        )
                        .tile(
                            GlassListTile::new("Materials")
                                .subtitle("Static recipes")
                                .icon("◈")
                                .trailing("2m"),
                        )
                        .tile(
                            GlassListTile::new("Motion")
                                .subtitle("Springs and rubber")
                                .icon("⌘")
                                .trailing("8m"),
                        )
                        .render(&theme),
                ),
        );

        let selection_card = GlassPanel::card(&theme).radius(24.0).padding(18.0).child(
            div()
                .flex()
                .flex_col()
                .gap(px(14.0))
                .child(heading(&theme, "Selection", "Ranges, dials and ratings"))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(18.0))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(4.0))
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .text_color(hsla(theme.muted))
                                        .child("Range"),
                                )
                                .child(self.range.clone()),
                        )
                        .child(self.knob.clone()),
                )
                .child(
                    row(14.0)
                        .child(self.rating.clone())
                        .child(self.stepper.clone()),
                )
                .child(self.swatches.clone())
                .child(
                    row(14.0)
                        .child(self.checkbox.clone())
                        .child(self.radio.clone()),
                )
                .child(row(8.0).children(self.chips.clone())),
        );

        let pickers_card = GlassPanel::card(&theme).radius(24.0).padding(18.0).child(
            div()
                .flex()
                .flex_col()
                .gap(px(12.0))
                .child(heading(&theme, "Pickers", "Wheel, date, time and calendar"))
                .child(
                    row(12.0).items_start().child(self.picker.clone()).child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(8.0))
                            .child(self.date.clone())
                            .child(self.time.clone()),
                    ),
                )
                .child(self.calendar.clone()),
        );

        let glass_spec_card = Glass::new(&theme)
            .radius(22.0)
            .padding(14.0)
            .blur(14.0)
            .bezel(1.15)
            .thickness(1.3)
            .zoom(1.04)
            .rim_saturation(1.25)
            .min_width(if wide { 340.0 } else { 300.0 })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(
                        div()
                            .text_size(px(13.0))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(hsla(theme.foreground))
                            .child("Glass"),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(hsla(theme.muted))
                            .child("blur 14 · bezel 1.15 · thickness 1.3 · zoom 1.04 · rim 1.25"),
                    ),
            )
            .render();

        let metrics_card = GlassPanel::card(&theme).radius(22.0).padding(16.0).child(
            div()
                .flex()
                .flex_col()
                .gap(px(12.0))
                .child(heading(&theme, "Metrics", "Progress and activity"))
                .child(
                    row(18.0)
                        .child(GlassProgressRing::new(0.68).size(64.0).render(&theme))
                        .child(self.spinner.clone())
                        .child(GlassBadge::new("LIVE").color(theme.on).render(&theme))
                        .child(GlassPageIndicator::new(4, 1).render(&theme)),
                )
                .child(
                    GlassProgressBar::new(0.68)
                        .width(300.0)
                        .label("Frost / tint / rim")
                        .render(&theme),
                ),
        );

        let left_column = div()
            .flex_1()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .child(controls_card.render())
            .child(selection_card.render());
        let mut right_column = div()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .child(overlays_card.render())
            .child(glass_spec_card)
            .child(metrics_card.render())
            .child(pickers_card.render());
        if wide {
            right_column = right_column.w(px(380.0));
        } else {
            right_column = right_column.w_full();
        }
        let columns = if wide {
            div().flex().items_start().gap(px(16.0))
        } else {
            div().flex().flex_col().gap(px(16.0))
        }
        .child(left_column)
        .child(right_column);
        let content = div().flex().flex_col().gap(px(16.0)).child(columns);

        let bottom = if wide {
            div()
                .flex()
                .items_end()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(12.0))
                        .child(back)
                        .child(toolbar),
                )
                .child(self.dock.clone())
        } else {
            div()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(8.0))
                .child(self.dock.clone())
        };

        let dialog = GlassDialog::new("Delete “Aurora”?", "This action cannot be undone.")
            .open(self.dialog_open)
            .actions(["Cancel", "Delete"])
            .destructive(1)
            .on_action({
                let entity = entity.clone();
                move |index, _, cx| {
                    entity.update(cx, |this, cx| {
                        this.dialog_open = false;
                        this.status = if index == 1 {
                            "Deleted".into()
                        } else {
                            "Cancelled".into()
                        };
                        cx.notify();
                    });
                }
            })
            .on_dismiss({
                let entity = entity.clone();
                move |_, cx| {
                    entity.update(cx, |this, cx| {
                        this.dialog_open = false;
                        cx.notify();
                    });
                }
            })
            .render(&theme);

        let mut root = div()
            .size_full()
            .relative()
            .flex()
            .p(px(page_padding))
            .gap(px(page_gap))
            .bg(linear_gradient(
                160.0,
                linear_color_stop(hsla(theme.wallpaper_top), 0.0),
                linear_color_stop(hsla(theme.wallpaper_bottom), 1.0),
            ));

        // Wallpaper blobs.
        root = root
            .child(
                div()
                    .absolute()
                    .left(px(-160.0))
                    .top(px(-120.0))
                    .size(px(620.0))
                    .rounded(px(310.0))
                    .bg(linear_gradient(
                        120.0,
                        linear_color_stop(hsla(theme.wallpaper_middle), 0.0),
                        linear_color_stop(hsla(theme.wallpaper_blob), 1.0),
                    )),
            )
            .child(
                div()
                    .absolute()
                    .right(px(-180.0))
                    .bottom(px(-160.0))
                    .size(px(680.0))
                    .rounded(px(340.0))
                    .bg(linear_gradient(
                        300.0,
                        linear_color_stop(hsla(theme.wallpaper_blob), 0.0),
                        linear_color_stop(hsla(theme.wallpaper_middle), 1.0),
                    )),
            );

        root = root
            .font(Font {
                family: "Inter".into(),
                fallbacks: Some(FontFallbacks::from_fonts(vec![
                    "Noto Sans Symbols 2".to_string(),
                ])),
                ..Default::default()
            })
            .when(wide, |this| {
                this.child(div().w(px(214.0)).h_full().child(sidebar))
            })
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .flex()
                    .flex_col()
                    .gap(px(12.0))
                    .child(navbar)
                    .child(
                        div()
                            .id("aurora-scroll")
                            .flex_1()
                            .overflow_y_scroll()
                            .pr(px(4.0))
                            .child(content),
                    )
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(self.tabs.clone()),
                    )
                    .child(bottom),
            )
            .when(wide, |this| {
                this.child(
                    div()
                        .absolute()
                        .left(px(0.0))
                        .right(px(0.0))
                        .bottom(px(118.0))
                        .flex()
                        .justify_center()
                        .child(
                            GlassToast::new("Spring settle complete")
                                .open(self.toast_open)
                                .render(&theme),
                        ),
                )
            })
            .child(dialog)
            .when(self.sheet_open, |this| this.child(self.sheet.clone()));

        let _ = entity;
        root
    }
}

pub fn run() -> anyhow::Result<()> {
    #[cfg(target_family = "wasm")]
    let app = gpui_platform::single_threaded_web();
    #[cfg(not(target_family = "wasm"))]
    let app = gpui_platform::application();

    app.run(|cx: &mut App| {
        // The browser text system has no system fonts. Load the demo typeface
        // explicitly; native uses the same font for identical metrics.
        cx.text_system()
            .add_fonts(vec![
                Cow::Borrowed(include_bytes!("../assets/fonts/Inter-Regular.ttf").as_slice()),
                Cow::Borrowed(include_bytes!("../assets/fonts/Inter-SemiBold.ttf").as_slice()),
                Cow::Borrowed(
                    include_bytes!("../assets/fonts/NotoSansSymbols2-Regular.ttf").as_slice(),
                ),
            ])
            .expect("load demo fonts");
        cx.set_global(GlassThemeGlobal(Theme::dark()));
        if reference::is_reference_screen() {
            let bounds = Bounds::centered(None, size(px(430.0), px(775.0)), cx);
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    ..Default::default()
                },
                |_, cx| cx.new(reference::ReferenceSettings::new),
            )
            .detach_and_log_err(cx);
        } else {
            let bounds = Bounds::centered(None, size(px(1320.0), px(900.0)), cx);
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    ..Default::default()
                },
                |_, cx| cx.new(Demo::new),
            )
            .detach_and_log_err(cx);
        }
        #[cfg(not(target_family = "wasm"))]
        cx.activate(true);
    });
    Ok(())
}
