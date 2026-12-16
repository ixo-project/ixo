use iced::widget::scrollable::{self, Direction, Rail, Scrollbar, Scroller};
use iced::widget::{button, container, image};
use iced::{Background, Border, Color, Element, Length};

use crate::ui::app::{is_internal_page, Message, IxoApp, ACCENT_SOFT};
use crate::ui::icons;
use crate::ui::loading::LoadingSpinner;

#[derive(Clone, Copy)]
pub(super) struct UiPalette {
    pub chrome: Color,
    pub slate: Color,
    pub page_bg: Color,
    pub surface: Color,
    pub surface_hover: Color,
    pub card: Color,
    pub card_hover: Color,
    pub menu: Color,
    pub input_bg: Color,
    pub pill_bg: Color,
    pub border: Color,
    pub border_strong: Color,
    pub divider: Color,
    pub text: Color,
    pub text_muted: Color,
    pub hover_overlay: Color,
    pub is_light: bool,
}

impl UiPalette {
    pub(super) const fn dark() -> Self {
        Self {
            chrome: Color::from_rgb(0.043, 0.051, 0.071),         // #0b0d12
            slate: Color::from_rgb(0.0745, 0.0902, 0.1333),       // #131722
            page_bg: Color::from_rgb(0.051, 0.063, 0.086),        // #0d1016
            surface: Color::from_rgb(0.075, 0.086, 0.122),        // #13161f
            surface_hover: Color::from_rgb(0.106, 0.125, 0.176),  // #1b202d
            card: Color::from_rgb(0.094, 0.110, 0.157),           // #181c28
            card_hover: Color::from_rgb(0.118, 0.137, 0.196),     // #1e2332
            menu: Color::from_rgb(0.078, 0.090, 0.130),           // #141721
            input_bg: Color::from_rgb(0.059, 0.067, 0.090),       // #0f1117
            pill_bg: Color::from_rgb(0.133, 0.149, 0.204),        // #222634
            border: Color::from_rgb(0.157, 0.176, 0.231),         // #282d3b
            border_strong: Color::from_rgb(0.220, 0.247, 0.322),  // #383f52
            divider: Color::from_rgb(0.106, 0.122, 0.165),        // #1b1f2a
            text: Color::from_rgb(0.957, 0.961, 0.969),           // #f4f5f7
            text_muted: Color::from_rgb(0.631, 0.631, 0.667),     // #a1a1aa
            hover_overlay: Color::from_rgba(1.0, 1.0, 1.0, 0.05),
            is_light: false,
        }
    }

    pub(super) const fn light() -> Self {
        Self {
            chrome: Color::from_rgb(0.945, 0.953, 0.969),         // #f1f3f7
            slate: Color::from_rgb(0.902, 0.918, 0.949),          // #e6eaf2
            page_bg: Color::from_rgb(0.973, 0.976, 0.988),        // #f8f9fc
            surface: Color::from_rgb(1.0, 1.0, 1.0),              // #ffffff
            surface_hover: Color::from_rgb(0.933, 0.945, 0.965),  // #eef1f6
            card: Color::from_rgb(1.0, 1.0, 1.0),                 // #ffffff
            card_hover: Color::from_rgb(0.945, 0.957, 0.976),     // #f1f4f9
            menu: Color::from_rgb(1.0, 1.0, 1.0),                 // #ffffff
            input_bg: Color::from_rgb(0.953, 0.961, 0.980),       // #f3f5fa
            pill_bg: Color::from_rgb(0.898, 0.914, 0.949),        // #e5e9f2
            border: Color::from_rgb(0.847, 0.871, 0.910),         // #d8dee8
            border_strong: Color::from_rgb(0.761, 0.796, 0.851),  // #c2cbd9
            divider: Color::from_rgb(0.886, 0.906, 0.941),        // #e2e7f0
            text: Color::from_rgb(0.059, 0.090, 0.165),           // #0f172a
            text_muted: Color::from_rgb(0.278, 0.333, 0.412),     // #475569
            hover_overlay: Color::from_rgba(0.059, 0.090, 0.165, 0.06),
            is_light: true,
        }
    }
}

