use std::f32::consts::PI;

use iced::mouse;
use iced::widget::canvas::{self, Frame, Geometry, Path, Stroke};
use iced::widget::{
    button, column, container, image, mouse_area, row, scrollable, stack, text, toggler, Space,
};
use iced::{Alignment, Border, Color, Element, Length, Point, Rectangle, Renderer, Shadow, Theme, Vector};

use crate::config::{SidebarMode, TabLayout};
use crate::ui::app::{Message, IxoApp};
use crate::ui::icons;
use crate::ui::settings_view::subtle_btn_style;
use crate::ui::theme::UiPalette;

/// Ambient aurora gradient backdrop drawn behind the onboarding card.
struct OnboardingBackdrop {
    t: f32,
    accent: Color,
    is_light: bool,
}

impl<M> canvas::Program<M> for OnboardingBackdrop {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let w = bounds.width.max(1.0);
        let h = bounds.height.max(1.0);

        // Soft drifting primary accent aurora (top-left to center)
        let ax = w * (0.28 + 0.08 * (self.t * 0.42).sin());
        let ay = h * (0.26 + 0.07 * (self.t * 0.35).cos());
        let a_base = if self.is_light { 0.065 } else { 0.105 };
        for i in 0..4 {
            let scale = 1.0 + (i as f32) * 0.42;
            let alpha = a_base * (1.0 - (i as f32) * 0.22);
            let orb = Path::circle(Point::new(ax, ay), 130.0 * scale);
            frame.fill(
                &orb,
                Color {
                    a: alpha,
                    ..self.accent
                },
            );
        }

        // Cool secondary aurora (bottom-right counter-drift)
        let bx = w * (0.74 + 0.07 * (self.t * 0.31 + 1.4).cos());
        let by = h * (0.74 + 0.06 * (self.t * 0.38 + 0.9).sin());
        let cool = Color::from_rgb(0.38, 0.42, 0.95);
        let b_base = if self.is_light { 0.05 } else { 0.085 };
        for i in 0..4 {
            let scale = 1.0 + (i as f32) * 0.45;
            let alpha = b_base * (1.0 - (i as f32) * 0.22);
            let orb = Path::circle(Point::new(bx, by), 120.0 * scale);
            frame.fill(&orb, Color { a: alpha, ..cool });
        }

        // Subtle warm center-top sheen
        let cx = w * 0.5;
        let cy = h * (0.48 + 0.03 * (self.t * 0.5).sin());
        let halo_alpha = if self.is_light { 0.03 } else { 0.045 };
        frame.fill(
            &Path::circle(Point::new(cx, cy), w.min(h) * 0.34),
            Color {
                a: halo_alpha,
                ..self.accent
            },
        );

        vec![frame.into_geometry()]
    }
}

/// Pulsing concentric halo drawn behind the brand emblem on Step 1.
struct LogoHalo {
    t: f32,
    accent: Color,
}

impl<M> canvas::Program<M> for LogoHalo {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let center = Point::new(bounds.width * 0.5, bounds.height * 0.5);
        let pulse = 0.5 + 0.5 * (self.t * 2.1).sin();
        let breathe = 0.5 + 0.5 * (self.t * 1.4 + 1.0).cos();

        // Soft glowing core behind logo
        frame.fill(
            &Path::circle(center, 34.0 + pulse * 8.0),
            Color {
                a: 0.16 + 0.08 * pulse,
                ..self.accent
            },
        );
        frame.fill(
            &Path::circle(center, 46.0 + breathe * 6.0),
            Color {
                a: 0.07 + 0.04 * breathe,
                ..self.accent
            },
        );

        // Two crisp breathing accent rings
        let r1 = 39.0 + pulse * 5.0;
        frame.stroke(
            &Path::circle(center, r1),
            Stroke::default()
                .with_width(1.3)
                .with_color(Color {
                    a: 0.32 - 0.14 * pulse,
                    ..self.accent
                }),
        );

        let arc_start = (self.t * 0.85) % (2.0 * PI);
        let arc = Path::new(|b| {
            b.arc(canvas::path::Arc {
                center,
                radius: 49.0,
                start_angle: iced::Radians(arc_start),
                end_angle: iced::Radians(arc_start + PI * 0.85),
            });
        });
        frame.stroke(
            &arc,
            Stroke::default()
                .with_width(1.6)
                .with_line_cap(canvas::LineCap::Round)
                .with_color(Color {
                    a: 0.55,
                    ..self.accent
                }),
        );

        vec![frame.into_geometry()]
    }
}

/// One-shot 480ms reveal overlay played once when entering the browser from onboarding.
/// Automatically unmounts (`onboarding_launch_anim = None`) so it uses 0 resources afterward.
struct LaunchRevealOverlay {
    progress: f32,
    chrome_bg: Color,
    accent: Color,
}

impl<M> canvas::Program<M> for LaunchRevealOverlay {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let t = self.progress.clamp(0.0, 1.0);
        let ease = 1.0 - (1.0 - t).powi(3);
        let cx = bounds.width * 0.5;
        let cy = bounds.height * 0.5;
        let diag = (bounds.width * bounds.width + bounds.height * bounds.height).sqrt();
        let center = Point::new(cx, cy);

