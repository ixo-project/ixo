use iced::widget::{
    button, column, container, image, mouse_area, row, stack, text, text_input, Space,
};
use iced::{Alignment, Background, Border, Color, ContentFit, Element, Length};

use crate::ui::app::{is_internal_page, Message, IxoApp, ACCENT, ACCENT_SOFT};
use crate::ui::loading::CometProgressBar;
use crate::ui::viewport::CefViewport;

impl IxoApp {
    fn view_private_startpage(&self) -> Element<'_, Message> {
        let title_color = Color::from_rgb(0.953, 0.957, 0.973); // #F3F4F8
        let caption_color = Color::from_rgb(0.576, 0.584, 0.671); // #9395AB
        let placeholder_color = Color::from_rgb(0.525, 0.533, 0.620);
        let fill_color = Color::from_rgba(12.0 / 255.0, 14.0 / 255.0, 20.0 / 255.0, 0.78);
        let border_idle = Color::from_rgba(165.0 / 255.0, 148.0 / 255.0, 217.0 / 255.0, 0.20);
        let border_focus = Color::from_rgb(0.604, 0.549, 0.831); // #9A8CD4
        let selection_color = Color::from_rgba(0.604, 0.549, 0.831, 0.28);

        let hero = row![
            image(self.logo_start_handle.clone()).width(30).height(30),
            text("Ixo Private")
                .size(24)
                .font(iced::Font {
                    weight: iced::font::Weight::Semibold,
                    ..iced::Font::DEFAULT
                })
                .color(title_color),
        ]
        .spacing(10)
        .align_y(Alignment::Center);

        let search_input = text_input("Search privately or enter address", &self.startpage_query)
            .on_input(Message::StartpageQueryChanged)
            .on_submit(Message::StartpageSubmitted)
            .padding(iced::Padding {
                top: 13.0,
                right: 20.0,
                bottom: 13.0,
                left: 46.0,
            })
            .size(14.0)
            .width(Length::Fill)
            .style(move |_, status| {
                let focused = matches!(status, text_input::Status::Focused { .. });
                text_input::Style {
                    background: Background::Color(fill_color),
                    border: Border {
                        color: if focused { border_focus } else { border_idle },
                        width: 1.0,
                        radius: 999.0.into(),
                    },
                    icon: caption_color,
                    placeholder: placeholder_color,
                    value: title_color,
                    selection: selection_color,
                }
            });

        let engine_btn = button(self.engine_visual(&self.config.general.search_engine, 18.0))
            .on_press(Message::ToggleEnginePicker)
            .padding([6, 6])
            .style(move |_, status| button::Style {
                background: if matches!(status, button::Status::Hovered) {
                    Some(Background::Color(Color::from_rgba(
                        165.0 / 255.0,
                        148.0 / 255.0,
                        217.0 / 255.0,
                        0.14,
                    )))
                } else {
                    None
                },
                border: Border {
                    radius: 999.0.into(),
                    ..Border::default()
                },
                ..button::Style::default()
            });

        let engine_slot = container(engine_btn)
            .height(Length::Fill)
            .center_y(Length::Fill)
            .padding(iced::Padding {
                top: 0.0,
                right: 0.0,
                bottom: 0.0,
                left: 10.0,
            });

        let omnibar = container(stack![search_input, engine_slot].width(Length::Fill))
            .width(Length::Fill)
            .max_width(580.0);

        let caption = text("History, cookies, and site data clear when this window closes.")
            .size(12.5)
            .color(caption_color);

        let center_col = column![
            Space::new().height(Length::FillPortion(2)),
            hero,
            Space::new().height(24),
            omnibar,
            Space::new().height(18),
            caption,
            Space::new().height(Length::FillPortion(3)),
        ]
        .padding([0, 24])
        .align_x(Alignment::Center)
        .width(Length::Fill);

        let fg = mouse_area(
            container(center_col)
                .width(Length::Fill)
                .height(Length::Fill),
        )
        .on_press(Message::CloseOverlays);