impl IxoApp {
    pub(super) fn is_light_theme(&self) -> bool {
        if let Some(ov) = self
            .tabs
            .active_workspace()
            .and_then(|w| w.theme_override.as_deref())
        {
            return ov.eq_ignore_ascii_case("light");
        }
        self.config.appearance.theme.eq_ignore_ascii_case("light")
    }

    pub(super) fn palette(&self) -> UiPalette {
        if self.is_light_theme() {
            UiPalette::light()
        } else {
            UiPalette::dark()
        }
    }

    pub(super) fn slim_scrollbar_dir() -> Direction {
        Direction::Vertical(
            Scrollbar::new()
                .width(5)
                .scroller_width(5)
                .margin(2),
        )
    }

    pub(super) fn slim_scrollbar_style(
        is_light: bool,
    ) -> impl Fn(&iced::Theme, scrollable::Status) -> scrollable::Style {
        move |_, status| {
            let hovered = matches!(
                status,
                scrollable::Status::Hovered {
                    is_vertical_scrollbar_hovered: true,
                    ..
                } | scrollable::Status::Dragged {
                    is_vertical_scrollbar_dragged: true,
                    ..
                }
            );
            let scroller_color = match (is_light, hovered) {
                (false, false) => Color::from_rgba(0.64, 0.72, 0.84, 0.28),
                (false, true) => Color::from_rgba(0.75, 0.83, 0.94, 0.54),
                (true, false) => Color::from_rgba(0.28, 0.34, 0.44, 0.28),
                (true, true) => Color::from_rgba(0.20, 0.25, 0.35, 0.54),
            };
            let rail = Rail {
                background: None,
                border: Border::default(),
                scroller: Scroller {
                    background: Background::Color(scroller_color),
                    border: Border {
                        radius: 999.0.into(),
                        ..Border::default()
                    },
                },
            };
            scrollable::Style {
                container: container::Style::default(),
                vertical_rail: rail,
                horizontal_rail: rail,
                gap: None,
                auto_scroll: scrollable::AutoScroll {
                    background: Background::Color(Color::from_rgba(0.1, 0.12, 0.16, 0.9)),
                    border: Border::default(),
                    shadow: iced::Shadow::default(),
                    icon: scroller_color,
                },
            }
        }
    }

    pub(super) fn ui_accent(&self) -> Color {
        if let Some(ws) = self.tabs.active_workspace() {
            if !ws.color_hex.trim().is_empty() {
                return icons::parse_hex_color(&ws.color_hex);
            }
        }
        icons::parse_hex_color(&self.config.appearance.accent_color)
    }

    pub(super) fn ui_accent_soft(&self) -> Color {
        let c = self.ui_accent();
        Color::from_rgba(c.r, c.g, c.b, 0.16)
    }