        // Smooth dissolving veil over the browser UI as it enters
        let veil_alpha = (1.0 - ease).powf(1.35);
        if veil_alpha > 0.005 {
            frame.fill_rectangle(
                Point::ORIGIN,
                bounds.size(),
                Color {
                    a: veil_alpha,
                    ..self.chrome_bg
                },
            );
        }

        // Soft expanding accent glow bloom
        let glow_alpha = (1.0 - ease) * 0.22;
        if glow_alpha > 0.005 {
            let glow_r = 64.0 + ease * diag * 0.42;
            frame.fill(
                &Path::circle(center, glow_r),
                Color {
                    a: glow_alpha,
                    ..self.accent
                },
            );
        }

        // Primary & trailing expanding accent shockwave rings
        let ring_alpha = (1.0 - ease) * 0.78;
        if ring_alpha > 0.01 {
            let r1 = 36.0 + ease * diag * 0.62;
            frame.stroke(
                &Path::circle(center, r1),
                Stroke::default()
                    .with_width((2.6 * (1.0 - t * 0.55)).max(0.8))
                    .with_color(Color {
                        a: ring_alpha,
                        ..self.accent
                    }),
            );

            let r2 = (16.0 + ease * diag * 0.46).max(1.0);
            frame.stroke(
                &Path::circle(center, r2),
                Stroke::default()
                    .with_width(1.2)
                    .with_color(Color {
                        a: ring_alpha * 0.45,
                        ..self.accent
                    }),
            );
        }

        vec![frame.into_geometry()]
    }
}