        if let Some(ref wp) = self.wallpaper_handle {
            let bg_img = image(wp.clone())
                .width(Length::Fill)
                .height(Length::Fill)
                .content_fit(ContentFit::Cover);
            stack![bg_img, fg].width(Length::Fill).height(Length::Fill).into()
        } else {
            container(fg)
                .width(Length::Fill)
                .height(Length::Fill)
                .style(|_| container::Style {
                    background: Some(Background::Color(Color::from_rgb(0.043, 0.051, 0.078))),
                    ..container::Style::default()
                })
                .into()
        }
    }

    pub(super) fn view_startpage(&self) -> Element<'_, Message> {
        if crate::storage::is_private_mode() {
            return self.view_private_startpage();
        }
        let p = self.palette();
        let accent = self.ui_accent();
        let has_bg_img = self.wallpaper_handle.is_some();
        let is_pure_black = !has_bg_img && self.effective_wallpaper_key() == "pure_black";
        let on_dark_backdrop = has_bg_img || is_pure_black;
        let brand_text = if on_dark_backdrop { Color::WHITE } else { p.text };

        let brand = row![
            image(self.logo_start_handle.clone()).width(64).height(64),
            text("Ixo")
                .size(32)
                .font(iced::Font {
                    weight: iced::font::Weight::Bold,
                    ..iced::Font::DEFAULT
                })
                .color(brand_text),
        ]
        .spacing(14)
        .align_y(Alignment::Center);

        let search_input = text_input(
            &format!(
                "Search with {} or enter address",
                self.active_search_engine_name()
            ),
            &self.startpage_query,
        )
        .on_input(Message::StartpageQueryChanged)
        .on_submit(Message::StartpageSubmitted)
        .padding([13, 10])
        .size(14.5)
        .width(Length::Fill)
        .style(move |_, _| text_input::Style {
            background: Background::Color(Color::TRANSPARENT),
            border: Border::default(),
            icon: p.text_muted,
            placeholder: p.text_muted,
            value: p.text,
            selection: Color::from_rgba(accent.r, accent.g, accent.b, 0.25),
        });

        let omnibar = container(
            row![
                self.engine_visual(&self.config.general.search_engine, 20.0),
                search_input,
            ]
            .spacing(12)
            .align_y(Alignment::Center)
            .padding([0, 20]),
        )
        .width(Length::Fixed(740.0))
        .style(move |_| container::Style {
            background: Some(Background::Color(p.card)),
            border: Border {
                color: p.border,
                width: 1.0,
                radius: 999.0.into(),
            },
            ..container::Style::default()
        });

        let limit = match self.config.startpage.shortcut_rows {
            1 => 7,
            2 => 14,
            _ => self.config.shortcuts.len(),
        };
        let mut sc_grid = column![].spacing(10).align_x(Alignment::Center);
        let mut current_row = row![].spacing(12).align_y(Alignment::Center);
        let mut row_len = 0usize;
        for (idx, sc) in self.config.shortcuts.iter().take(limit).enumerate() {
            let u = sc.url.clone();
            let initial = sc
                .name
                .chars()
                .next()
                .unwrap_or('S')
                .to_uppercase()
                .to_string();
            let accent = self.ui_accent();
            let accent_soft = self.ui_accent_soft();
            let sc_icon: Element<'_, Message> = if let Some(h) = self.favicons.get_cached_handle(&sc.url) {
                image(h).width(26).height(26).into()
            } else {
                container(text(initial).size(14).color(accent))
                    .width(Length::Fixed(28.0))
                    .height(Length::Fixed(28.0))
                    .center_x(Length::Fixed(28.0))
                    .center_y(Length::Fixed(28.0))
                    .style(move |_| container::Style {
                        background: Some(Background::Color(accent_soft)),
                        border: Border {
                            color: Color::from_rgba(accent.r, accent.g, accent.b, 0.4),
                            width: 1.0,
                            radius: 99.0.into(),
                        },
                        ..container::Style::default()
                    })
                    .into()
            };
            let card = mouse_area(
                button(
                    column![
                        sc_icon,
                        text(sc.name.clone()).size(12).color(p.text),
                    ]
                    .spacing(8)
                    .align_x(Alignment::Center)
                    .width(Length::Fill),
                )
                .on_press(Message::OpenShortcut(u))
                .padding([14, 10])
                .width(Length::Fixed(92.0))
                .height(Length::Fixed(86.0))
                .style(move |_theme, status| button::Style {
                    background: Some(Background::Color(if matches!(
                        status,
                        button::Status::Hovered
                    ) {
                        if p.is_light {
                            Color::from_rgba(1.0, 1.0, 1.0, 0.96)
                        } else {
                            Color::from_rgba(0.14, 0.16, 0.22, 0.92)
                        }
                    } else if p.is_light {
                        Color::from_rgba(0.98, 0.99, 1.0, 0.88)
                    } else {
                        Color::from_rgba(0.08, 0.09, 0.13, 0.82)
                    })),
                    text_color: p.text,
                    border: Border {
                        color: if matches!(status, button::Status::Hovered) {
                            accent
                        } else {
                            p.border
                        },
                        width: 1.0,
                        radius: 14.0.into(),
                    },
                    ..button::Style::default()
                }),
            )
            .on_right_press(Message::OpenShortcutMenu(idx));
            current_row = current_row.push(card);
            row_len += 1;
            if row_len == 7 {
                sc_grid = sc_grid.push(current_row);
                current_row = row![].spacing(12).align_y(Alignment::Center);
                row_len = 0;
            }
        }

        let accent = self.ui_accent();
        let add_card = button(
            container(
                image(self.icons.plus_muted.clone())
                    .width(Length::Fixed(20.0))
                    .height(Length::Fixed(20.0)),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill),
        )
        .on_press(Message::ToggleAddShortcut)
        .width(Length::Fixed(68.0))
        .height(Length::Fixed(68.0))
        .style(move |_, status| button::Style {
            background: Some(Background::Color(if matches!(status, button::Status::Hovered) {
                if p.is_light {
                    Color::from_rgba(1.0, 1.0, 1.0, 0.96)
                } else {
                    Color::from_rgba(0.14, 0.16, 0.22, 0.96)
                }
            } else if p.is_light {
                Color::from_rgba(0.98, 0.99, 1.0, 0.88)
            } else {
                Color::from_rgba(0.095, 0.11, 0.15, 0.92)
            })),
            border: Border {
                color: if matches!(status, button::Status::Hovered) {
                    accent
                } else if p.is_light {
                    p.border
                } else {
                    Color::TRANSPARENT
                },
                width: if matches!(status, button::Status::Hovered) || p.is_light {
                    1.0
                } else {
                    0.0
                },
                radius: 16.0.into(),
            },
            ..button::Style::default()
        });
        current_row = current_row.push(add_card);
        sc_grid = sc_grid.push(current_row);

        let slide = self.popover_slide_offset();
        let popover_slot: Element<'_, Message> = if self.adding_shortcut {
            container(self.view_shortcut_popover_card())
                .padding(iced::Padding {
                    top: slide,
                    left: 0.0,
                    right: 0.0,
                    bottom: 0.0,
                })
                .height(Length::Fixed(225.0))
                .align_y(iced::alignment::Vertical::Top)
                .into()
        } else {
            Space::new().height(Length::Fixed(225.0)).into()
        };

        let mut center_col = column![Space::new().height(Length::FillPortion(3))]
            .spacing(4)
            .align_x(Alignment::Center)
            .width(Length::Fill);

        if self.config.startpage.show_logo {
            center_col = center_col.push(brand).push(Space::new().height(22));
        }
        if self.config.startpage.show_search {
            center_col = center_col.push(omnibar).push(Space::new().height(24));
        }
        if self.config.startpage.show_shortcuts {
            center_col = center_col.push(sc_grid);
        }
        if self.config.startpage.show_recent_activity {
            let mut recent_row = row![].spacing(12).align_y(Alignment::Center);
            let mut any_card = false;
            if self.config.startpage.recent_visited {
                if let Some(h) = self.history.entries.first() {
                    any_card = true;
                    let u = h.url.clone();
                    let t = if h.title.chars().count() > 24 {
                        format!("{}…", h.title.chars().take(23).collect::<String>())
                    } else {
                        h.title.clone()
                    };
                    recent_row = recent_row.push(
                        button(
                            column![
                                text("Recent Visit").size(10.5).color(accent),
                                text(t).size(12.5).color(p.text),
                            ]
                            .spacing(4),
                        )
                        .on_press(Message::OpenShortcut(u))
                        .padding([10, 14])
                        .width(Length::Fixed(210.0))
                        .style(move |_, status| button::Style {
                            background: Some(Background::Color(if matches!(status, button::Status::Hovered) {
                                p.card_hover
                            } else {
                                p.card
                            })),
                            border: Border {
                                color: p.border,
                                width: 1.0,
                                radius: 12.0.into(),
                            },
                            ..button::Style::default()
                        }),
                    );
                }
            }
            if self.config.startpage.recent_bookmarks {
                if let Some(bm) = self.bookmarks.entries.iter().rev().find(|b| !b.is_separator()) {
                    any_card = true;
                    let u = bm.url.clone();
                    let t = if bm.title.chars().count() > 24 {
                        format!("{}…", bm.title.chars().take(23).collect::<String>())
                    } else {
                        bm.title.clone()
                    };
                    recent_row = recent_row.push(
                        button(
                            column![
                                text("Recent Bookmark").size(10.5).color(accent),
                                text(t).size(12.5).color(p.text),
                            ]
                            .spacing(4),
                        )
                        .on_press(Message::OpenShortcut(u))
                        .padding([10, 14])
                        .width(Length::Fixed(210.0))
                        .style(move |_, status| button::Style {
                            background: Some(Background::Color(if matches!(status, button::Status::Hovered) {
                                p.card_hover
                            } else {
                                p.card
                            })),
                            border: Border {
                                color: p.border,
                                width: 1.0,
                                radius: 12.0.into(),
                            },
                            ..button::Style::default()
                        }),
                    );
                }
            }
            if self.config.startpage.recent_download {
                if let Some(dl) = self.downloads.entries.first() {
                    any_card = true;
                    let f = if dl.filename.chars().count() > 24 {
                        format!("{}…", dl.filename.chars().take(23).collect::<String>())
                    } else {
                        dl.filename.clone()
                    };
                    recent_row = recent_row.push(
                        button(
                            column![
                                text("Recent Download").size(10.5).color(accent),
                                text(f).size(12.5).color(p.text),
                            ]
                            .spacing(4),
                        )
                        .on_press(Message::OpenInternalPage("ixo://downloads".to_string()))
                        .padding([10, 14])
                        .width(Length::Fixed(210.0))
                        .style(move |_, status| button::Style {
                            background: Some(Background::Color(if matches!(status, button::Status::Hovered) {
                                p.card_hover
                            } else {
                                p.card
                            })),
                            border: Border {
                                color: p.border,
                                width: 1.0,
                                radius: 12.0.into(),
                            },
                            ..button::Style::default()
                        }),
                    );
                }
            }
            if any_card {
                center_col = center_col.push(Space::new().height(18)).push(recent_row);
            }
        }
        center_col = center_col
            .push(Space::new().height(10))
            .push(popover_slot)
            .push(Space::new().height(Length::FillPortion(1)));

        let fg = mouse_area(
            container(center_col)
                .width(Length::Fill)
                .height(Length::Fill)
                .style(move |_| container::Style {
                    background: if has_bg_img {
                        Some(Background::Color(Color::from_rgba(0.04, 0.047, 0.07, 0.22)))
                    } else {
                        None
                    },
                    ..container::Style::default()
                }),
        )
        .on_press(Message::CloseOverlays);

        if let Some(ref wp) = self.wallpaper_handle {
            let bg_img = image(wp.clone())
                .width(Length::Fill)
                .height(Length::Fill)
                .content_fit(ContentFit::Cover);
            stack![bg_img, fg].width(Length::Fill).height(Length::Fill).into()
        } else {
            let solid_bg = if self.effective_wallpaper_key() == "pure_black" {
                Color::BLACK
            } else {
                p.page_bg
            };
            container(fg)
                .width(Length::Fill)
                .height(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(solid_bg)),
                    ..container::Style::default()
                })
                .into()
        }
    }

    pub(super) fn view_devtools_pane(&self) -> Option<Element<'_, Message>> {
        if !self.devtools_open {
            return None;
        }
        let accent = self.ui_accent();
        let accent_soft = self.ui_accent_soft();
        let p = self.palette();
        let header = container(
            row![
                text("DevTools").size(12.5).color(p.text),
                Space::new().width(Length::Fill),
                button(
                    text(if self.devtools_bottom {
                        "Dock Right"
                    } else {
                        "Dock Bottom"
                    })
                    .size(11)
                    .color(accent)
                )
                .on_press(Message::ToggleDevToolsDock)
                .padding([3, 8])
                .style(move |_, status| button::Style {
                    background: if matches!(status, button::Status::Hovered) {
                        Some(Background::Color(accent_soft))
                    } else {
                        None
                    },
                    border: Border {
                        radius: 6.0.into(),
                        ..Border::default()
                    },
                    ..button::Style::default()
                }),
                Self::svg_btn(
                    self.icons.close.clone(),
                    11.0,
                    Message::ToggleDevTools,
                    true,
                ),
            ]
            .spacing(6)
            .align_y(Alignment::Center)
            .padding([4, 10]),
        )
        .width(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(p.chrome)),
            ..container::Style::default()
        });

        let vp: Element<'_, Message> = if let Some(ref wv) = self.devtools_webview {
            CefViewport::view(
                self.devtools_tab_id,
                Some(wv.frame_buffer()),
                Some(wv.direct_input()),
                self.cef_modifiers(),
                self.modifiers.command(),
                self.devtools_focused,
                Message::DevToolsViewport,
            )
        } else {
            container(
                text("Open a website first, then press F12 to inspect.")
                    .size(12.5)
                    .color(p.text_muted),
            )
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(p.surface)),
                ..container::Style::default()
            })
            .into()
        };

        let mut panel = container(column![header, vp]).style(move |_| container::Style {
            background: Some(Background::Color(p.surface)),
            ..container::Style::default()
        });
        let (pane_w, pane_h) = self.devtools_pane_dims();
        panel = if self.devtools_bottom {
            panel.width(Length::Fill).height(Length::Fixed(pane_h))
        } else {
            panel.width(Length::Fixed(pane_w)).height(Length::Fill)
        };
        Some(panel.into())
    }

    pub(super) fn view_primary_pane(&self) -> Element<'_, Message> {
        let p = self.palette();
        let active = self.tabs.active_tab();
        let active_url = active.map(|t| t.url.as_str()).unwrap_or("ixo://start");
        let is_loading = active
            .map(|t| t.is_loading && !is_internal_page(&t.url))
            .unwrap_or(false);

        let pane: Element<'_, Message> = if active_url == "ixo://downloads" {
            self.view_downloads_page()
        } else if active_url == "ixo://extensions" {
            self.view_extensions_page()
        } else if active_url == "ixo://whats-new" {
            self.view_whats_new_page()
        } else if active_url == "ixo://history" {
            self.view_history_page()
        } else if active_url == "ixo://settings" {
            self.view_settings_page()
        } else if is_internal_page(active_url) {
            self.view_startpage()
        } else if let Some(err) = active.and_then(|t| t.load_error.as_ref()) {
            let can_back = active.map(|t| t.can_go_back).unwrap_or(false);
            self.view_load_error_page(err, can_back)
        } else {
            let tab_id = active.map(|t| t.id).unwrap_or(0);
            let frame = active.and_then(|t| t.webview.as_ref().map(|w| w.frame_buffer()));
            let direct_input = active.and_then(|t| t.webview.as_ref().map(|w| w.direct_input()));
            let vp = CefViewport::view(
                tab_id,
                frame,
                direct_input,
                self.cef_modifiers(),
                self.modifiers.command(),
                self.viewport_focused,
                Message::Viewport,
            );
            if self.responsive_mode {
                let (rw, rh) = self.responsive_size;
                let preset_btn = |lbl: &'static str, pw: i32, ph: i32| {
                    let act = rw == pw && rh == ph;
                    button(text(lbl).size(11.5).color(if act { p.text } else { p.text_muted }))
                        .on_press(Message::SetResponsiveSize(pw, ph))
                        .padding([4, 10])
                        .style(move |_, _| button::Style {
                            background: Some(Background::Color(if act {
                                ACCENT_SOFT
                            } else {
                                p.surface
                            })),
                            border: Border {
                                color: if act { ACCENT } else { p.border },
                                width: 1.0,
                                radius: 7.0.into(),
                            },
                            ..button::Style::default()
                        })
                };
                let bar = container(
                    row![
                        preset_btn("iPhone 15", 393, 852),
                        preset_btn("Pixel 8", 412, 915),
                        preset_btn("iPad", 768, 1024),
                        preset_btn("Laptop", 1280, 720),
                        Space::new().width(8),
                        text(format!("{} × {}", rw, rh)).size(12).color(ACCENT),
                        button(text("Rotate").size(11.5).color(p.text))
                            .on_press(Message::RotateResponsive)
                            .padding([4, 10])
                            .style(move |_, _| button::Style {
                                background: Some(Background::Color(p.surface)),
                                border: Border {
                                    radius: 7.0.into(),
                                    ..Border::default()
                                },
                                ..button::Style::default()
                            }),
                        Space::new().width(Length::Fill),
                        Self::svg_btn(
                            self.icons.close.clone(),
                            12.0,
                            Message::ToggleResponsiveMode,
                            true,
                        ),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center)
                    .padding([6, 12]),
                )
                .width(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(p.chrome)),
                    ..container::Style::default()
                });

                let framed = container(
                    container(vp)
                        .width(Length::Fixed(rw as f32))
                        .height(Length::Fixed(rh as f32))
                        .style(|_| container::Style {
                            border: Border {
                                color: ACCENT,
                                width: 1.2,
                                radius: 10.0.into(),
                            },
                            ..container::Style::default()
                        }),
                )
                .width(Length::Fill)
                .height(Length::Fill)
                .center_x(Length::Fill)
                .center_y(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(p.page_bg)),
                    ..container::Style::default()
                });

                column![bar, framed]
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .into()
            } else {
                let mut layers = stack![vp];

                if let Some(ref popup) = self.pw_autofill_popup {
                    if popup.tab_id == tab_id && self.config.privacy.autofill_passwords {
                        let all_matches = self.passwords.matching_for_url(&popup.origin);
                        let q_low = popup.query.to_ascii_lowercase();
                        let filtered: Vec<_> = if q_low.is_empty() || popup.is_password {
                            all_matches.clone()
                        } else {
                            let f: Vec<_> = all_matches
                                .iter()
                                .copied()
                                .filter(|e| e.username.to_ascii_lowercase().contains(&q_low))
                                .collect();
                            if f.is_empty() {
                                all_matches
                            } else {
                                f
                            }
                        };
                        if !filtered.is_empty() {
                            let accent = self.ui_accent();
                            let card_w = popup.width.clamp(240.0, 360.0);
                            let vp_w = self.viewport_size.0.max(400) as f32;
                            let vp_h = self.viewport_size.1.max(300) as f32;
                            let est_h = (32.0 + (filtered.len().min(5) as f32) * 44.0).min(260.0);
                            let left = popup.x.clamp(8.0, (vp_w - card_w - 8.0).max(8.0));
                            let below_y = popup.y + popup.height + 4.0;
                            let top = if below_y + est_h <= vp_h - 8.0 {
                                below_y.max(4.0)
                            } else {
                                (popup.y - est_h - 4.0).max(4.0)
                            };
                            let host = popup
                                .origin
                                .trim_start_matches("https://")
                                .trim_start_matches("http://")
                                .to_string();

                            let mut rows = column![row![
                                image(self.icons.key.clone())
                                    .width(Length::Fixed(12.0))
                                    .height(Length::Fixed(12.0)),
                                text(format!("Saved logins · {host}"))
                                    .size(11)
                                    .color(p.text_muted),
                            ]
                            .spacing(6)
                            .align_y(Alignment::Center)
                            .padding([4, 8])]
                            .spacing(2);

                            for entry in filtered.into_iter().take(5) {
                                let eid = entry.id;
                                let uname = if entry.username.is_empty() {
                                    "(no username)".to_string()
                                } else {
                                    entry.username.clone()
                                };
                                let btn = button(
                                    column![
                                        text(uname).size(12.5).color(p.text),
                                        text("••••••••").size(10.5).color(p.text_muted),
                                    ]
                                    .spacing(1),
                                )
                                .on_press(Message::FillSavedPassword(eid))
                                .padding([6, 10])
                                .width(Length::Fill)
                                .style(move |_, status| button::Style {
                                    background: Some(Background::Color(
                                        if matches!(status, button::Status::Hovered) {
                                            p.surface_hover
                                        } else {
                                            Color::TRANSPARENT
                                        },
                                    )),
                                    border: Border {
                                        color: if matches!(status, button::Status::Hovered) {
                                            Color::from_rgba(accent.r, accent.g, accent.b, 0.45)
                                        } else {
                                            Color::TRANSPARENT
                                        },
                                        width: 1.0,
                                        radius: 7.0.into(),
                                    },
                                    ..button::Style::default()
                                });
                                rows = rows.push(btn);
                            }

                            let card = container(rows)
                                .width(Length::Fixed(card_w))
                                .padding(4)
                                .style(move |_| container::Style {
                                    background: Some(Background::Color(p.surface)),
                                    border: Border {
                                        color: p.border,
                                        width: 1.0,
                                        radius: 10.0.into(),
                                    },
                                    shadow: iced::Shadow {
                                        color: Color::from_rgba(0.0, 0.0, 0.0, 0.35),
                                        offset: iced::Vector::new(0.0, 6.0),
                                        blur_radius: 16.0,
                                    },
                                    ..container::Style::default()
                                });

                            let positioned = container(card)
                                .padding(iced::Padding {
                                    top,
                                    right: 0.0,
                                    bottom: 0.0,
                                    left,
                                })
                                .width(Length::Fill)
                                .height(Length::Fill)
                                .align_x(iced::alignment::Horizontal::Left)
                                .align_y(iced::alignment::Vertical::Top);
                            layers = layers.push(positioned);
                        }
                    }
                }

                if !self.hover_status_url.is_empty() {
                    let max_chars = 96usize;
                    let display_url = if self.hover_status_url.chars().count() > max_chars {
                        format!(
                            "{}…",
                            self.hover_status_url
                                .chars()
                                .take(max_chars - 1)
                                .collect::<String>()
                        )
                    } else {
                        self.hover_status_url.clone()
                    };
                    let vp_h = self.viewport_size.1.max(300) as f32;
                    let (cx, cy) = self.hover_viewport_pos;
                    // Shift bubble to bottom-right when the cursor itself hovers near the
                    // bottom-left corner so it never covers a link there.
                    let align_right = cx < 520.0 && cy > vp_h - 46.0;
                    let radius = if align_right {
                        iced::border::Radius {
                            top_left: 6.0,
                            top_right: 0.0,
                            bottom_right: 0.0,
                            bottom_left: 0.0,
                        }
                    } else {
                        iced::border::Radius {
                            top_left: 0.0,
                            top_right: 6.0,
                            bottom_right: 0.0,
                            bottom_left: 0.0,
                        }
                    };
                    let bubble = container(text(display_url).size(11.5).color(p.text))
                        .padding([3, 10])
                        .style(move |_| container::Style {
                            background: Some(Background::Color(Color::from_rgba(
                                p.surface.r,
                                p.surface.g,
                                p.surface.b,
                                0.94,
                            ))),
                            border: Border {
                                color: p.border,
                                width: 1.0,
                                radius,
                            },
                            ..container::Style::default()
                        });
                    let status_layer = container(bubble)
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .align_x(if align_right {
                            iced::alignment::Horizontal::Right
                        } else {
                            iced::alignment::Horizontal::Left
                        })
                        .align_y(iced::alignment::Vertical::Bottom);
                    layers = layers.push(status_layer);
                }

                layers.width(Length::Fill).height(Length::Fill).into()
            }
        };

        if is_loading {
            column![CometProgressBar::view(), pane]
                .width(Length::Fill)
                .height(Length::Fill)
                .into()
        } else {
            pane
        }
    }

    pub(super) fn view_split_pane(&self, sid: u64) -> Option<Element<'_, Message>> {
        let p = self.palette();
        let tab = self.tabs.get_tab(sid)?;
        let title_str = if tab.title.chars().count() > 36 {
            format!("{}…", tab.title.chars().take(35).collect::<String>())
        } else {
            tab.title.clone()
        };
        let header = container(
            row![
                text(title_str).size(12).color(p.text_muted),
                Space::new().width(Length::Fill),
                button(text("Swap").size(11).color(ACCENT))
                    .on_press(Message::SwapSplitPanes)
                    .padding([3, 8])
                    .style(|_, status| button::Style {
                        background: if matches!(status, button::Status::Hovered) {
                            Some(Background::Color(ACCENT_SOFT))
                        } else {
                            None
                        },
                        border: Border {
                            radius: 6.0.into(),
                            ..Border::default()
                        },
                        ..button::Style::default()
                    }),
                Self::svg_btn(
                    self.icons.close.clone(),
                    11.0,
                    Message::CloseSplitView,
                    true
                ),
            ]
            .spacing(6)
            .align_y(Alignment::Center)
            .padding([3, 8]),
        )
        .width(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(p.surface)),
            border: Border {
                color: p.border,
                width: 1.0,
                ..Border::default()
            },
            ..container::Style::default()
        });

        let vp = if is_internal_page(&tab.url) {
            self.view_startpage()
        } else {
            let frame = tab.webview.as_ref().map(|w| w.frame_buffer());
            let direct_input = tab.webview.as_ref().map(|w| w.direct_input());
            CefViewport::view(
                sid,
                frame,
                direct_input,
                self.cef_modifiers(),
                self.modifiers.command(),
                self.split_focused,
                Message::SplitViewport,
            )
        };

        Some(
            container(column![header, vp])
                .width(Length::Fill)
                .height(Length::Fill)
                .style(move |_| container::Style {
                    border: Border {
                        color: p.border,
                        width: 1.0,
                        ..Border::default()
                    },
                    ..container::Style::default()
                })
                .into(),
        )
    }

    fn view_load_error_page(
        &self,
        err: &crate::tab::TabLoadError,
        can_go_back: bool,
    ) -> Element<'_, Message> {
        let p = self.palette();
        let accent = self.ui_accent();
        let heading = if err.is_crash {
            "This page crashed"
        } else {
            "This site can't be reached"
        };
        let display_url = if err.url.chars().count() > 96 {
            format!("{}…", err.url.chars().take(95).collect::<String>())
        } else {
            err.url.clone()
        };

        let mut actions = row![button(
            text("Try Again")
                .size(13)
                .color(Color::from_rgb(0.05, 0.06, 0.08)),
        )
        .on_press(Message::StopOrReload)
        .padding([8, 18])
        .style(move |_, status| {
            let bg = match status {
                button::Status::Hovered => Color::from_rgb(
                    (accent.r + 0.06).min(1.0),
                    (accent.g + 0.06).min(1.0),
                    (accent.b + 0.06).min(1.0),
                ),
                button::Status::Pressed => Color::from_rgb(
                    (accent.r * 0.88).max(0.0),
                    (accent.g * 0.88).max(0.0),
                    (accent.b * 0.88).max(0.0),
                ),
                _ => accent,
            };
            button::Style {
                background: Some(Background::Color(bg)),
                border: Border {
                    radius: 8.0.into(),
                    ..Border::default()
                },
                ..button::Style::default()
            }
        })]
        .spacing(10)
        .align_y(Alignment::Center);

        if can_go_back {
            actions = actions.push(
                button(text("Go Back").size(13).color(p.text))
                    .on_press(Message::GoBack)
                    .padding([8, 16])
                    .style(move |_, status| button::Style {
                        background: Some(Background::Color(
                            if matches!(status, button::Status::Hovered) {
                                p.card_hover
                            } else {
                                p.pill_bg
                            },
                        )),
                        border: Border {
                            color: p.border,
                            width: 1.0,
                            radius: 8.0.into(),
                        },
                        ..button::Style::default()
                    }),
            );
        }

        let card = container(
            column![
                text(heading).size(22).color(p.text),
                text(err.detail.clone()).size(13.5).color(p.text_muted),
                container(text(err.code.clone()).size(12).color(accent))
                    .padding([4, 10])
                    .style(move |_| container::Style {
                        background: Some(Background::Color(p.pill_bg)),
                        border: Border {
                            color: p.border,
                            width: 1.0,
                            radius: 6.0.into(),
                        },
                        ..container::Style::default()
                    }),
                text(display_url).size(12).color(p.text_muted),
                Space::new().height(8),
                actions,
            ]
            .spacing(10)
            .max_width(520.0),
        )
        .padding([28, 32])
        .style(move |_| container::Style {
            background: Some(Background::Color(p.surface)),
            border: Border {
                color: p.border,
                width: 1.0,
                radius: 14.0.into(),
            },
            ..container::Style::default()
        });

        container(card)
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(p.page_bg)),
                ..container::Style::default()
            })
            .into()
    }

}