    pub(super) fn themed_toggler_style(
        accent: Color,
        is_light: bool,
    ) -> impl Fn(&iced::Theme, iced::widget::toggler::Status) -> iced::widget::toggler::Style {
        move |_, status| match status {
            iced::widget::toggler::Status::Active { is_toggled }
            | iced::widget::toggler::Status::Hovered { is_toggled } => {
                let hovered = matches!(status, iced::widget::toggler::Status::Hovered { .. });
                let on_bg = if hovered {
                    Color::from_rgb(
                        (accent.r + 0.08).min(1.0),
                        (accent.g + 0.08).min(1.0),
                        (accent.b + 0.08).min(1.0),
                    )
                } else {
                    accent
                };
                let off_bg = match (is_light, hovered) {
                    (true, true) => Color::from_rgb8(0xcb, 0xd5, 0xe1),
                    (true, false) => Color::from_rgb8(0xd5, 0xdc, 0xe6),
                    (false, true) => Color::from_rgb8(0x2a, 0x2f, 0x3d),
                    (false, false) => Color::from_rgb8(0x1f, 0x23, 0x2f),
                };
                let off_border = if is_light {
                    Color::from_rgb8(0xb4, 0xc0, 0xd0)
                } else {
                    Color::from_rgb8(0x36, 0x3c, 0x4e)
                };
                let off_knob = if is_light {
                    Color::WHITE
                } else {
                    Color::from_rgb8(0x8c, 0x92, 0xa4)
                };
                iced::widget::toggler::Style {
                    background: Background::Color(if is_toggled { on_bg } else { off_bg }),
                    background_border_width: 1.0,
                    background_border_color: if is_toggled { on_bg } else { off_border },
                    foreground: Background::Color(if is_toggled { Color::WHITE } else { off_knob }),
                    foreground_border_width: 0.0,
                    foreground_border_color: Color::TRANSPARENT,
                    text_color: None,
                    border_radius: None,
                    padding_ratio: 0.12,
                }
            }
            iced::widget::toggler::Status::Disabled { .. } => iced::widget::toggler::Style {
                background: Background::Color(if is_light {
                    Color::from_rgb8(0xe2, 0xe8, 0xf0)
                } else {
                    Color::from_rgb8(0x18, 0x1b, 0x24)
                }),
                background_border_width: 1.0,
                background_border_color: if is_light {
                    Color::from_rgb8(0xcb, 0xd5, 0xe1)
                } else {
                    Color::from_rgb8(0x24, 0x28, 0x34)
                },
                foreground: Background::Color(if is_light {
                    Color::from_rgb8(0x94, 0xa3, 0xb8)
                } else {
                    Color::from_rgb8(0x52, 0x56, 0x66)
                }),
                foreground_border_width: 0.0,
                foreground_border_color: Color::TRANSPARENT,
                text_color: None,
                border_radius: None,
                padding_ratio: 0.12,
            },
        }
    }

    pub(super) fn themed_checkbox_style(
        accent: Color,
        is_light: bool,
    ) -> impl Fn(&iced::Theme, iced::widget::checkbox::Status) -> iced::widget::checkbox::Style {
        let p = if is_light {
            UiPalette::light()
        } else {
            UiPalette::dark()
        };
        move |_, status| match status {
            iced::widget::checkbox::Status::Active { is_checked }
            | iced::widget::checkbox::Status::Hovered { is_checked } => {
                let hovered = matches!(status, iced::widget::checkbox::Status::Hovered { .. });
                iced::widget::checkbox::Style {
                    background: Background::Color(if is_checked {
                        accent
                    } else if hovered {
                        p.surface_hover
                    } else {
                        p.input_bg
                    }),
                    icon_color: if is_light { Color::WHITE } else { Color::BLACK },
                    border: Border {
                        color: if is_checked || hovered {
                            accent
                        } else {
                            p.border_strong
                        },
                        width: 1.4,
                        radius: 4.5.into(),
                    },
                    text_color: Some(p.text),
                }
            }
            iced::widget::checkbox::Status::Disabled { is_checked } => {
                iced::widget::checkbox::Style {
                    background: Background::Color(if is_checked {
                        p.border_strong
                    } else {
                        p.surface
                    }),
                    icon_color: p.text_muted,
                    border: Border {
                        color: p.border,
                        width: 1.2,
                        radius: 4.5.into(),
                    },
                    text_color: Some(p.text_muted),
                }
            }
        }
    }

    pub(super) fn themed_radio_style(
        accent: Color,
        is_light: bool,
    ) -> impl Fn(&iced::Theme, iced::widget::radio::Status) -> iced::widget::radio::Style {
        let p = if is_light {
            UiPalette::light()
        } else {
            UiPalette::dark()
        };
        move |_, status| match status {
            iced::widget::radio::Status::Active { is_selected }
            | iced::widget::radio::Status::Hovered { is_selected } => {
                let hovered = matches!(status, iced::widget::radio::Status::Hovered { .. });
                iced::widget::radio::Style {
                    background: Background::Color(if hovered { p.surface_hover } else { p.input_bg }),
                    dot_color: accent,
                    border_width: if is_selected { 1.6 } else { 1.4 },
                    border_color: if is_selected || hovered {
                        accent
                    } else {
                        p.border_strong
                    },
                    text_color: Some(p.text),
                }
            }
        }
    }