impl IxoApp {
    pub(super) fn view_onboarding_launch_overlay(&self) -> Option<Element<'_, Message>> {
        let start = self.onboarding_launch_anim?;
        let progress = (start.elapsed().as_secs_f32() / 0.48).clamp(0.0, 1.0);
        if progress >= 1.0 {
            return None;
        }
        let p = self.palette();
        let accent = icons::parse_hex_color(&self.config.appearance.accent_color);
        Some(
            iced::widget::canvas(LaunchRevealOverlay {
                progress,
                chrome_bg: p.chrome,
                accent,
            })
            .width(Length::Fill)
            .height(Length::Fill)
            .into(),
        )
    }

    pub(super) fn view_onboarding(&self) -> Element<'_, Message> {
        let p = self.palette();
        let accent = icons::parse_hex_color(&self.config.appearance.accent_color);
        let t = self.onboarding_started_at.elapsed().as_secs_f32();
        let anim_raw = (self.onboarding_anim_at.elapsed().as_secs_f32() / 0.28).clamp(0.0, 1.0);
        let ease = 1.0 - (1.0 - anim_raw).powi(3);
        let step_slide_y = 18.0 * (1.0 - ease);

        let win_btn_hover = Color {
            a: if p.is_light { 0.08 } else { 0.12 },
            ..p.text
        };

        let title_bar = container(
            row![
                mouse_area(
                    row![
                        image(self.logo_tab_handle.clone()).width(18).height(18),
                        text("Ixo Setup").size(12).color(p.text_muted),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center)
                    .padding([0, 12]),
                )
                .on_press(Message::DragWindow),
                Space::new().width(Length::Fill),
                button(image(self.icons.minimize.clone()).width(14).height(14))
                    .on_press(Message::MinimizeWindow)
                    .padding([6, 10])
                    .style(move |_t, status| button::Style {
                        background: matches!(status, button::Status::Hovered)
                            .then_some(win_btn_hover.into()),
                        border: Border::default(),
                        ..Default::default()
                    }),
                button(image(self.icons.maximize.clone()).width(12).height(12))
                    .on_press(Message::ToggleMaximizeWindow)
                    .padding([6, 10])
                    .style(move |_t, status| button::Style {
                        background: matches!(status, button::Status::Hovered)
                            .then_some(win_btn_hover.into()),
                        border: Border::default(),
                        ..Default::default()
                    }),
                button(image(self.icons.close.clone()).width(13).height(13))
                    .on_press(Message::CloseWindow)
                    .padding([6, 10])
                    .style(|_t, status| button::Style {
                        background: matches!(status, button::Status::Hovered)
                            .then_some(Color::from_rgba(0.92, 0.24, 0.24, 0.24).into()),
                        border: Border::default(),
                        ..Default::default()
                    }),
            ]
            .align_y(Alignment::Center)
            .height(Length::Fixed(38.0)),
        )
        .width(Length::Fill);

        // Progress segments + step badge + skip
        let step_dots = row((0u8..4).map(|idx| {
            let active = idx == self.onboarding_step;
            let done = idx < self.onboarding_step;
            let dot_w = if active { 46.0 } else { 26.0 };
            let dot_color = if active {
                accent
            } else if done {
                Color {
                    a: 0.45,
                    ..accent
                }
            } else {
                p.divider
            };
            container(Space::new().width(Length::Fill))
                .width(Length::Fixed(dot_w))
                .height(Length::Fixed(4.0))
                .style(move |_t| container::Style {
                    background: Some(dot_color.into()),
                    border: Border::default().rounded(2.0),
                    ..Default::default()
                })
                .into()
        }))
        .spacing(8)
        .align_y(Alignment::Center);

        let top_bar_right: Element<'_, Message> = if self.onboarding_step < 3 {
            button(text("Skip").size(12).color(p.text_muted))
                .on_press(Message::OnboardingSkip)
                .padding([5, 13])
                .style(subtle_btn_style(p, 99.0))
                .into()
        } else {
            Space::new().width(Length::Fixed(52.0)).into()
        };

        let header_row = row![
            step_dots,
            Space::new().width(Length::Fixed(10.0)),
            text(format!("Step {} of 4", self.onboarding_step + 1))
                .size(12)
                .color(p.text_muted),
            Space::new().width(Length::Fill),
            top_bar_right,
        ]
        .align_y(Alignment::Center);

        let body: Element<'_, Message> = match self.onboarding_step {
            0 => self.view_onboarding_welcome(p, accent, t),
            1 => self.view_onboarding_workspace(p, accent),
            2 => self.view_onboarding_search_perf(p, accent),
            _ => self.view_onboarding_finish(p, accent),
        };

        let body_animated = column![
            Space::new().height(Length::Fixed(step_slide_y)),
            body,
        ]
        .width(Length::Fill);

        let back_btn: Element<'_, Message> = if self.onboarding_step > 0 {
            button(
                row![
                    image(self.icons.back_muted.clone()).width(14).height(14),
                    text("Back").size(13),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .on_press(Message::OnboardingBack)
            .padding([9, 16])
            .style(subtle_btn_style(p, 9.0))
            .into()
        } else {
            Space::new().width(Length::Fixed(1.0)).into()
        };

        let next_label = if self.onboarding_step < 3 {
            "Continue"
        } else {
            "Start Browsing"
        };
        let next_msg = if self.onboarding_step < 3 {
            Message::OnboardingNext
        } else {
            Message::OnboardingFinish
        };
        let primary_ink = Color::from_rgb(0.035, 0.035, 0.043);
        let next_btn = button(
            row![
                text(next_label).size(13).color(primary_ink),
                image(self.icons.fwd_dark.clone()).width(14).height(14),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .on_press(next_msg)
        .padding([10, 22])
        .style(move |_t, status| Self::themed_accent_btn_style(accent, status, 9.0));

        let footer_row = row![back_btn, Space::new().width(Length::Fill), next_btn]
            .align_y(Alignment::Center);

        let card_bg = Color {
            a: if p.is_light { 0.92 } else { 0.88 },
            ..p.surface
        };
        let card = container(
            column![
                header_row,
                Space::new().height(Length::Fixed(22.0)),
                crate::ui::viewport::boost_scrollable(
                    scrollable(body_animated)
                        .height(Length::Shrink)
                        .direction(Self::slim_scrollbar_dir())
                        .style(Self::slim_scrollbar_style(p.is_light)),
                ),
                Space::new().height(Length::Fixed(24.0)),
                footer_row,
            ]
            .width(Length::Fill),
        )
        .width(Length::Fill)
        .max_width(920.0)
        .padding([24, 30])
        .style(move |_t| container::Style {
            background: Some(card_bg.into()),
            border: Border {
                color: p.border,
                width: 1.0,
                radius: 18.0.into(),
            },
            shadow: Shadow {
                color: Color::from_rgba(0.0, 0.0, 0.0, if p.is_light { 0.12 } else { 0.45 }),
                offset: Vector::new(0.0, 14.0),
                blur_radius: 32.0,
            },
            ..Default::default()
        });

        let fg = column![
            title_bar,
            container(card)
                .width(Length::Fill)
                .height(Length::Fill)
                .center_x(Length::Fill)
                .center_y(Length::Fill)
                .padding([12, 28]),
        ]
        .width(Length::Fill)
        .height(Length::Fill);

        let backdrop = iced::widget::canvas(OnboardingBackdrop {
            t,
            accent,
            is_light: p.is_light,
        })
        .width(Length::Fill)
        .height(Length::Fill);

        container(stack![backdrop, fg])
            .width(Length::Fill)
            .height(Length::Fill)
            .style(move |_t| container::Style {
                background: Some(p.chrome.into()),
                ..Default::default()
            })
            .into()
    }

    fn view_onboarding_welcome(
        &self,
        p: UiPalette,
        accent: Color,
        t: f32,
    ) -> Element<'_, Message> {
        let feature_card = |icon: image::Handle, title: &str, desc: &str| {
            let title_s = title.to_string();
            let desc_s = desc.to_string();
            container(
                column![
                    container(image(icon).width(18).height(18))
                        .padding(9)
                        .style(move |_t| container::Style {
                            background: Some(Color { a: 0.16, ..accent }.into()),
                            border: Border {
                                color: Color { a: 0.35, ..accent },
                                width: 1.0,
                                radius: 9.0.into(),
                            },
                            ..Default::default()
                        }),
                    Space::new().height(Length::Fixed(12.0)),
                    text(title_s).size(14).color(p.text),
                    Space::new().height(Length::Fixed(5.0)),
                    text(desc_s).size(12).color(p.text_muted),
                ]
                .width(Length::Fill),
            )
            .width(Length::FillPortion(1))
            .height(Length::Fixed(152.0))
            .padding(16)
            .style(move |_t| container::Style {
                background: Some(p.card.into()),
                border: Border {
                    color: p.border,
                    width: 1.0,
                    radius: 12.0.into(),
                },
                ..Default::default()
            })
        };

        let logo_emblem = stack![
            iced::widget::canvas(LogoHalo { t, accent })
                .width(Length::Fixed(112.0))
                .height(Length::Fixed(112.0)),
            container(image(self.logo_start_handle.clone()).width(64).height(64))
                .width(Length::Fixed(112.0))
                .height(Length::Fixed(112.0))
                .center_x(112.0)
                .center_y(112.0),
        ];

        column![
            Space::new().height(Length::Fixed(4.0)),
            logo_emblem,
            Space::new().height(Length::Fixed(12.0)),
            text("Welcome to Ixo").size(30).color(p.text),
            Space::new().height(Length::Fixed(8.0)),
            text("Fast, private, native Rust browsing built for low RAM and high speed.")
                .size(14)
                .color(p.text_muted),
            Space::new().height(Length::Fixed(24.0)),
            row![
                feature_card(
                    self.icons.bolt_muted.clone(),
                    "Ultra-Lightweight",
                    "Auto-hibernating tabs and native Rust UI cut RAM usage drastically.",
                ),
                feature_card(
                    self.icons.shield.clone(),
                    "Built-in Shield",
                    "Native adblock-rust engine blocks trackers and heavy ads at zero cost.",
                ),
                feature_card(
                    self.icons.key.clone(),
                    "Encrypted Vault",
                    "AES-256-GCM credentials protected by OS Keyring & Argon2.",
                ),
            ]
            .spacing(14)
            .width(Length::Fill),
        ]
        .align_x(Alignment::Center)
        .width(Length::Fill)
        .into()
    }

    fn view_onboarding_workspace(&self, p: UiPalette, accent: Color) -> Element<'_, Message> {
        let cur_tab_layout = self.config.tabs.tab_layout;
        let cur_sb = self.config.general.sidebar_mode;
        let cur_appearance = self.config.appearance.website_color_scheme.as_str();
        let cur_accent = self.config.appearance.accent_color.as_str();

        let layout_card = |label: &str, sub: &str, tl: TabLayout, sb: SidebarMode| {
            let selected = cur_tab_layout == tl && cur_sb == sb;
            let l = label.to_string();
            let s = sub.to_string();
            button(
                column![
                    text(l).size(13).color(p.text),
                    Space::new().height(Length::Fixed(3.0)),
                    text(s).size(11).color(p.text_muted),
                ]
                .width(Length::Fill),
            )
            .on_press(Message::SettingSidebarLayout(tl, sb))
            .width(Length::FillPortion(1))
            .padding([11, 13])
            .style(move |_t, status| Self::onboarding_card_style(p, accent, selected, status, 10.0))
        };

        let theme_pill = |label: &str, key: &'static str| {
            let selected = cur_appearance.eq_ignore_ascii_case(key);
            let l = label.to_string();
            button(
                container(text(l).size(12).color(p.text))
                    .width(Length::Fill)
                    .center_x(Length::Fill),
            )
            .on_press(Message::SettingWebsiteAppearance(key.to_string()))
            .width(Length::FillPortion(1))
            .padding([9, 10])
            .style(move |_t, status| Self::onboarding_card_style(p, accent, selected, status, 9.0))
        };

        let swatches = [
            ("Ember", "#f97316"),
            ("Crimson", "#ef4444"),
            ("Cyan", "#06b6d4"),
            ("Emerald", "#10b981"),
            ("Violet", "#8b5cf6"),
        ];
        let accent_row = row(swatches.into_iter().map(|(name, hex)| {
            let c = icons::parse_hex_color(hex);
            let selected = cur_accent.eq_ignore_ascii_case(hex);
            let swatch_dot = container(Space::new().width(Length::Fixed(13.0)))
                .width(Length::Fixed(13.0))
                .height(Length::Fixed(13.0))
                .style(move |_t| container::Style {
                    background: Some(c.into()),
                    border: Border {
                        color: Color::from_rgba(1.0, 1.0, 1.0, if p.is_light { 0.85 } else { 0.72 }),
                        width: 1.5,
                        radius: 99.0.into(),
                    },
                    ..Default::default()
                });
            button(
                row![swatch_dot, text(name).size(12).color(p.text)]
                    .spacing(7)
                    .align_y(Alignment::Center),
            )
            .on_press(Message::SettingAccentColor(hex.to_string()))
            .padding([7, 11])
            .style(move |_t, status| Self::onboarding_card_style(p, c, selected, status, 99.0))
            .into()
        }))
        .spacing(8)
        .wrap();

        let controls = column![
            text("Browser Layout").size(12).color(p.text_muted),
            Space::new().height(Length::Fixed(6.0)),
            row![
                layout_card("Vertical", "Expanded sidebar", TabLayout::Vertical, SidebarMode::Expanded),
                layout_card("Horizontal", "Classic top tabs", TabLayout::Horizontal, SidebarMode::Compact),
            ]
            .spacing(10)
            .width(Length::Fill),
            Space::new().height(Length::Fixed(8.0)),
            row![
                layout_card("Compact Rail", "Slim icon rail", TabLayout::Vertical, SidebarMode::Compact),
                layout_card("Hidden (Zen)", "Full viewport", TabLayout::Vertical, SidebarMode::Hidden),
            ]
            .spacing(10)
            .width(Length::Fill),
            Space::new().height(Length::Fixed(16.0)),
            text("Theme").size(12).color(p.text_muted),
            Space::new().height(Length::Fixed(6.0)),
            row![
                theme_pill("System", "system"),
                theme_pill("Light", "light"),
                theme_pill("Dark", "dark"),
            ]
            .spacing(8)
            .width(Length::Fill),
            Space::new().height(Length::Fixed(16.0)),
            text("Accent Color").size(12).color(p.text_muted),
            Space::new().height(Length::Fixed(6.0)),
            accent_row,
        ]
        .width(Length::FillPortion(6));

        let preview = column![
            text("Live Preview").size(12).color(p.text_muted),
            Space::new().height(Length::Fixed(6.0)),
            self.view_onboarding_live_preview(p, accent, cur_tab_layout, cur_sb, cur_appearance),
        ]
        .width(Length::FillPortion(5));

        column![
            text("Choose Your Workspace").size(22).color(p.text),
            Space::new().height(Length::Fixed(4.0)),
            text("Pick a tab layout, theme, and accent color. Changes preview live.")
                .size(13)
                .color(p.text_muted),
            Space::new().height(Length::Fixed(18.0)),
            row![controls, preview].spacing(22).width(Length::Fill),
        ]
        .width(Length::Fill)
        .into()
    }

    fn view_onboarding_live_preview(
        &self,
        p: UiPalette,
        accent: Color,
        tab_layout: TabLayout,
        sidebar_mode: SidebarMode,
        appearance_key: &str,
    ) -> Element<'_, Message> {
        let mode_label = match (tab_layout, sidebar_mode) {
            (TabLayout::Horizontal, _) => "Horizontal Tabs",
            (_, SidebarMode::Expanded) => "Vertical Sidebar",
            (_, SidebarMode::Compact) => "Compact Icon Rail",
            (_, SidebarMode::Hidden | SidebarMode::Autohide) => "Hidden (Zen)",
        };
        let theme_label = match appearance_key {
            "light" => "Light",
            "dark" => "Dark",
            _ => "System",
        };

        let mini_tab_strip: Element<'_, Message> = if tab_layout == TabLayout::Horizontal {
            container(
                row![
                    container(
                        row![
                            container(Space::new().width(Length::Fixed(6.0)))
                                .width(Length::Fixed(6.0))
                                .height(Length::Fixed(6.0))
                                .style(move |_t| container::Style {
                                    background: Some(accent.into()),
                                    border: Border::default().rounded(99.0),
                                    ..Default::default()
                                }),
                            text("Startpage").size(10).color(p.text),
                        ]
                        .spacing(5)
                        .align_y(Alignment::Center),
                    )
                    .padding([4, 9])
                    .style(move |_t| container::Style {
                        background: Some(Color { a: 0.16, ..accent }.into()),
                        border: Border {
                            color: accent,
                            width: 1.0,
                            radius: 6.0.into(),
                        },
                        ..Default::default()
                    }),
                    container(text("Docs").size(10).color(p.text_muted))
                        .padding([4, 9])
                        .style(move |_t| container::Style {
                            background: Some(p.pill_bg.into()),
                            border: Border::default().rounded(6.0),
                            ..Default::default()
                        }),
                    container(text("GitHub").size(10).color(p.text_muted))
                        .padding([4, 9])
                        .style(move |_t| container::Style {
                            background: Some(p.pill_bg.into()),
                            border: Border::default().rounded(6.0),
                            ..Default::default()
                        }),
                ]
                .spacing(5)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([6, 10])
            .style(move |_t| container::Style {
                background: Some(p.slate.into()),
                border: Border {
                    color: p.divider,
                    width: 1.0,
                    ..Default::default()
                },
                ..Default::default()
            })
            .into()
        } else {
            Space::new().height(Length::Fixed(0.0)).into()
        };

        let mini_topbar = container(
            row![
                container(Space::new().width(Length::Fixed(7.0)))
                    .width(Length::Fixed(7.0))
                    .height(Length::Fixed(7.0))
                    .style(move |_t| container::Style {
                        background: Some(accent.into()),
                        border: Border::default().rounded(99.0),
                        ..Default::default()
                    }),
                container(text("ixo://newtab").size(10).color(p.text_muted))
                    .width(Length::Fill)
                    .padding([4, 9])
                    .style(move |_t| container::Style {
                        background: Some(p.input_bg.into()),
                        border: Border {
                            color: Color { a: 0.55, ..accent },
                            width: 1.0,
                            radius: 99.0.into(),
                        },
                        ..Default::default()
                    }),
                container(Space::new().width(Length::Fixed(14.0)))
                    .width(Length::Fixed(14.0))
                    .height(Length::Fixed(14.0))
                    .style(move |_t| container::Style {
                        background: Some(p.pill_bg.into()),
                        border: Border::default().rounded(4.0),
                        ..Default::default()
                    }),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding([7, 10])
        .style(move |_t| container::Style {
            background: Some(p.chrome.into()),
            border: Border {
                color: p.divider,
                width: 1.0,
                ..Default::default()
            },
            ..Default::default()
        });

        let mini_sidebar: Element<'_, Message> = if tab_layout == TabLayout::Horizontal {
            if matches!(sidebar_mode, SidebarMode::Compact | SidebarMode::Expanded) {
                container(
                    column![
                        container(Space::new().width(Length::Fixed(12.0)))
                            .width(Length::Fixed(12.0))
                            .height(Length::Fixed(12.0))
                            .style(move |_t| container::Style {
                                background: Some(p.pill_bg.into()),
                                border: Border::default().rounded(4.0),
                                ..Default::default()
                            }),
                        container(Space::new().width(Length::Fixed(12.0)))
                            .width(Length::Fixed(12.0))
                            .height(Length::Fixed(12.0))
                            .style(move |_t| container::Style {
                                background: Some(p.pill_bg.into()),
                                border: Border::default().rounded(4.0),
                                ..Default::default()
                            }),
                    ]
                    .spacing(7)
                    .align_x(Alignment::Center),
                )
                .width(Length::Fixed(26.0))
                .height(Length::Fill)
                .padding([8, 4])
                .style(move |_t| container::Style {
                    background: Some(p.slate.into()),
                    ..Default::default()
                })
                .into()
            } else {
                Space::new().width(Length::Fixed(0.0)).into()
            }
        } else {
            match sidebar_mode {
                SidebarMode::Expanded => container(
                    column![
                        container(text("Startpage").size(10).color(p.text))
                            .width(Length::Fill)
                            .padding([5, 7])
                            .style(move |_t| container::Style {
                                background: Some(Color { a: 0.16, ..accent }.into()),
                                border: Border {
                                    color: accent,
                                    width: 1.0,
                                    radius: 6.0.into(),
                                },
                                ..Default::default()
                            }),
                        container(text("Docs").size(10).color(p.text_muted))
                            .width(Length::Fill)
                            .padding([4, 7])
                            .style(move |_t| container::Style {
                                background: Some(p.pill_bg.into()),
                                border: Border::default().rounded(6.0),
                                ..Default::default()
                            }),
                        container(text("Notes").size(10).color(p.text_muted))
                            .width(Length::Fill)
                            .padding([4, 7])
                            .style(move |_t| container::Style {
                                background: Some(p.pill_bg.into()),
                                border: Border::default().rounded(6.0),
                                ..Default::default()
                            }),
                    ]
                    .spacing(5),
                )
                .width(Length::Fixed(86.0))
                .height(Length::Fill)
                .padding([8, 6])
                .style(move |_t| container::Style {
                    background: Some(p.chrome.into()),
                    border: Border {
                        color: p.divider,
                        width: 1.0,
                        ..Default::default()
                    },
                    ..Default::default()
                })
                .into(),
                SidebarMode::Compact => container(
                    column![
                        container(Space::new().width(Length::Fixed(16.0)))
                            .width(Length::Fixed(16.0))
                            .height(Length::Fixed(16.0))
                            .style(move |_t| container::Style {
                                background: Some(Color { a: 0.22, ..accent }.into()),
                                border: Border {
                                    color: accent,
                                    width: 1.0,
                                    radius: 5.0.into(),
                                },
                                ..Default::default()
                            }),
                        container(Space::new().width(Length::Fixed(16.0)))
                            .width(Length::Fixed(16.0))
                            .height(Length::Fixed(16.0))
                            .style(move |_t| container::Style {
                                background: Some(p.pill_bg.into()),
                                border: Border::default().rounded(5.0),
                                ..Default::default()
                            }),
                        container(Space::new().width(Length::Fixed(16.0)))
                            .width(Length::Fixed(16.0))
                            .height(Length::Fixed(16.0))
                            .style(move |_t| container::Style {
                                background: Some(p.pill_bg.into()),
                                border: Border::default().rounded(5.0),
                                ..Default::default()
                            }),
                    ]
                    .spacing(7)
                    .align_x(Alignment::Center),
                )
                .width(Length::Fixed(30.0))
                .height(Length::Fill)
                .padding([8, 4])
                .style(move |_t| container::Style {
                    background: Some(p.chrome.into()),
                    border: Border {
                        color: p.divider,
                        width: 1.0,
                        ..Default::default()
                    },
                    ..Default::default()
                })
                .into(),
                SidebarMode::Hidden | SidebarMode::Autohide => {
                    Space::new().width(Length::Fixed(0.0)).into()
                }
            }
        };

        let mini_page = container(
            column![
                row![
                    image(self.logo_tab_handle.clone()).width(20).height(20),
                    text("Ixo").size(13).color(p.text),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
                Space::new().height(Length::Fixed(10.0)),
                container(
                    row![
                        container(Space::new().width(Length::Fixed(8.0)))
                            .width(Length::Fixed(8.0))
                            .height(Length::Fixed(8.0))
                            .style(move |_t| container::Style {
                                background: Some(accent.into()),
                                border: Border::default().rounded(99.0),
                                ..Default::default()
                            }),
                        text("Search the web").size(10).color(p.text_muted),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .width(Length::Fixed(160.0))
                .padding([6, 10])
                .style(move |_t| container::Style {
                    background: Some(p.surface.into()),
                    border: Border {
                        color: Color { a: 0.6, ..accent },
                        width: 1.0,
                        radius: 99.0.into(),
                    },
                    ..Default::default()
                }),
                Space::new().height(Length::Fixed(12.0)),
                row((0..3).map(|_| {
                    container(Space::new().width(Length::Fixed(24.0)))
                        .width(Length::Fixed(24.0))
                        .height(Length::Fixed(24.0))
                        .style(move |_t| container::Style {
                            background: Some(p.card.into()),
                            border: Border {
                                color: p.border,
                                width: 1.0,
                                radius: 7.0.into(),
                            },
                            ..Default::default()
                        })
                        .into()
                }))
                .spacing(10),
                Space::new().height(Length::Fixed(14.0)),
                container(
                    text(format!("{} • {}", mode_label, theme_label))
                        .size(10)
                        .color(accent),
                )
                .padding([3, 9])
                .style(move |_t| container::Style {
                    background: Some(Color { a: 0.12, ..accent }.into()),
                    border: Border {
                        color: Color { a: 0.32, ..accent },
                        width: 1.0,
                        radius: 99.0.into(),
                    },
                    ..Default::default()
                }),
            ]
            .align_x(Alignment::Center),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .style(move |_t| container::Style {
            background: Some(p.page_bg.into()),
            ..Default::default()
        });

        container(
            column![
                mini_tab_strip,
                mini_topbar,
                row![mini_sidebar, mini_page]
                    .width(Length::Fill)
                    .height(Length::Fill),
            ]
            .width(Length::Fill)
            .height(Length::Fill),
        )
        .width(Length::Fill)
        .height(Length::Fixed(272.0))
        .clip(true)
        .style(move |_t| container::Style {
            background: Some(p.chrome.into()),
            border: Border {
                color: p.border_strong,
                width: 1.0,
                radius: 12.0.into(),
            },
            ..Default::default()
        })
        .into()
    }

    fn view_onboarding_search_perf(&self, p: UiPalette, accent: Color) -> Element<'_, Message> {
        let active_tpl = &self.config.general.search_engine;
        let engines_per_row = 3usize;
        let engine_rows: Vec<Element<'_, Message>> = self
            .config
            .search
            .engines
            .chunks(engines_per_row)
            .map(|chunk| {
                let mut cards: Vec<Element<'_, Message>> = chunk
                    .iter()
                    .map(|eng| {
                        let selected = eng.url_template == *active_tpl;
                        let tpl = eng.url_template.clone();
                        let name = eng.name.clone();
                        let check_badge: Element<'_, Message> = if selected {
                            image(self.icons.check_accent.clone())
                                .width(14)
                                .height(14)
                                .into()
                        } else {
                            Space::new().width(Length::Fixed(14.0)).into()
                        };
                        button(
                            row![
                                self.engine_visual(&eng.url_template, 20.0),
                                text(name).size(13).color(p.text),
                                Space::new().width(Length::Fill),
                                check_badge,
                            ]
                            .spacing(10)
                            .align_y(Alignment::Center)
                            .width(Length::Fill),
                        )
                        .on_press(Message::SelectSearchEngine(tpl))
                        .width(Length::FillPortion(1))
                        .padding([11, 13])
                        .style(move |_t, status| {
                            Self::onboarding_card_style(p, accent, selected, status, 10.0)
                        })
                        .into()
                    })
                    .collect();
                while cards.len() < engines_per_row {
                    cards.push(Space::new().width(Length::FillPortion(1)).into());
                }
                row(cards).spacing(10).width(Length::Fill).into()
            })
            .collect();

        let eco = self.config.performance.eco_mode;
        let native_hz = crate::engine::detect_display_refresh_rate();
        let perf_card = |title: &str, desc: &str, is_eco: bool, selected: bool| {
            let t = title.to_string();
            let d = desc.to_string();
            button(
                column![
                    row![
                        text(t).size(13).color(p.text),
                        Space::new().width(Length::Fill),
                        if selected {
                            Element::from(image(self.icons.check_accent.clone()).width(14).height(14))
                        } else {
                            Space::new().width(Length::Fixed(14.0)).into()
                        },
                    ]
                    .align_y(Alignment::Center),
                    Space::new().height(Length::Fixed(4.0)),
                    text(d).size(11).color(p.text_muted),
                ]
                .width(Length::Fill),
            )
            .on_press(Message::SettingEcoMode(is_eco))
            .width(Length::FillPortion(1))
            .padding([12, 14])
            .style(move |_t, status| Self::onboarding_card_style(p, accent, selected, status, 10.0))
        };

        let auto_eco_row = container(
            row![
                column![
                    text("Auto-switch to Eco Mode on battery")
                        .size(13)
                        .color(p.text),
                    text("Drops frame cap when unplugged, restores native refresh rate on AC.")
                        .size(11)
                        .color(p.text_muted),
                ]
                .spacing(2)
                .width(Length::Fill),
                toggler(self.config.performance.auto_eco_on_battery)
                    .on_toggle(Message::SettingAutoEcoOnBattery)
                    .style(Self::themed_toggler_style(accent, p.is_light)),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding([11, 14])
        .style(move |_t| container::Style {
            background: Some(p.card.into()),
            border: Border {
                color: p.border,
                width: 1.0,
                radius: 10.0.into(),
            },
            ..Default::default()
        });

        column![
            text("Search & Performance").size(22).color(p.text),
            Space::new().height(Length::Fixed(4.0)),
            text("Pick your default search engine and balance battery vs. native frame rate.")
                .size(13)
                .color(p.text_muted),
            Space::new().height(Length::Fixed(16.0)),
            text("Default Search Engine").size(12).color(p.text_muted),
            Space::new().height(Length::Fixed(8.0)),
            column(engine_rows).spacing(10).width(Length::Fill),
            Space::new().height(Length::Fixed(18.0)),
            text("Performance Mode").size(12).color(p.text_muted),
            Space::new().height(Length::Fixed(8.0)),
            row![
                perf_card(
                    &format!("Normal ({}Hz)", native_hz),
                    "Full native refresh rate and hover tab previews. Best plugged in.",
                    false,
                    !eco,
                ),
                perf_card(
                    "Eco Mode (60Hz)",
                    "Caps FPS at 60Hz and limits active webviews for max battery & low RAM.",
                    true,
                    eco,
                ),
            ]
            .spacing(10)
            .width(Length::Fill),
            Space::new().height(Length::Fixed(10.0)),
            auto_eco_row,
        ]
        .width(Length::Fill)
        .into()
    }

    fn view_onboarding_finish(&self, p: UiPalette, accent: Color) -> Element<'_, Message> {
        let is_default = self.settings_is_default_browser;
        let default_badge: Element<'_, Message> = if is_default {
            container(
                row![
                    image(self.icons.check_accent.clone()).width(13).height(13),
                    text("Default Browser").size(12).color(accent),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding([6, 12])
            .style(move |_t| container::Style {
                background: Some(Color { a: 0.14, ..accent }.into()),
                border: Border {
                    color: Color { a: 0.4, ..accent },
                    width: 1.0,
                    radius: 8.0.into(),
                },
                ..Default::default()
            })
            .into()
        } else {
            button(text("Set Default").size(12).color(p.text))
                .on_press(Message::SettingMakeDefaultBrowser)
                .padding([7, 14])
                .style(subtle_btn_style(p, 8.0))
                .into()
        };

        let import_bm_btn = button(text("Import HTML").size(12).color(p.text))
            .on_press(Message::ImportBookmarksHtml)
            .padding([7, 14])
            .style(subtle_btn_style(p, 8.0));

        let import_pw_btn = button(text("Import CSV").size(12).color(p.text))
            .on_press(Message::ImportPasswordsCsv)
            .padding([7, 14])
            .style(subtle_btn_style(p, 8.0));

        let mut col = column![
            text("Ready to Launch").size(22).color(p.text),
            Space::new().height(Length::Fixed(4.0)),
            text("Optionally set Ixo as your default browser or bring your data along.")
                .size(13)
                .color(p.text_muted),
            Space::new().height(Length::Fixed(18.0)),
            Self::onboarding_action_row(
                p,
                accent,
                self.icons.globe.clone(),
                "Default Browser",
                "Open links from external apps directly in Ixo.",
                default_badge,
            ),
            Space::new().height(Length::Fixed(10.0)),
            Self::onboarding_action_row(
                p,
                accent,
                self.icons.star.clone(),
                "Import Bookmarks",
                "Import Netscape HTML exports from Firefox, Chrome, Brave, or Edge.",
                import_bm_btn.into(),
            ),
            Space::new().height(Length::Fixed(10.0)),
            Self::onboarding_action_row(
                p,
                accent,
                self.icons.key.clone(),
                "Import Passwords",
                "Import Chrome/Bitwarden CSV credentials into your encrypted local vault.",
                import_pw_btn.into(),
            ),
        ]
        .width(Length::Fill);

        if let Some(ref toast) = self.settings_status_toast {
            col = col.push(Space::new().height(Length::Fixed(14.0))).push(
                container(
                    row![
                        image(self.icons.check_accent.clone()).width(14).height(14),
                        text(toast.clone()).size(12).color(accent),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([9, 13])
                .style(move |_t| container::Style {
                    background: Some(Color { a: 0.14, ..accent }.into()),
                    border: Border {
                        color: Color { a: 0.35, ..accent },
                        width: 1.0,
                        radius: 8.0.into(),
                    },
                    ..Default::default()
                }),
            );
        }

        col.into()
    }

    fn onboarding_action_row<'a>(
        p: UiPalette,
        accent: Color,
        icon: image::Handle,
        title: &str,
        sub: &str,
        right: Element<'a, Message>,
    ) -> Element<'a, Message> {
        container(
            row![
                container(image(icon).width(16).height(16))
                    .padding(8)
                    .style(move |_t| container::Style {
                        background: Some(Color { a: 0.14, ..accent }.into()),
                        border: Border {
                            color: Color { a: 0.3, ..accent },
                            width: 1.0,
                            radius: 8.0.into(),
                        },
                        ..Default::default()
                    }),
                column![
                    text(title.to_string()).size(14).color(p.text),
                    text(sub.to_string()).size(11).color(p.text_muted),
                ]
                .spacing(2)
                .width(Length::Fill),
                right,
            ]
            .spacing(12)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding([13, 16])
        .style(move |_t| container::Style {
            background: Some(p.card.into()),
            border: Border {
                color: p.border,
                width: 1.0,
                radius: 11.0.into(),
            },
            ..Default::default()
        })
        .into()
    }

    fn onboarding_card_style(
        p: UiPalette,
        accent: Color,
        selected: bool,
        status: button::Status,
        radius: f32,
    ) -> button::Style {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let bg = if selected {
            Color {
                a: if p.is_light { 0.14 } else { 0.18 },
                ..accent
            }
        } else if hovered {
            p.card_hover
        } else {
            p.card
        };
        button::Style {
            background: Some(bg.into()),
            text_color: p.text,
            border: Border {
                color: if selected {
                    accent
                } else if hovered {
                    p.border_strong
                } else {
                    p.border
                },
                width: if selected { 1.5 } else { 1.0 },
                radius: radius.into(),
            },
            ..Default::default()
        }
    }
}