    pub(super) fn themed_accent_btn_style(
        base: Color,
        status: button::Status,
        radius: f32,
    ) -> button::Style {
        let hover = Color::from_rgb(
            (base.r + 0.10).min(1.0),
            (base.g + 0.10).min(1.0),
            (base.b + 0.08).min(1.0),
        );
        let pressed = Color::from_rgb(
            (base.r * 0.85).max(0.0),
            (base.g * 0.85).max(0.0),
            (base.b * 0.85).max(0.0),
        );
        let (bg, border_color, border_w) = match status {
            button::Status::Hovered => (hover, Color::from_rgba(1.0, 1.0, 1.0, 0.45), 1.0),
            button::Status::Pressed => (pressed, Color::from_rgba(0.0, 0.0, 0.0, 0.35), 1.0),
            _ => (base, Color::TRANSPARENT, 0.0),
        };
        button::Style {
            background: Some(Background::Color(bg)),
            border: Border {
                color: border_color,
                width: border_w,
                radius: radius.into(),
            },
            ..button::Style::default()
        }
    }

    pub(super) fn svg_btn<'a>(
        handle: image::Handle,
        size: f32,
        msg: Message,
        enabled: bool,
    ) -> Element<'a, Message> {
        let icon_sz = (size / 2.0).round() * 2.0; // Always even integer for exact pixel alignment
        let icon = image(handle)
            .width(Length::Fixed(icon_sz))
            .height(Length::Fixed(icon_sz));
        let mut b = button(
            container(icon)
                .width(Length::Fill)
                .height(Length::Fill)
                .center_x(Length::Fill)
                .center_y(Length::Fill),
        )
        .padding(0)
        .width(Length::Fixed(30.0))
        .height(Length::Fixed(28.0))
        .style(move |_theme, status| {
            let bg = match status {
                button::Status::Hovered if enabled => Some(Background::Color(ACCENT_SOFT)),
                _ => None,
            };
            button::Style {
                background: bg,
                border: Border {
                    radius: 8.0.into(),
                    ..Border::default()
                },
                ..button::Style::default()
            }
        });
        if enabled {
            b = b.on_press(msg);
        }
        b.into()
    }

    pub(super) fn tab_visual<'a>(&self, url: &str, is_loading: bool, size: f32) -> Element<'a, Message> {
        if is_loading && !is_internal_page(url) {
            return LoadingSpinner::view(size);
        }
        if is_internal_page(url) {
            let icon_opt = match url {
                "ixo://downloads" => Some(self.icons.download.clone()),
                "ixo://settings" => Some(self.icons.settings.clone()),
                "ixo://history" => Some(self.icons.history.clone()),
                "ixo://bookmarks" => Some(self.icons.star.clone()),
                "ixo://passwords" => Some(self.icons.key.clone()),
                _ => None,
            };
            if let Some(h) = icon_opt {
                return image(h).width(size).height(size).into();
            }
            return image(self.logo_tab_handle.clone())
                .width(size)
                .height(size)
                .into();
        }
        if let Some(handle) = self.favicons.get_cached_handle(url) {
            return image(handle)
                .width(size)
                .height(size)
                .into();
        }
        image(self.icons.globe.clone())
            .width(Length::Fixed(size))
            .height(Length::Fixed(size))
            .into()
    }

    pub(super) fn engine_visual<'a>(&self, template: &str, size: f32) -> Element<'a, Message> {
        let lower = template.to_lowercase();
        let cached = if lower.contains("google.") {
            Some(self.icons.eng_google.clone())
        } else if lower.contains("duckduckgo.") {
            Some(self.icons.eng_ddg.clone())
        } else if lower.contains("bing.") {
            Some(self.icons.eng_bing.clone())
        } else if lower.contains("brave.") {
            Some(self.icons.eng_brave.clone())
        } else if lower.contains("perplexity.") {
            Some(self.icons.eng_perplexity.clone())
        } else if lower.contains("wikipedia.") {
            Some(self.icons.eng_wikipedia.clone())
        } else {
            None
        };
        if let Some(h) = cached {
            return image(h)
                .width(Length::Fixed(size))
                .height(Length::Fixed(size))
                .into();
        }
        if let Some(h) = self.favicons.get_cached_handle(template) {
            return image(h).width(size).height(size).into();
        }
        image(self.icons.search.clone())
            .width(Length::Fixed(size))
            .height(Length::Fixed(size))
            .into()
    }

}
