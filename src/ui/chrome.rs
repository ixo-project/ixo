use iced::widget::{
    button, column, container, image, mouse_area, row, scrollable, stack, text, text_input, Space,
};
use iced::{Alignment, Background, Border, Color, Element, Length};

use crate::config::TabLayout;
use crate::storage::BookmarkStore;
use crate::tab::manager::{TabWakeStatus, ACTIVE_WORK_GRACE_SECS};
use crate::tab::{Tab, TabState};
use crate::ui::app::{
    is_internal_page, ActiveDrawer, ChromeContextMenu, Message, IxoApp, ACCENT, ACCENT_SOFT,
};
use crate::ui::icons;

fn format_mem(bytes: u64) -> String {
    const MB: u64 = 1 << 20;
    if bytes >= 1024 * MB {
        format!("{:.1} GB", bytes as f64 / (1024 * MB) as f64)
    } else {
        format!("{} MB", (bytes + MB / 2) / MB)
    }
}

impl IxoApp {
    fn wake_star_color(&self, tab: &Tab) -> Option<Color> {
        let status = self.tabs.tab_wake_status(
            tab.id,
            self.effective_hibernate_after_minutes(),
            self.config.performance.keep_audio_awake,
            self.config.performance.keep_pinned_awake,
        );
        let accent = self.ui_accent();
        let p = self.palette();
        let bright = Color::from_rgb(
            accent.r * 0.5 + 0.98 * 0.5,
            accent.g * 0.5 + 0.75 * 0.5,
            accent.b * 0.5 + 0.14 * 0.5,
        );
        match status {
            TabWakeStatus::Permanent { .. } => Some(bright),
            TabWakeStatus::ActiveWork { brightness, .. } => {
                let t = ((brightness - 0.15) / 0.85).clamp(0.0, 1.0);
                let r = p.text_muted.r + (bright.r - p.text_muted.r) * t;
                let g = p.text_muted.g + (bright.g - p.text_muted.g) * t;
                let b = p.text_muted.b + (bright.b - p.text_muted.b) * t;
                let a = (0.35 + 0.65 * brightness).clamp(0.0, 1.0);
                Some(Color::from_rgba(r, g, b, a))
            }
            TabWakeStatus::Active => {
                if tab.keep_awake_session
                    || tab.has_active_work_grace(std::time::Instant::now(), ACTIVE_WORK_GRACE_SECS)
                    || self.tabs.is_url_protected_from_hibernation(&tab.url)
                {
                    Some(bright)
                } else {
                    None
                }
            }
            TabWakeStatus::NormalLive { .. } | TabWakeStatus::Sleeping => None,
        }
    }

    fn update_progress_pill<'a>(label: String, accent: Color) -> Element<'a, Message> {
        button(text(label).size(11.0).color(accent))
            .on_press(Message::OpenInternalPage("ixo://settings".to_string()))
            .padding([3, 8])
            .style(move |_, status| button::Style {
                background: Some(Background::Color(Color::from_rgba(
                    accent.r,
                    accent.g,
                    accent.b,
                    if matches!(status, button::Status::Hovered) {
                        0.20
                    } else {
                        0.11
                    },
                ))),
                border: Border {
                    color: Color::from_rgba(accent.r, accent.g, accent.b, 0.42),
                    width: 1.0,
                    radius: 999.0.into(),
                },
                ..button::Style::default()
            })
            .into()
    }

    pub(super) fn view_horizontal_tabbar(&self) -> Element<'_, Message> {
        let active_id = self.tabs.active_tab_id;
        let accent = self.ui_accent();
        let accent_soft = self.ui_accent_soft();
        let p = self.palette();
        let dragged_tid = if self.drag_active {
            self.dragging_tab.map(|(id, _, _)| id)
        } else {
            None
        };
        let reg_w = self.horiz_regular_tab_width();
        let active_ws_id = self.tabs.active_workspace_id.as_str();
        let mut tabs_row = row![].spacing(4).align_y(Alignment::Center);

        if self.tabs.workspaces.len() > 1 {
            if let Some(ws) = self.tabs.active_workspace() {
                let ws_col = icons::parse_hex_color(&ws.color_hex);
                let ws_icon = icons::icon_handle_colored(
                    icons::workspace_icon_svg(&ws.icon),
                    &ws.color_hex,
                    14,
                );
                let ws_name: String = ws.name.chars().take(10).collect();
                let ws_pill = mouse_area(
                    button(
                        row![
                            image(ws_icon)
                                .width(Length::Fixed(13.0))
                                .height(Length::Fixed(13.0)),
                            text(ws_name)
                                .size(11.5)
                                .color(p.text)
                                .wrapping(text::Wrapping::None),
                        ]
                        .spacing(6)
                        .align_y(Alignment::Center),
                    )
                    .on_press(Message::ToggleWorkspacePopover)
                    .padding([5, 9])
                    .height(Length::Fixed(28.0))
                    .style(move |_, status| button::Style {
                        background: Some(Background::Color(if matches!(status, button::Status::Hovered) {
                            Color::from_rgba(ws_col.r, ws_col.g, ws_col.b, 0.22)
                        } else {
                            Color::from_rgba(ws_col.r, ws_col.g, ws_col.b, 0.12)
                        })),
                        border: Border {
                            color: Color::from_rgba(ws_col.r, ws_col.g, ws_col.b, 0.45),
                            width: 1.0,
                            radius: 8.0.into(),
                        },
                        ..button::Style::default()
                    }),
                )
                .on_right_press(Message::ToggleWorkspaceMenu);
                tabs_row = tabs_row.push(ws_pill);
            }
        }

        for tab in self
            .tabs
            .tabs
            .iter()
            .filter(|t| t.workspace_id == active_ws_id && t.is_pinned)
        {
            let is_active = active_id == Some(tab.id);
            let tid = tab.id;
            let pill: Element<'_, Message> = if dragged_tid == Some(tid) {
                container(Space::new().width(Length::Fixed(34.0)).height(Length::Fixed(30.0)))
                    .style(move |_| container::Style {
                        background: Some(Background::Color(Color::from_rgba(
                            accent.r, accent.g, accent.b, 0.07,
                        ))),
                        border: Border {
                            color: Color::from_rgba(accent.r, accent.g, accent.b, 0.35),
                            width: 1.0,
                            radius: 8.0.into(),
                        },
                        ..container::Style::default()
                    })
                    .into()
            } else {
                let star_col = self.wake_star_color(tab);
                let icon_box = container(self.tab_visual(&tab.url, tab.is_loading, 16.0))
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .center_x(Length::Fill)
                    .center_y(Length::Fill);
                let btn_content: Element<'_, Message> = if let Some(col) = star_col {
                    stack![
                        icon_box,
                        container(text("★").size(11.5).color(col))
                            .width(Length::Fill)
                            .height(Length::Fill)
                            .align_x(iced::alignment::Horizontal::Right)
                            .align_y(iced::alignment::Vertical::Bottom)
                            .padding([1, 3]),
                    ]
                    .into()
                } else {
                    icon_box.into()
                };
                mouse_area(
                    button(btn_content)
                    .on_press(Message::SwitchTab(tid))
                    .padding(0)
                    .width(Length::Fixed(34.0))
                    .height(Length::Fixed(30.0))
                    .style(move |_theme, status| button::Style {
                        background: if is_active {
                            Some(Background::Color(p.card))
                        } else if matches!(status, button::Status::Hovered) {
                            Some(Background::Color(accent_soft))
                        } else {
                            None
                        },
                        border: Border {
                            color: if is_active { accent } else { Color::TRANSPARENT },
                            width: if is_active { 1.2 } else { 0.0 },
                            radius: 8.0.into(),
                        },
                        ..button::Style::default()
                    }),
                )
                .on_enter(Message::HoverTab(Some(tid)))
                .on_exit(Message::HoverTabExit(tid))
                .on_right_press(Message::OpenTabMenu(tid))
                .into()
            };
            tabs_row = tabs_row.push(pill);
        }

        let has_pinned_horiz = self
            .tabs
            .tabs
            .iter()
            .any(|t| t.workspace_id == active_ws_id && t.is_pinned);
        if has_pinned_horiz {
            let v_div = container(Space::new().width(Length::Fixed(2.0)).height(Length::Fixed(18.0)))
                .style(move |_| container::Style {
                    background: Some(Background::Color(Color::from_rgba(
                        accent.r, accent.g, accent.b, 0.72,
                    ))),
                    border: Border {
                        radius: 2.0.into(),
                        ..Border::default()
                    },
                    ..container::Style::default()
                });
            tabs_row = tabs_row.push(container(v_div).padding([0, 3]));
        }

        for tab in self
            .tabs
            .tabs
            .iter()
            .filter(|t| t.workspace_id == active_ws_id && !t.is_pinned)
        {
            let is_active = active_id == Some(tab.id);
            let is_hovered = self.hovered_tab == Some(tab.id);
            let tid = tab.id;
            if dragged_tid == Some(tid) {
                let slot = container(Space::new().width(Length::Fixed(reg_w)).height(Length::Fixed(30.0)))
                    .style(move |_| container::Style {
                        background: Some(Background::Color(Color::from_rgba(
                            accent.r, accent.g, accent.b, 0.07,
                        ))),
                        border: Border {
                            color: Color::from_rgba(accent.r, accent.g, accent.b, 0.35),
                            width: 1.0,
                            radius: 8.0.into(),
                        },
                        ..container::Style::default()
                    });
                tabs_row = tabs_row.push(slot);
                continue;
            }
            let compact_tab = reg_w < 68.0;
            let star_col = self.wake_star_color(tab);
            let mut inner = row![self.tab_visual(&tab.url, tab.is_loading, 15.0)]
                .spacing(6)
                .align_y(Alignment::Center);
            if !compact_tab {
                let star_chars = if star_col.is_some() { 2 } else { 0 };
                let max_chars = (((reg_w - 54.0) / 6.8).floor().clamp(3.0, 22.0) as usize)
                    .saturating_sub(star_chars)
                    .max(3);
                let short = if tab.title.chars().count() > max_chars {
                    format!(
                        "{}…",
                        tab.title
                            .chars()
                            .take(max_chars.saturating_sub(1))
                            .collect::<String>()
                    )
                } else {
                    tab.title.clone()
                };
                inner = inner.push(
                    text(short)
                        .size(12)
                        .color(if tab.state == TabState::Sleeping {
                            p.text_muted
                        } else {
                            p.text
                        })
                        .wrapping(text::Wrapping::None),
                );
                if let Some(col) = star_col {
                    inner = inner.push(
                        text("★")
                            .size(9.0)
                            .color(col)
                            .wrapping(text::Wrapping::None),
                    );
                }
            }

            if !compact_tab && (tab.is_audio_playing || tab.is_muted) {
                inner = inner.push(Self::svg_btn(
                    if tab.is_muted {
                        self.icons.volume_muted.clone()
                    } else {
                        self.icons.volume.clone()
                    },
                    12.0,
                    Message::ToggleMuteTab(tid),
                    true,
                ));
            }

            let tab_click = button(if compact_tab {
                let centered = container(inner)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .center_x(Length::Fill)
                    .center_y(Length::Fill);
                if let Some(col) = star_col {
                    stack![
                        centered,
                        container(text("★").size(11.5).color(col))
                            .width(Length::Fill)
                            .height(Length::Fill)
                            .align_x(iced::alignment::Horizontal::Right)
                            .align_y(iced::alignment::Vertical::Bottom)
                            .padding([1, 2]),
                    ]
                    .into()
                } else {
                    Element::from(centered)
                }
            } else {
                inner.into()
            })
            .on_press(Message::SwitchTab(tid))
            .padding(if compact_tab { [5, 2] } else { [5, 6] })
            .width(Length::Fill)
            .style(|_, _| button::Style {
                background: None,
                ..button::Style::default()
            });

            let mut pill_content = row![tab_click].spacing(2).align_y(Alignment::Center);
            if (is_active && reg_w >= 48.0) || (is_hovered && reg_w >= 58.0) {
                pill_content = pill_content.push(
                    button(
                        image(self.icons.close_tab.clone())
                            .width(Length::Fixed(11.0))
                            .height(Length::Fixed(11.0)),
                    )
                    .on_press(Message::CloseTab(tid))
                    .padding([4, 5])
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
                );
            }

            let mut pill_ma = mouse_area(
                container(pill_content)
                    .width(Length::Fixed(reg_w))
                    .height(Length::Fixed(30.0))
                    .padding([1, 4])
                    .center_y(Length::Fixed(30.0))
                    .style(move |_| container::Style {
                        background: if is_active {
                            Some(Background::Color(p.card))
                        } else if is_hovered {
                            Some(Background::Color(accent_soft))
                        } else {
                            None
                        },
                        border: Border {
                            color: if is_active { accent } else { Color::TRANSPARENT },
                            width: if is_active { 1.2 } else { 0.0 },
                            radius: 8.0.into(),
                        },
                        ..container::Style::default()
                    }),
            )
            .on_enter(Message::HoverTab(Some(tid)))
            .on_exit(Message::HoverTabExit(tid))
            .on_right_press(Message::OpenTabMenu(tid));
            if self.config.tabs.middle_click_close {
                pill_ma = pill_ma.on_middle_press(Message::CloseTab(tid));
            }
            let pill = pill_ma;

            tabs_row = tabs_row.push(pill);
        }

        tabs_row = tabs_row.push(
            mouse_area(Self::svg_btn(
                self.icons.plus.clone(),
                14.0,
                Message::NewTab,
                true,
            ))
            .on_right_press(Message::OpenChromeMenu(ChromeContextMenu::NewTabBtn)),
        );

        let drag_gap = mouse_area(Space::new().width(Length::Fill).height(Length::Fixed(30.0)))
            .on_press(Message::DragWindow)
            .on_right_press(Message::OpenChromeMenu(ChromeContextMenu::SidebarEmpty));

        let full_row = row![
            tabs_row,
            drag_gap,
            Self::svg_btn(self.icons.minimize.clone(), 13.0, Message::MinimizeWindow, true),
            Self::svg_btn(
                self.icons.maximize.clone(),
                12.0,
                Message::ToggleMaximizeWindow,
                true
            ),
            Self::svg_btn(self.icons.close.clone(), 13.0, Message::CloseWindow, true),
        ]
        .spacing(4)
        .align_y(Alignment::Center)
        .padding([4, 10]);

        mouse_area(
            container(full_row)
                .width(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(p.chrome)),
                    ..container::Style::default()
                }),
        )
        .on_right_press(Message::OpenChromeMenu(ChromeContextMenu::SidebarEmpty))
        .into()
    }

    pub(super) fn view_pwa_topbar(&self) -> Element<'_, Message> {
        let active = self.tabs.active_tab();
        let active_url = active.map(|t| t.url.as_str()).unwrap_or("");
        let can_back = active.map(|t| t.can_go_back).unwrap_or(false);
        let can_fwd = active.map(|t| t.can_go_forward).unwrap_or(false);
        let is_loading = active.map(|t| t.is_loading).unwrap_or(false);
        let accent = self.ui_accent();
        let p = self.palette();

        let pwa_name = self
            .pwa_app
            .as_ref()
            .map(|a| a.name.clone())
            .unwrap_or_else(|| "App".to_string());
        let host_label = crate::filter::extract_host_lower(active_url)
            .or_else(|| {
                self.pwa_app
                    .as_ref()
                    .and_then(|a| crate::filter::extract_host_lower(&a.start_url))
            })
            .unwrap_or_default();
        let installed_id = self
            .pwa_app
            .as_ref()
            .and_then(|a| self.pwa_store.find_by_id(&a.app_id))
            .map(|a| a.id.clone());

        let app_icon: Element<'_, Message> = if let Some(ref h) = self.pwa_icon_handle {
            image(h.clone())
                .width(Length::Fixed(16.0))
                .height(Length::Fixed(16.0))
                .into()
        } else if let Some(fav) = self.favicons.get_cached_handle(active_url) {
            image(fav)
                .width(Length::Fixed(16.0))
                .height(Length::Fixed(16.0))
                .into()
        } else {
            image(self.icons.globe.clone())
                .width(Length::Fixed(16.0))
                .height(Length::Fixed(16.0))
                .into()
        };

        let mut left = row![
            Self::svg_btn(
                if can_back {
                    self.icons.back_on.clone()
                } else {
                    self.icons.back_off.clone()
                },
                15.0,
                Message::GoBack,
                can_back,
            ),
            Self::svg_btn(
                if can_fwd {
                    self.icons.fwd_on.clone()
                } else {
                    self.icons.fwd_off.clone()
                },
                15.0,
                Message::GoForward,
                can_fwd,
            ),
            Self::svg_btn(
                if is_loading {
                    self.icons.close.clone()
                } else {
                    self.icons.reload.clone()
                },
                14.0,
                Message::StopOrReload,
                true,
            ),
            Space::new().width(Length::Fixed(6.0)),
            app_icon,
            text(pwa_name).size(12.5).color(p.text),
        ]
        .spacing(4)
        .align_y(Alignment::Center);

        if !host_label.is_empty() {
            left = left.push(text(format!("· {host_label}")).size(11.5).color(p.text_muted));
        }

        let drag_area = mouse_area(
            Space::new()
                .width(Length::Fill)
                .height(Length::Fixed(34.0)),
        )
        .on_press(Message::DragWindow);

        let pill_btn = |label: &'static str, msg: Message, danger: bool| {
            let fg = if danger {
                Color::from_rgb8(248, 113, 113)
            } else {
                p.text_muted
            };
            button(text(label).size(11.0).color(fg))
                .on_press(msg)
                .padding([3, 8])
                .style(move |_, status| button::Style {
                    background: Some(Background::Color(if matches!(status, button::Status::Hovered) {
                        if danger {
                            Color::from_rgba(0.94, 0.27, 0.27, 0.18)
                        } else {
                            p.surface_hover
                        }
                    } else {
                        Color::TRANSPARENT
                    })),
                    border: Border {
                        color: Color::from_rgba(accent.r, accent.g, accent.b, 0.22),
                        width: if matches!(status, button::Status::Hovered) { 1.0 } else { 0.0 },
                        radius: 6.0.into(),
                    },
                    ..button::Style::default()
                })
        };

        let mut right = row![pill_btn("Open in Ixo", Message::OpenPwaInBrowser, false)]
            .spacing(4)
            .align_y(Alignment::Center);
        if let Some(app_id) = installed_id {
            right = right.push(pill_btn(
                "Uninstall",
                Message::UninstallInstalledPwa(app_id),
                true,
            ));
        }
        right = right
            .push(Self::svg_btn(
                self.icons.minimize.clone(),
                13.0,
                Message::MinimizeWindow,
                true,
            ))
            .push(Self::svg_btn(
                self.icons.maximize.clone(),
                12.0,
                Message::ToggleMaximizeWindow,
                true,
            ))
            .push(Self::svg_btn(
                self.icons.close.clone(),
                14.0,
                Message::CloseWindow,
                true,
            ));

        container(
            row![left, drag_area, right]
                .spacing(6)
                .align_y(Alignment::Center)
                .width(Length::Fill)
                .height(Length::Fixed(34.0)),
        )
        .padding([0, 8])
        .width(Length::Fill)
        .height(Length::Fixed(34.0))
        .style(move |_| container::Style {
            background: Some(Background::Color(p.chrome)),
            border: Border {
                color: p.divider,
                width: 0.0,
                radius: 0.0.into(),
            },
            ..container::Style::default()
        })
        .into()
    }

    pub(super) fn view_topbar(&self) -> Element<'_, Message> {
        let active = self.tabs.active_tab();
        let active_url = active.map(|t| t.url.as_str()).unwrap_or("ixo://start");
        let is_start = is_internal_page(active_url);
        let can_back = active.map(|t| t.can_go_back).unwrap_or(false);
        let can_fwd = active.map(|t| t.can_go_forward).unwrap_or(false);
        let is_loading = active.map(|t| t.is_loading).unwrap_or(false);
        let is_bookmarked = !is_start && self.bookmarks.is_bookmarked(active_url);
        let is_horizontal = self.config.tabs.tab_layout == TabLayout::Horizontal;

        let accent = self.ui_accent();
        let accent_soft = self.ui_accent_soft();
        let p = self.palette();
        let url_placeholder = format!(
            "Search with {} or enter address",
            self.active_search_engine_name()
        );
        let url_tint = if p.is_light {
            p.text
        } else {
            Color::from_rgb(
                (accent.r + 0.35).min(1.0),
                (accent.g + 0.35).min(1.0),
                (accent.b + 0.35).min(1.0),
            )
        };
        let url_text_color = if is_start || self.url_focused {
            p.text
        } else {
            url_tint
        };
        let url_input = text_input(&url_placeholder, &self.url_input)
            .id(self.url_input_id.clone())
            .on_input(Message::UrlInputChanged)
            .on_submit(Message::UrlSubmitted)
            .padding([5, 8])
            .size(13)
            .width(Length::Fill)
            .style(move |_theme, _status| text_input::Style {
                background: Background::Color(Color::TRANSPARENT),
                border: Border::default(),
                icon: p.text_muted,
                placeholder: p.text_muted,
                value: url_text_color,
                selection: Color::from_rgba(accent.r, accent.g, accent.b, 0.28),
            });

        let mut url_pill_row = row![].spacing(4).align_y(Alignment::Center);
        if is_start {
            let eng_btn = button(
                row![
                    self.engine_visual(&self.config.general.search_engine, 16.0),
                    image(if self.engine_picker_open {
                        self.icons.chevron_up.clone()
                    } else {
                        self.icons.chevron_down.clone()
                    })
                    .width(Length::Fixed(10.0))
                    .height(Length::Fixed(10.0)),
                ]
                .spacing(5)
                .align_y(Alignment::Center),
            )
            .on_press(Message::ToggleEnginePicker)
            .padding([5, 10])
            .style(move |_, status| button::Style {
                background: Some(Background::Color(if matches!(status, button::Status::Hovered) {
                    p.card_hover
                } else {
                    p.pill_bg
                })),
                border: Border {
                    radius: 999.0.into(),
                    ..Border::default()
                },
                ..button::Style::default()
            });
            url_pill_row = url_pill_row.push(eng_btn);
        } else {
            let host = crate::ui::favicon_cache::extract_host(active_url).unwrap_or_default();
            let shield_on =
                self.config.privacy.adblock_enabled && self.site_prefs.shield_enabled(&host);
            let blocked_n = active
                .map(|t| crate::filter::tab_blocked_count(t.id))
                .unwrap_or(0);
            let pulse_active = self
                .shield_pulse_at
                .map(|t| t.elapsed().as_secs_f32() < 0.65)
                .unwrap_or(false);
            let shield_btn: Element<'_, Message> = if shield_on && blocked_n > 0 {
                let badge_num = if blocked_n > 99 {
                    "99+".to_string()
                } else {
                    blocked_n.to_string()
                };
                button(
                    row![
                        image(self.icons.shield.clone())
                            .width(Length::Fixed(15.0))
                            .height(Length::Fixed(15.0)),
                        text(badge_num).size(10).color(accent),
                    ]
                    .spacing(3)
                    .align_y(Alignment::Center),
                )
                .on_press(Message::ToggleSiteShieldPopover)
                .padding([3, 7])
                .style(move |_, status| button::Style {
                    background: if pulse_active || matches!(status, button::Status::Hovered) {
                        Some(Background::Color(accent_soft))
                    } else {
                        None
                    },
                    border: Border {
                        color: if pulse_active { accent } else { Color::TRANSPARENT },
                        width: if pulse_active { 1.1 } else { 0.0 },
                        radius: 8.0.into(),
                    },
                    ..button::Style::default()
                })
                .into()
            } else {
                Self::svg_btn(
                    if shield_on {
                        self.icons.shield.clone()
                    } else {
                        self.icons.shield_off.clone()
                    },
                    16.0,
                    Message::ToggleSiteShieldPopover,
                    true,
                )
            };
            url_pill_row = url_pill_row
                .push(shield_btn)
                .push(Self::svg_btn(
                    self.icons.sliders.clone(),
                    16.0,
                    Message::ToggleSitePermsPopover,
                    true,
                ));
        }
        url_pill_row = url_pill_row.push(url_input);
        if !is_start {
            let drm_playable = matches!(
                self.settings_widevine_status,
                crate::engine::widevine::WidevineStatus::Ready {
                    loaded_in_session: true,
                    ..
                }
            );
            if !drm_playable && crate::browser::external_open::is_drm_streaming_url(active_url) {
                let label = if cfg!(target_os = "windows") {
                    "Open in Edge"
                } else if cfg!(target_os = "macos") {
                    "Open in Safari"
                } else {
                    "Open in other browser"
                };
                let drm_capsule = button(text(label).size(11.5).color(accent))
                    .on_press(Message::OpenInExternalBrowser)
                    .padding([2, 9])
                    .style(move |_, status| button::Style {
                        background: Some(Background::Color(if matches!(
                            status,
                            button::Status::Hovered
                        ) {
                            Color::from_rgba(accent.r, accent.g, accent.b, 0.28)
                        } else {
                            Color::from_rgba(accent.r, accent.g, accent.b, 0.14)
                        })),
                        border: Border {
                            color: Color::from_rgba(accent.r, accent.g, accent.b, 0.55),
                            width: 1.2,
                            radius: 999.0.into(),
                        },
                        ..button::Style::default()
                    });
                url_pill_row = url_pill_row.push(drm_capsule);
            }
            if self.zoom_level.abs() > 0.01 {
                let pct = (1.2_f64.powf(self.zoom_level) * 100.0).round() as i32;
                let zoom_capsule = button(text(format!("{}%", pct)).size(11.5).color(accent))
                    .on_press(Message::ZoomReset)
                    .padding([2, 8])
                    .style(move |_, status| button::Style {
                        background: Some(Background::Color(if matches!(
                            status,
                            button::Status::Hovered
                        ) {
                            Color::from_rgba(accent.r, accent.g, accent.b, 0.28)
                        } else {
                            Color::from_rgba(accent.r, accent.g, accent.b, 0.14)
                        })),
                        border: Border {
                            color: Color::from_rgba(accent.r, accent.g, accent.b, 0.55),
                            width: 1.2,
                            radius: 999.0.into(),
                        },
                        ..button::Style::default()
                    });
                url_pill_row = url_pill_row.push(zoom_capsule);
            }
            let active_tid = active.map(|t| t.id);
            let has_pwa_candidate = active_tid
                .and_then(|tid| self.tab_pwa_candidates.get(&tid))
                .is_some();
            let installed_pwa = self.pwa_store.find_for_url(active_url);
            if installed_pwa.is_some() {
                url_pill_row = url_pill_row.push(Self::svg_btn(
                    self.icons.install_app.clone(),
                    16.0,
                    Message::TogglePwaPopover,
                    true,
                ));
            } else if has_pwa_candidate {
                let install_pill = button(
                    row![
                        image(self.icons.install_app.clone())
                            .width(Length::Fixed(14.0))
                            .height(Length::Fixed(14.0)),
                        text("Install").size(11.5).color(accent),
                    ]
                    .spacing(5)
                    .align_y(Alignment::Center),
                )
                .on_press(Message::TogglePwaPopover)
                .padding([2, 8])
                .style(move |_, status| button::Style {
                    background: Some(Background::Color(if matches!(
                        status,
                        button::Status::Hovered
                    ) {
                        Color::from_rgba(accent.r, accent.g, accent.b, 0.26)
                    } else {
                        Color::from_rgba(accent.r, accent.g, accent.b, 0.13)
                    })),
                    border: Border {
                        color: Color::from_rgba(accent.r, accent.g, accent.b, 0.50),
                        width: 1.1,
                        radius: 999.0.into(),
                    },
                    ..button::Style::default()
                });
                url_pill_row = url_pill_row.push(install_pill);
            }
            if crate::browser::video_download::detect_video_site(&active_url).is_some() {
                url_pill_row = url_pill_row.push(Self::svg_btn(
                    self.icons.video_download.clone(),
                    16.0,
                    Message::ToggleVideoDownloadPopover,
                    true,
                ));
            }
            if crate::browser::reader::is_reader_eligible_url(&active_url) {
                url_pill_row = url_pill_row.push(Self::svg_btn(
                    self.icons.reader.clone(),
                    16.0,
                    Message::ToggleReaderMode,
                    true,
                ));
            }
            url_pill_row = url_pill_row
                .push(Self::svg_btn(
                    self.icons.translate.clone(),
                    16.0,
                    Message::ToggleTranslatePopover,
                    true,
                ))
                .push(Self::svg_btn(
                    if is_bookmarked {
                        self.icons.star_filled.clone()
                    } else {
                        self.icons.star.clone()
                    },
                    16.0,
                    Message::ToggleBookmarkPopover,
                    true,
                ));
        }

        if let Some(cp) = active
            .and_then(|t| t.container_id.as_deref())
            .and_then(|cid| self.config.tabs.containers.iter().find(|c| c.id == cid))
        {
            let col = icons::parse_hex_color(&cp.color_hex);
            let badge = container(
                row![
                    image(icons::icon_handle_colored(
                        icons::container_icon_svg(&cp.icon),
                        &cp.color_hex,
                        13,
                    ))
                    .width(Length::Fixed(13.0))
                    .height(Length::Fixed(13.0)),
                    text(cp.name.clone()).size(11.5).color(col),
                ]
                .spacing(5)
                .align_y(Alignment::Center),
            )
            .padding([3, 8])
            .style(move |_| container::Style {
                border: Border {
                    color: col,
                    width: 1.0,
                    radius: 99.0.into(),
                },
                ..container::Style::default()
            });
            url_pill_row = url_pill_row.push(badge);
        }

        let url_focused = self.url_focused;
        let url_pill = mouse_area(
            container(url_pill_row)
                .padding([1, 8])
                .width(Length::FillPortion(3))
                .style(move |_| container::Style {
                    background: if is_horizontal {
                        Some(Background::Color(p.input_bg))
                    } else {
                        None
                    },
                    border: Border {
                        color: if url_focused {
                            accent
                        } else {
                            Color::TRANSPARENT
                        },
                        width: if url_focused { 1.4 } else { 0.0 },
                        radius: 999.0.into(),
                    },
                    ..container::Style::default()
                }),
        )
        .on_press(Message::UrlBarFocused)
        .on_right_press(Message::OpenChromeMenu(ChromeContextMenu::UrlBar));

        let drag_spacer_l = mouse_area(Space::new().width(Length::FillPortion(1)).height(Length::Fixed(30.0)))
            .on_press(Message::DragWindow)
            .on_right_press(Message::OpenChromeMenu(ChromeContextMenu::Topbar));
        let drag_spacer_r = mouse_area(Space::new().width(Length::FillPortion(1)).height(Length::Fixed(30.0)))
            .on_press(Message::DragWindow)
            .on_right_press(Message::OpenChromeMenu(ChromeContextMenu::Topbar));

        let dl_active_entries: Vec<_> = self
            .downloads
            .entries
            .iter()
            .filter(|d| d.status == crate::storage::DownloadStatus::InProgress)
            .collect();
        let dl_anim_state = if self
            .dl_anim_started_at
            .is_some_and(|t| t > std::time::Instant::now())
        {
            // The file icon is still flying here; the button stays as it is until it lands.
            None
        } else if let Some(started) = self.dl_anim_started_at {
            let elapsed = started.elapsed().as_secs_f32();
            if elapsed < 0.45 {
                Some(crate::ui::loading::DownloadIconAnim::DropIn(elapsed / 0.45))
            } else if !dl_active_entries.is_empty() {
                let total: u64 = dl_active_entries.iter().map(|d| d.total_bytes).sum();
                let recv: u64 = dl_active_entries.iter().map(|d| d.received_bytes).sum();
                let frac = if total > 0 {
                    Some((recv as f32 / total as f32).clamp(0.0, 1.0))
                } else {
                    None
                };
                Some(crate::ui::loading::DownloadIconAnim::InProgress(frac))
            } else {
                None
            }
        } else if !dl_active_entries.is_empty() {
            let total: u64 = dl_active_entries.iter().map(|d| d.total_bytes).sum();
            let recv: u64 = dl_active_entries.iter().map(|d| d.received_bytes).sum();
            let frac = if total > 0 {
                Some((recv as f32 / total as f32).clamp(0.0, 1.0))
            } else {
                None
            };
            Some(crate::ui::loading::DownloadIconAnim::InProgress(frac))
        } else {
            None
        }
        .or_else(|| {
            let now = std::time::Instant::now();
            let landing = self.dl_anim_started_at.unwrap_or(now);
            if landing > now {
                return None;
            }
            // A quick download can finish while its icon is still flying; show the check
            // only after the icon has landed.
            let done_at = self.dl_completed_at?.max(landing);
            let age = done_at.elapsed().as_secs_f32();
            if age < 3.2 {
                Some(crate::ui::loading::DownloadIconAnim::Completed(age))
            } else {
                None
            }
        });

        let accent = self.ui_accent();
        let accent_soft = self.ui_accent_soft();
        let dl_pop_open = self.downloads_popover_open;
        let dl_btn: Element<'_, Message> = if let Some(anim) = dl_anim_state {
            button(
                container(crate::ui::loading::DownloadRingCanvas::view(anim))
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .center_x(Length::Fill)
                    .center_y(Length::Fill),
            )
            .on_press(Message::ToggleDownloadsPopover)
            .padding(0)
            .width(Length::Fixed(34.0))
            .height(Length::Fixed(30.0))
            .style(move |_, status| button::Style {
                background: Some(Background::Color(if dl_pop_open {
                    accent_soft
                } else if matches!(status, button::Status::Hovered) {
                    accent_soft
                } else {
                    Color::from_rgba(accent.r, accent.g, accent.b, 0.08)
                })),
                border: Border {
                    color: if dl_pop_open {
                        accent
                    } else {
                        Color::TRANSPARENT
                    },
                    width: if dl_pop_open { 1.2 } else { 0.0 },
                    radius: 8.0.into(),
                },
                ..button::Style::default()
            })
            .into()
        } else {
            Self::svg_btn(
                self.icons.download.clone(),
                15.0,
                Message::ToggleDownloadsPopover,
                true,
            )
        };

        let dl_btn: Element<'_, Message> = iced::widget::stack![
            dl_btn,
            crate::ui::loading::DownloadButtonProbe::view()
        ]
        .into();
        let dl_btn: Element<'_, Message> = mouse_area(dl_btn)
            .on_right_press(Message::OpenChromeMenu(ChromeContextMenu::DownloadBtn))
            .into();

        let eco_btn = Self::svg_btn(
            self.icons.bolt.clone(),
            15.0,
            Message::ToggleEcoPopover,
            true,
        );

        let update_pill: Option<Element<'_, Message>> = match &self.update_status {
            crate::browser::updater::UpdateStatus::Ready(pending) => {
                let label = format!("Update v{}", pending.version);
                Some(
                    button(text(label).size(11.5).color(accent))
                        .on_press(Message::ToggleAppMenu)
                        .padding([3, 9])
                        .style(move |_, status| button::Style {
                            background: Some(Background::Color(Color::from_rgba(
                                accent.r,
                                accent.g,
                                accent.b,
                                if matches!(status, button::Status::Hovered) {
                                    0.24
                                } else {
                                    0.15
                                },
                            ))),
                            border: Border {
                                color: Color::from_rgba(accent.r, accent.g, accent.b, 0.55),
                                width: 1.0,
                                radius: 999.0.into(),
                            },
                            ..button::Style::default()
                        })
                        .into(),
                )
            }
            crate::browser::updater::UpdateStatus::Available(info) => {
                let label = format!("v{}", info.version);
                Some(
                    button(text(label).size(11.0).color(accent))
                        .on_press(Message::OpenInternalPage("ixo://settings".to_string()))
                        .padding([3, 8])
                        .style(move |_, status| button::Style {
                            background: Some(Background::Color(Color::from_rgba(
                                accent.r,
                                accent.g,
                                accent.b,
                                if matches!(status, button::Status::Hovered) {
                                    0.20
                                } else {
                                    0.11
                                },
                            ))),
                            border: Border {
                                color: Color::from_rgba(accent.r, accent.g, accent.b, 0.42),
                                width: 1.0,
                                radius: 999.0.into(),
                            },
                            ..button::Style::default()
                        })
                        .into(),
                )
            }
            // A background download used to show nothing until it finished, so users thought
            // the auto-updater was not running. Show its progress in the same small pill.
            crate::browser::updater::UpdateStatus::Downloading {
                downloaded, total, ..
            } => {
                let label = if *total > 0 {
                    format!("Updating {}%", (downloaded.saturating_mul(100) / total).min(100))
                } else {
                    "Updating…".to_string()
                };
                Some(Self::update_progress_pill(label, accent))
            }
            crate::browser::updater::UpdateStatus::Verifying { .. } => {
                Some(Self::update_progress_pill("Verifying update".to_string(), accent))
            }
            _ => None,
        };

        let mut bar = row![
            Self::svg_btn(self.icons.sidebar.clone(), 16.0, Message::ToggleSidebar, true),
            Self::svg_btn(
                if can_back {
                    self.icons.back_on.clone()
                } else {
                    self.icons.back_off.clone()
                },
                16.0,
                Message::GoBack,
                can_back,
            ),
            Self::svg_btn(
                if can_fwd {
                    self.icons.fwd_on.clone()
                } else {
                    self.icons.fwd_off.clone()
                },
                16.0,
                Message::GoForward,
                can_fwd,
            ),
            Self::svg_btn(
                if is_loading {
                    self.icons.close.clone()
                } else {
                    self.icons.reload.clone()
                },
                15.0,
                Message::StopOrReload,
                true,
            ),
            drag_spacer_l,
            url_pill,
            drag_spacer_r,
        ]
        .spacing(4)
        .align_y(Alignment::Center)
        .padding(if is_horizontal {
            iced::Padding {
                top: 3.0,
                right: 8.0,
                bottom: 3.0,
                left: 10.0,
            }
        } else {
            iced::Padding {
                top: 3.0,
                right: 8.0,
                bottom: 3.0,
                left: 8.0,
            }
        });
        if self.config.sidebar.utilities_in_topbar {
            let top_util_btn = |icon: image::Handle, active: bool, msg: Message| -> Element<'_, Message> {
                button(
                    container(image(icon).width(Length::Fixed(15.0)).height(Length::Fixed(15.0)))
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .center_x(Length::Fill)
                        .center_y(Length::Fill),
                )
                .on_press(msg)
                .padding(0)
                .width(Length::Fixed(30.0))
                .height(Length::Fixed(30.0))
                .style(move |_, status| button::Style {
                    background: if active {
                        Some(Background::Color(accent_soft))
                    } else if matches!(status, button::Status::Hovered) {
                        Some(Background::Color(p.hover_overlay))
                    } else {
                        None
                    },
                    border: Border {
                        color: if active { accent } else { Color::TRANSPARENT },
                        width: if active { 1.0 } else { 0.0 },
                        radius: 8.0.into(),
                    },
                    ..button::Style::default()
                })
                .into()
            };
            if self.config.sidebar.show_ai {
                bar = bar.push(top_util_btn(
                    self.icons.ai.clone(),
                    self.active_drawer == ActiveDrawer::Ai,
                    Message::ToggleAiDrawer,
                ));
            }
            if self.config.sidebar.show_reminders {
                bar = bar.push(top_util_btn(
                    self.icons.reminders.clone(),
                    self.active_drawer == ActiveDrawer::Reminders,
                    Message::ToggleRemindersDrawer,
                ));
            }
            if self.config.sidebar.show_scratchpad {
                bar = bar.push(top_util_btn(
                    self.icons.scratchpad.clone(),
                    self.active_drawer == ActiveDrawer::Scratchpad,
                    Message::ToggleScratchpadDrawer,
                ));
            }
        }
        bar = bar.push(eco_btn).push(dl_btn);
        // On a Chrome Web Store extension page, offer to add it to Ixo (the store's own
        // button only works in Google Chrome).
        if let Some(store_id) = self
            .tabs
            .active_tab()
            .and_then(|t| crate::browser::extensions::web_store_detail_id(&t.url))
        {
            let installed = self.extensions_list.iter().any(|e| e.id == store_id);
            let adding = self.extensions_installing.as_deref() == Some(store_id.as_str());
            let label = if installed {
                "Added to Ixo"
            } else if adding {
                "Adding to Ixo…"
            } else {
                "Add to Ixo"
            };
            let mut pill = button(text(label).size(11.0).color(accent))
                .padding([3, 8])
                .style(move |_, status| button::Style {
                    background: Some(Background::Color(Color::from_rgba(
                        accent.r,
                        accent.g,
                        accent.b,
                        if matches!(status, button::Status::Hovered) {
                            0.20
                        } else {
                            0.11
                        },
                    ))),
                    border: Border {
                        color: Color::from_rgba(accent.r, accent.g, accent.b, 0.42),
                        width: 1.0,
                        radius: 999.0.into(),
                    },
                    ..button::Style::default()
                });
            if installed {
                pill = pill.on_press(Message::OpenInternalPage("ixo://extensions".to_string()));
            } else if self.extensions_installing.is_none() {
                pill = pill.on_press(Message::AddCurrentStorePageExtension);
            }
            bar = bar.push(pill);
        }
        if let Some(pill) = update_pill {
            bar = bar.push(pill);
        }
        if crate::storage::is_private_mode() {
            let priv_text = if p.is_light {
                Color::from_rgb(0.494, 0.133, 0.808) // #7e22ce
            } else {
                Color::from_rgb(0.753, 0.518, 0.988) // #c084fc
            };
            let priv_bg = if p.is_light {
                Color::from_rgba(0.576, 0.200, 0.918, 0.12)
            } else {
                Color::from_rgba(0.659, 0.333, 0.969, 0.16)
            };
            let priv_border = Color::from_rgba(0.659, 0.333, 0.969, 0.45);
            let priv_pill = container(
                text("Private")
                    .size(11.0)
                    .font(iced::Font {
                        weight: iced::font::Weight::Semibold,
                        ..iced::Font::DEFAULT
                    })
                    .color(priv_text),
            )
            .padding([3, 9])
            .style(move |_| container::Style {
                background: Some(Background::Color(priv_bg)),
                border: Border {
                    color: priv_border,
                    width: 1.0,
                    radius: 999.0.into(),
                },
                ..container::Style::default()
            });
            bar = bar.push(priv_pill);
        }
        bar = bar.push(Self::svg_btn(
            self.icons.menu.clone(),
            15.0,
            Message::ToggleAppMenu,
            true,
        ));

        if !is_horizontal {
            bar = bar
                .push(Self::svg_btn(
                    self.icons.minimize.clone(),
                    13.0,
                    Message::MinimizeWindow,
                    true,
                ))
                .push(Self::svg_btn(
                    self.icons.maximize.clone(),
                    12.0,
                    Message::ToggleMaximizeWindow,
                    true,
                ))
                .push(Self::svg_btn(
                    self.icons.close.clone(),
                    13.0,
                    Message::CloseWindow,
                    true,
                ));
        }

        let topbar_bg = if is_horizontal { p.slate } else { p.chrome };

        mouse_area(
            container(bar)
                .width(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(topbar_bg)),
                    ..container::Style::default()
                }),
        )
        .on_right_press(Message::OpenChromeMenu(ChromeContextMenu::Topbar))
        .into()
    }

    pub(super) fn view_bookmarks_toolbar(&self) -> Option<Element<'_, Message>> {
        let is_start = self
            .tabs
            .active_tab()
            .map(|t| is_internal_page(&t.url))
            .unwrap_or(true);
        if !is_start || !self.config.general.show_bookmarks_bar {
            return None;
        }
        let folders = self.bookmarks.child_folders("Bookmarks Toolbar");
        let items: Vec<_> = self
            .bookmarks
            .entries
            .iter()
            .filter(|b| b.folder == "Bookmarks Toolbar" && !b.is_separator())
            .collect();
        if folders.is_empty() && items.is_empty() {
            return None;
        }

        let accent = self.ui_accent();
        let accent_soft = self.ui_accent_soft();
        let p = self.palette();
        let bm_tint = if p.is_light {
            p.text
        } else {
            Color::from_rgb(
                (accent.r + 0.35).min(1.0),
                (accent.g + 0.35).min(1.0),
                (accent.b + 0.35).min(1.0),
            )
        };
        let mut bar = row![].spacing(6).align_y(Alignment::Center).padding([4, 12]);
        for folder in folders {
            let label = BookmarkStore::folder_display_name(&folder).to_string();
            let f_open = folder.clone();
            let btn = button(
                row![
                    image(self.icons.folder.clone())
                        .width(Length::Fixed(14.0))
                        .height(Length::Fixed(14.0)),
                    text(label).size(12).color(bm_tint),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .on_press(Message::OpenBookmarkFolderMenu(f_open))
            .padding([4, 8])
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
            });
            bar = bar.push(btn);
        }

        for bm in items {
            let u = bm.url.clone();
            let title = if bm.title.chars().count() > 22 {
                format!("{}…", bm.title.chars().take(21).collect::<String>())
            } else {
                bm.title.clone()
            };
            let btn = button(
                row![
                    self.tab_visual(&bm.url, false, 14.0),
                    text(title).size(12).color(bm_tint),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .on_press(Message::OpenShortcut(u))
            .padding([4, 8])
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
            });
            bar = bar.push(btn);
        }

        Some(
            container(bar)
                .width(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(p.chrome)),
                    ..container::Style::default()
                })
                .into(),
        )
    }

    pub(super) fn view_sidebar(&self) -> Option<Element<'_, Message>> {
        if self.sidebar_width < 1.0 && self.sidebar_anim.is_none() {
            return None;
        }
        let width = self.sidebar_width.max(1.0);
        let active_id = self.tabs.active_tab_id;
        let accent = self.ui_accent();
        let accent_soft = self.ui_accent_soft();
        let p = self.palette();

        if self.config.tabs.tab_layout == TabLayout::Horizontal {
            let tool_btn =
                |handle: image::Handle, active: bool, msg: Message| -> Element<'_, Message> {
                    button(
                        container(
                            image(handle)
                                .width(Length::Fixed(16.0))
                                .height(Length::Fixed(16.0)),
                        )
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .center_x(Length::Fill)
                        .center_y(Length::Fill),
                    )
                    .on_press(msg)
                    .padding(0)
                    .width(Length::Fixed(34.0))
                    .height(Length::Fixed(34.0))
                    .style(move |_, status| button::Style {
                        background: if active {
                            Some(Background::Color(Color::from_rgba(
                                accent.r, accent.g, accent.b, 0.14,
                            )))
                        } else if matches!(status, button::Status::Hovered) {
                            Some(Background::Color(accent_soft))
                        } else {
                            None
                        },
                        border: Border {
                            color: if active { accent } else { Color::TRANSPARENT },
                            width: if active { 1.4 } else { 0.0 },
                            radius: 99.0.into(),
                        },
                        ..button::Style::default()
                    })
                    .into()
                };

            let mut top_tools = column![]
                .spacing(6)
                .align_x(Alignment::Center)
                .width(Length::Fill);
            if self.config.sidebar.compact_tools_menu {
                top_tools = top_tools.push(tool_btn(
                    self.icons.sliders.clone(),
                    self.tools_popover_open,
                    Message::ToggleToolsPopover,
                ));
            } else {
                if self.config.sidebar.show_bookmarks {
                    top_tools = top_tools.push(tool_btn(
                        if self.active_drawer == ActiveDrawer::Bookmarks {
                            self.icons.star_filled.clone()
                        } else {
                            self.icons.star.clone()
                        },
                        self.active_drawer == ActiveDrawer::Bookmarks,
                        Message::ToggleBookmarksDrawer,
                    ));
                }
                if self.config.sidebar.show_history {
                    top_tools = top_tools.push(tool_btn(
                        self.icons.history.clone(),
                        self.active_drawer == ActiveDrawer::History,
                        Message::ToggleHistoryDrawer,
                    ));
                }
                if self.config.sidebar.show_passwords {
                    top_tools = top_tools.push(tool_btn(
                        self.icons.key.clone(),
                        self.active_drawer == ActiveDrawer::Passwords,
                        Message::TogglePasswordsDrawer,
                    ));
                }
                if self.config.sidebar.show_downloads {
                    top_tools = top_tools.push(tool_btn(
                        self.icons.download.clone(),
                        false,
                        Message::OpenInternalPage("ixo://downloads".to_string()),
                    ));
                }
                if self.config.sidebar.show_scratchpad && !self.config.sidebar.utilities_in_topbar {
                    top_tools = top_tools.push(tool_btn(
                        self.icons.scratchpad.clone(),
                        self.active_drawer == ActiveDrawer::Scratchpad,
                        Message::ToggleScratchpadDrawer,
                    ));
                }
            }
            if !self.config.sidebar.utilities_in_topbar {
                if self.config.sidebar.show_ai {
                    top_tools = top_tools.push(tool_btn(
                        self.icons.ai.clone(),
                        self.active_drawer == ActiveDrawer::Ai,
                        Message::ToggleAiDrawer,
                    ));
                }
                if self.config.sidebar.show_reminders {
                    top_tools = top_tools.push(tool_btn(
                        self.icons.reminders.clone(),
                        self.active_drawer == ActiveDrawer::Reminders,
                        Message::ToggleRemindersDrawer,
                    ));
                }
            }
            for (idx, wp) in self.config.web_panels.iter().enumerate() {
                let icon_h = self
                    .favicons
                    .get_cached_handle(&wp.url)
                    .unwrap_or_else(|| self.icons.globe.clone());
                top_tools = top_tools.push(
                    mouse_area(tool_btn(
                        icon_h,
                        self.active_drawer == ActiveDrawer::WebPanel(idx),
                        Message::ToggleWebPanel(idx),
                    ))
                    .on_right_press(Message::OpenWebPanelMenu(idx)),
                );
            }
            top_tools = top_tools.push(tool_btn(
                self.icons.web_panels.clone(),
                self.active_drawer == ActiveDrawer::AddWebPanel,
                Message::ToggleAddWebPanel,
            ));

            let gear_btn = tool_btn(
                self.icons.settings.clone(),
                self.active_drawer == ActiveDrawer::Customize,
                Message::ToggleCustomizeDrawer,
            );

            let rail = column![
                top_tools,
                mouse_area(Space::new().width(Length::Fill).height(Length::Fill))
                    .on_right_press(Message::OpenChromeMenu(ChromeContextMenu::SidebarEmpty)),
                gear_btn,
            ]
            .spacing(6)
            .align_x(Alignment::Center)
            .width(Length::Fill)
            .padding([8, 0]);

            return Some(
                container(rail)
                    .width(Length::Fixed(width))
                    .height(Length::Fill)
                    .style(move |_| container::Style {
                        background: Some(Background::Color(p.slate)),
                        ..container::Style::default()
                    })
                    .into(),
            );
        }

        let is_compact = self.sidebar_width < 110.0;
        let dragged_tid = if self.drag_active {
            self.dragging_tab.map(|(id, _, _)| id)
        } else {
            None
        };

        let active_ws_id = self.tabs.active_workspace_id.as_str();
        let pinned: Vec<_> = self
            .tabs
            .tabs
            .iter()
            .filter(|t| t.workspace_id == active_ws_id && t.is_pinned)
            .collect();
        let regular: Vec<_> = self
            .tabs
            .tabs
            .iter()
            .filter(|t| t.workspace_id == active_ws_id && !t.is_pinned)
            .collect();

        let mut list = column![].spacing(4);

        if !pinned.is_empty() {
            if is_compact {
                for tab in &pinned {
                    let is_active = active_id == Some(tab.id);
                    let tid = tab.id;
                    if dragged_tid == Some(tid) {
                        let slot = container(Space::new().width(Length::Fill).height(Length::Fixed(34.0)))
                            .width(Length::Fill)
                            .height(Length::Fixed(34.0))
                            .style(move |_| container::Style {
                                background: Some(Background::Color(Color::from_rgba(
                                    accent.r, accent.g, accent.b, 0.07,
                                ))),
                                border: Border {
                                    color: Color::from_rgba(accent.r, accent.g, accent.b, 0.35),
                                    width: 1.0,
                                    radius: 10.0.into(),
                                },
                                ..container::Style::default()
                            });
                        list = list.push(slot);
                        continue;
                    }
                    let is_logo_tab =
                        tab.url.is_empty() || tab.url == "about:blank" || tab.url == "ixo://start";
                    let pin_sz = if is_logo_tab { 22.0 } else { 16.0 };
                    let star_col = self.wake_star_color(tab);
                    let icon_box = container(self.tab_visual(&tab.url, tab.is_loading, pin_sz))
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .center_x(Length::Fill)
                        .center_y(Length::Fill);
                    let pin_content: Element<'_, Message> = if let Some(col) = star_col {
                        stack![
                            icon_box,
                            container(text("★").size(11.5).color(col))
                                .width(Length::Fill)
                                .height(Length::Fill)
                                .align_x(iced::alignment::Horizontal::Right)
                                .align_y(iced::alignment::Vertical::Bottom)
                                .padding([1, 3]),
                        ]
                        .into()
                    } else {
                        icon_box.into()
                    };
                    let btn = mouse_area(
                        button(pin_content)
                        .on_press(Message::SwitchTab(tid))
                        .padding(0)
                        .width(Length::Fill)
                        .height(Length::Fixed(34.0))
                        .style(move |_theme, status| button::Style {
                            background: if is_active {
                                Some(Background::Color(p.card))
                            } else if matches!(status, button::Status::Hovered) {
                                Some(Background::Color(accent_soft))
                            } else {
                                None
                            },
                            border: Border {
                                color: if is_active { accent } else { Color::TRANSPARENT },
                                width: if is_active { 1.4 } else { 0.0 },
                                radius: 10.0.into(),
                            },
                            ..button::Style::default()
                        }),
                    )
                    .on_enter(Message::HoverTab(Some(tid)))
                    .on_exit(Message::HoverTabExit(tid))
                    .on_right_press(Message::OpenTabMenu(tid));
                    list = list.push(btn);
                }
            } else {
                let mut pin_row = row![].spacing(6);
                for tab in &pinned {
                    let is_active = active_id == Some(tab.id);
                    let tid = tab.id;
                    if dragged_tid == Some(tid) {
                        let slot = container(Space::new().width(Length::Fill).height(Length::Fixed(34.0)))
                            .width(Length::Fill)
                            .height(Length::Fixed(34.0))
                            .style(move |_| container::Style {
                                background: Some(Background::Color(Color::from_rgba(
                                    accent.r, accent.g, accent.b, 0.07,
                                ))),
                                border: Border {
                                    color: Color::from_rgba(accent.r, accent.g, accent.b, 0.35),
                                    width: 1.0,
                                    radius: 10.0.into(),
                                },
                                ..container::Style::default()
                            });
                        pin_row = pin_row.push(slot);
                        continue;
                    }
                    let is_logo_tab =
                        tab.url.is_empty() || tab.url == "about:blank" || tab.url == "ixo://start";
                    let pin_sz = if is_logo_tab { 22.0 } else { 16.0 };
                    let star_col = self.wake_star_color(tab);
                    let icon_box = container(self.tab_visual(&tab.url, tab.is_loading, pin_sz))
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .center_x(Length::Fill)
                        .center_y(Length::Fill);
                    let pin_content: Element<'_, Message> = if let Some(col) = star_col {
                        stack![
                            icon_box,
                            container(text("★").size(11.5).color(col))
                                .width(Length::Fill)
                                .height(Length::Fill)
                                .align_x(iced::alignment::Horizontal::Right)
                                .align_y(iced::alignment::Vertical::Bottom)
                                .padding([1, 4]),
                        ]
                        .into()
                    } else {
                        icon_box.into()
                    };
                    let btn = mouse_area(
                        button(pin_content)
                        .on_press(Message::SwitchTab(tid))
                        .padding(0)
                        .width(Length::Fill)
                        .height(Length::Fixed(34.0))
                        .style(move |_theme, status| button::Style {
                            background: Some(Background::Color(if is_active {
                                p.card
                            } else if matches!(status, button::Status::Hovered) {
                                accent_soft
                            } else {
                                p.surface
                            })),
                            border: Border {
                                color: if is_active { accent } else { p.border },
                                width: if is_active { 1.4 } else { 1.0 },
                                radius: 10.0.into(),
                            },
                            ..button::Style::default()
                        }),
                    )
                    .on_enter(Message::HoverTab(Some(tid)))
                    .on_exit(Message::HoverTabExit(tid))
                    .on_right_press(Message::OpenTabMenu(tid));
                    pin_row = pin_row.push(btn);
                }
                list = list.push(pin_row);
            }

            // Sleek 2px thin Accent divider
            let divider_line = container(Space::new().width(Length::Fill).height(Length::Fixed(2.0))).style(move |_| {
                container::Style {
                    background: Some(Background::Color(Color::from_rgba(
                        accent.r, accent.g, accent.b, 0.72,
                    ))),
                    border: Border {
                        radius: 2.0.into(),
                        ..Border::default()
                    },
                    ..container::Style::default()
                }
            });
            list = list.push(container(divider_line).padding([6, 4]));
        }

        for tab in regular {
            let is_active = active_id == Some(tab.id);
            let is_split = self.split_tab_id == Some(tab.id);
            let is_hovered = self.hovered_tab == Some(tab.id);
            let tid = tab.id;
            let star_col = self.wake_star_color(tab);
            let container_profile = tab.container_id.as_deref().and_then(|cid| {
                self.config.tabs.containers.iter().find(|c| c.id == cid)
            });
            let base_chars = ((self.sidebar_width - 96.0) / 7.2).floor().clamp(8.0, 44.0) as usize;
            let mem_label_chars = if tab.mem_bytes > 0 { 7 } else { 0 };
            let star_chars = if star_col.is_some() { 2 } else { 0 };
            let max_title_chars = if tab.is_audio_playing || tab.is_muted {
                base_chars.saturating_sub(4 + mem_label_chars + star_chars).max(6)
            } else {
                base_chars.saturating_sub(mem_label_chars + star_chars).max(6)
            };
            let short_title = if tab.title.chars().count() > max_title_chars {
                format!(
                    "{}…",
                    tab.title
                        .chars()
                        .take(max_title_chars.saturating_sub(1))
                        .collect::<String>()
                )
            } else {
                tab.title.clone()
            };

            let is_logo_tab =
                tab.url.is_empty() || tab.url == "about:blank" || tab.url == "ixo://start";
            let tab_icon = if is_logo_tab {
                self.tab_visual(&tab.url, tab.is_loading, if is_compact { 26.0 } else { 20.0 })
            } else {
                self.tab_visual(&tab.url, tab.is_loading, 16.0)
            };

            if is_compact {
                if dragged_tid == Some(tid) {
                    let slot = container(Space::new().width(Length::Fill).height(Length::Fixed(40.0)))
                        .width(Length::Fill)
                        .height(Length::Fixed(40.0))
                        .style(move |_| container::Style {
                            background: Some(Background::Color(Color::from_rgba(
                                accent.r, accent.g, accent.b, 0.07,
                            ))),
                            border: Border {
                                color: Color::from_rgba(accent.r, accent.g, accent.b, 0.35),
                                width: 1.0,
                                radius: 11.0.into(),
                            },
                            ..container::Style::default()
                        });
                    list = list.push(slot);
                    continue;
                }
                let base_btn = button(
                    container(tab_icon)
                        .center_x(Length::Fill)
                        .center_y(Length::Fill),
                )
                .on_press(Message::SwitchTab(tid))
                .padding([8, 0])
                .width(Length::Fill)
                .height(Length::Fixed(40.0))
                .style(move |_theme, status| {
                    let bg = if is_active || is_split {
                        Some(Background::Color(Color::from_rgba(
                            accent.r, accent.g, accent.b, 0.10,
                        )))
                    } else if is_hovered || matches!(status, button::Status::Hovered) {
                        Some(Background::Color(accent_soft))
                    } else {
                        None
                    };
                    button::Style {
                        background: bg,
                        text_color: if tab.state == TabState::Sleeping {
                            p.text_muted
                        } else {
                            p.text
                        },
                        border: Border {
                            color: if is_active {
                                accent
                            } else if is_split {
                                Color::from_rgba(accent.r, accent.g, accent.b, 0.55)
                            } else {
                                Color::TRANSPARENT
                            },
                            width: if is_active || is_split { 1.5 } else { 0.0 },
                            radius: 11.0.into(),
                        },
                        ..button::Style::default()
                    }
                });

                let mut compact_layers = stack![base_btn];
                if let Some(cp) = container_profile {
                    let c_col = icons::parse_hex_color(&cp.color_hex);
                    let dot = container(
                        container(Space::new().width(Length::Fixed(6.0)).height(Length::Fixed(6.0))).style(
                            move |_| container::Style {
                                background: Some(Background::Color(c_col)),
                                border: Border {
                                    radius: 99.0.into(),
                                    ..Border::default()
                                },
                                ..container::Style::default()
                            },
                        ),
                    )
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .align_x(iced::alignment::Horizontal::Right)
                    .align_y(iced::alignment::Vertical::Top)
                    .padding([3, 3]);
                    compact_layers = compact_layers.push(dot);
                }
                if tab.is_audio_playing || tab.is_muted {
                    let audio_icon = if tab.is_muted {
                        self.icons.volume_muted.clone()
                    } else {
                        self.icons.volume.clone()
                    };
                    let is_muted = tab.is_muted;
                    let audio_badge = container(
                        button(
                            image(audio_icon)
                                .width(Length::Fixed(10.0))
                                .height(Length::Fixed(10.0)),
                        )
                        .on_press(Message::ToggleMuteTab(tid))
                        .padding(3)
                        .style(move |_, status| button::Style {
                            background: Some(Background::Color(if matches!(
                                status,
                                button::Status::Hovered
                            ) {
                                ACCENT_SOFT
                            } else {
                                p.menu
                            })),
                            border: Border {
                                color: if is_muted {
                                    p.border_strong
                                } else {
                                    ACCENT
                                },
                                width: 1.2,
                                radius: 99.0.into(),
                            },
                            ..button::Style::default()
                        }),
                    )
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .align_x(iced::alignment::Horizontal::Right)
                    .align_y(iced::alignment::Vertical::Bottom)
                    .padding([1, 1]);
                    compact_layers = compact_layers.push(audio_badge);
                }
                if let Some(col) = star_col {
                    let has_audio_badge = tab.is_audio_playing || tab.is_muted;
                    let star_badge = container(text("★").size(11.5).color(col))
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .align_x(if has_audio_badge {
                            iced::alignment::Horizontal::Left
                        } else {
                            iced::alignment::Horizontal::Right
                        })
                        .align_y(iced::alignment::Vertical::Bottom)
                        .padding([2, 4]);
                    compact_layers = compact_layers.push(star_badge);
                }
                if is_hovered {
                    let close_badge = container(
                        button(
                            image(self.icons.close.clone())
                                .width(Length::Fixed(8.0))
                                .height(Length::Fixed(8.0)),
                        )
                        .on_press(Message::CloseTab(tid))
                        .padding(3)
                        .style(move |_, status| button::Style {
                            background: Some(Background::Color(if matches!(
                                status,
                                button::Status::Hovered
                            ) {
                                ACCENT
                            } else {
                                p.menu
                            })),
                            border: Border {
                                color: ACCENT,
                                width: 1.3,
                                radius: 99.0.into(),
                            },
                            ..button::Style::default()
                        }),
                    )
                    .width(Length::Fill)
                    .align_x(iced::alignment::Horizontal::Left)
                    .padding([1, 1]);
                    compact_layers = compact_layers.push(close_badge);
                }
                let compact_el: Element<'_, Message> = compact_layers.into();

                let mut compact_ma = mouse_area(compact_el)
                    .on_enter(Message::HoverTab(Some(tid)))
                    .on_exit(Message::HoverTabExit(tid))
                    .on_right_press(Message::OpenTabMenu(tid));
                if self.config.tabs.middle_click_close {
                    compact_ma = compact_ma.on_middle_press(Message::CloseTab(tid));
                }
                list = list.push(compact_ma);
            } else {
                if dragged_tid == Some(tid) {
                    let slot = container(Space::new().width(Length::Fill).height(Length::Fixed(34.0)))
                        .width(Length::Fill)
                        .height(Length::Fixed(34.0))
                        .style(move |_| container::Style {
                            background: Some(Background::Color(Color::from_rgba(
                                accent.r, accent.g, accent.b, 0.07,
                            ))),
                            border: Border {
                                color: Color::from_rgba(accent.r, accent.g, accent.b, 0.35),
                                width: 1.0,
                                radius: 8.0.into(),
                            },
                            ..container::Style::default()
                        });
                    list = list.push(slot);
                    continue;
                }
                // Expanded mode: close 'x' & audio badge sit INSIDE the tab pill!
                let mut title_row = row![tab_icon];
                if let Some(cp) = container_profile {
                    let c_col = icons::parse_hex_color(&cp.color_hex);
                    title_row = title_row.push(
                        container(Space::new().width(Length::Fixed(3.0)).height(Length::Fixed(14.0))).style(
                            move |_| container::Style {
                                background: Some(Background::Color(c_col)),
                                border: Border {
                                    radius: 2.0.into(),
                                    ..Border::default()
                                },
                                ..container::Style::default()
                            },
                        ),
                    );
                }
                title_row = title_row.push(
                    text(short_title)
                        .size(12.5)
                        .wrapping(text::Wrapping::None),
                );
                if tab.mem_bytes > 0 {
                    title_row = title_row.push(
                        text(format_mem(tab.mem_bytes))
                            .size(10.5)
                            .color(p.text_muted)
                            .wrapping(text::Wrapping::None),
                    );
                }
                let mut inner = row![
                    button(title_row.spacing(8).align_y(Alignment::Center))
                    .on_press(Message::SwitchTab(tid))
                    .padding([6, 8])
                    .width(Length::Fill)
                    .height(Length::Fixed(34.0))
                    .style(move |_, _| button::Style {
                        background: None,
                        text_color: if tab.state == TabState::Sleeping {
                            p.text_muted
                        } else {
                            p.text
                        },
                        ..button::Style::default()
                    }),
                ]
                .spacing(2)
                .align_y(Alignment::Center);

                if tab.state == TabState::Sleeping {
                    inner = inner.push(
                        container(
                            image(self.icons.moon.clone())
                                .width(Length::Fixed(12.0))
                                .height(Length::Fixed(12.0)),
                        )
                        .padding([0, 4]),
                    );
                } else if let Some(col) = star_col {
                    inner = inner.push(
                        container(
                            text("★")
                                .size(9.5)
                                .color(col)
                                .wrapping(text::Wrapping::None),
                        )
                        .padding([0, 3]),
                    );
                }

                if tab.is_audio_playing || tab.is_muted {
                    inner = inner.push(Self::svg_btn(
                        if tab.is_muted {
                            self.icons.volume_muted.clone()
                        } else {
                            self.icons.volume.clone()
                        },
                        13.0,
                        Message::ToggleMuteTab(tid),
                        true,
                    ));
                }

                if is_active || is_hovered {
                    inner = inner.push(
                        button(
                            image(self.icons.close_tab.clone())
                                .width(Length::Fixed(12.0))
                                .height(Length::Fixed(12.0)),
                        )
                        .on_press(Message::CloseTab(tid))
                        .padding([5, 6])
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
                    );
                }

                let pill = container(inner)
                    .width(Length::Fill)
                    .padding([0, 2])
                    .style(move |_| container::Style {
                        background: if is_active || is_split {
                            Some(Background::Color(p.card))
                        } else if is_hovered {
                            Some(Background::Color(accent_soft))
                        } else {
                            None
                        },
                        border: Border {
                            color: if is_active {
                                accent
                            } else if is_split {
                                Color::from_rgba(accent.r, accent.g, accent.b, 0.55)
                            } else {
                                Color::TRANSPARENT
                            },
                            width: if is_active || is_split { 1.4 } else { 0.0 },
                            radius: 8.0.into(),
                        },
                        ..container::Style::default()
                    });

                let mut pill_ma = mouse_area(pill)
                    .on_enter(Message::HoverTab(Some(tid)))
                    .on_exit(Message::HoverTabExit(tid))
                    .on_right_press(Message::OpenTabMenu(tid));
                if self.config.tabs.middle_click_close {
                    pill_ma = pill_ma.on_middle_press(Message::CloseTab(tid));
                }
                list = list.push(pill_ma);
            }
        }

        let new_tab_content: Element<'_, Message> = if is_compact {
            container(
                image(self.icons.plus.clone())
                    .width(Length::Fixed(16.0))
                    .height(Length::Fixed(16.0)),
            )
            .center_x(Length::Fill)
            .into()
        } else {
            row![
                image(self.icons.plus.clone())
                    .width(Length::Fixed(14.0))
                    .height(Length::Fixed(14.0)),
                text("New Tab").size(13)
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .into()
        };

        let new_tab_btn = button(new_tab_content)
            .on_press(Message::NewTab)
            .padding([8, 8])
            .width(Length::Fill)
            .style(move |_theme, status| button::Style {
                background: if matches!(status, button::Status::Hovered) {
                    Some(Background::Color(accent_soft))
                } else {
                    None
                },
                text_color: accent,
                border: Border {
                    radius: 8.0.into(),
                    ..Border::default()
                },
                ..button::Style::default()
            });

        list = list.push(
            mouse_area(new_tab_btn)
                .on_right_press(Message::OpenChromeMenu(ChromeContextMenu::NewTabBtn)),
        );

        let footer_btn = |handle: image::Handle, active: bool, msg: Message| -> Element<'_, Message> {
            let icon = image(handle)
                .width(Length::Fixed(16.0))
                .height(Length::Fixed(16.0));
            button(
                container(icon)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .center_x(Length::Fill)
                    .center_y(Length::Fill),
            )
            .on_press(msg)
            .padding(0)
            .width(Length::Fixed(34.0))
            .height(Length::Fixed(34.0))
            .style(move |_, status| button::Style {
                background: if active {
                    Some(Background::Color(Color::from_rgba(
                        accent.r, accent.g, accent.b, 0.12,
                    )))
                } else if matches!(status, button::Status::Hovered) {
                    Some(Background::Color(accent_soft))
                } else {
                    None
                },
                border: Border {
                    color: if active { accent } else { Color::TRANSPARENT },
                    width: if active { 1.4 } else { 0.0 },
                    radius: 99.0.into(),
                },
                ..button::Style::default()
            })
            .into()
        };

        let mut footer_btns: Vec<Element<'_, Message>> = Vec::new();
        if self.config.sidebar.compact_tools_menu {
            footer_btns.push(footer_btn(
                self.icons.sliders.clone(),
                self.tools_popover_open,
                Message::ToggleToolsPopover,
            ));
        } else {
            if self.config.sidebar.show_bookmarks {
                footer_btns.push(footer_btn(
                    if self.active_drawer == ActiveDrawer::Bookmarks {
                        self.icons.star_filled.clone()
                    } else {
                        self.icons.star.clone()
                    },
                    self.active_drawer == ActiveDrawer::Bookmarks,
                    Message::ToggleBookmarksDrawer,
                ));
            }
            if self.config.sidebar.show_history {
                footer_btns.push(footer_btn(
                    self.icons.history.clone(),
                    self.active_drawer == ActiveDrawer::History,
                    Message::ToggleHistoryDrawer,
                ));
            }
            if self.config.sidebar.show_passwords {
                footer_btns.push(footer_btn(
                    self.icons.key.clone(),
                    self.active_drawer == ActiveDrawer::Passwords,
                    Message::TogglePasswordsDrawer,
                ));
            }
            if self.config.sidebar.show_downloads {
                footer_btns.push(footer_btn(
                    self.icons.download.clone(),
                    false,
                    Message::OpenInternalPage("ixo://downloads".to_string()),
                ));
            }
            if self.config.sidebar.show_scratchpad && !self.config.sidebar.utilities_in_topbar {
                footer_btns.push(footer_btn(
                    self.icons.scratchpad.clone(),
                    self.active_drawer == ActiveDrawer::Scratchpad,
                    Message::ToggleScratchpadDrawer,
                ));
            }
        }
        if !self.config.sidebar.utilities_in_topbar {
            if self.config.sidebar.show_ai {
                footer_btns.push(footer_btn(
                    self.icons.ai.clone(),
                    self.active_drawer == ActiveDrawer::Ai,
                    Message::ToggleAiDrawer,
                ));
            }
            if self.config.sidebar.show_reminders {
                footer_btns.push(footer_btn(
                    self.icons.reminders.clone(),
                    self.active_drawer == ActiveDrawer::Reminders,
                    Message::ToggleRemindersDrawer,
                ));
            }
        }
        footer_btns.push(footer_btn(
            self.icons.settings.clone(),
            self.active_drawer == ActiveDrawer::Customize,
            Message::ToggleCustomizeDrawer,
        ));

        let footer_tools: Element<'_, Message> = if is_compact {
            column(footer_btns)
                .spacing(4)
                .align_x(Alignment::Center)
                .into()
        } else {
            row(footer_btns)
                .spacing(4)
                .align_y(Alignment::Center)
                .wrap()
                .into()
        };

        let mut panel_btns: Vec<Element<'_, Message>> = Vec::new();
        for (idx, wp) in self.config.web_panels.iter().enumerate() {
            let icon_h = self
                .favicons
                .get_cached_handle(&wp.url)
                .unwrap_or_else(|| self.icons.globe.clone());
            panel_btns.push(
                mouse_area(footer_btn(
                    icon_h,
                    self.active_drawer == ActiveDrawer::WebPanel(idx),
                    Message::ToggleWebPanel(idx),
                ))
                .on_right_press(Message::OpenWebPanelMenu(idx))
                .into(),
            );
        }
        panel_btns.push(footer_btn(
            self.icons.web_panels.clone(),
            self.active_drawer == ActiveDrawer::AddWebPanel,
            Message::ToggleAddWebPanel,
        ));
        let panel_strip: Element<'_, Message> = if is_compact {
            column(panel_btns)
                .spacing(4)
                .align_x(Alignment::Center)
                .into()
        } else {
            row(panel_btns)
                .spacing(4)
                .align_y(Alignment::Center)
                .into()
        };

        // Single clean active-workspace button placed below Settings at the bottom of the sidebar.
        // Left-click shows active Space info & quick picker (no accidental switch);
        // Right-click opens Space context menu with "View All Workspaces".
        let active_ws_btn: Option<Element<'_, Message>> = self.tabs.active_workspace().map(|ws| {
            let ws_col = icons::parse_hex_color(&ws.color_hex);
            let ws_icon = icons::icon_handle_colored(
                icons::workspace_icon_svg(&ws.icon),
                &ws.color_hex,
                16,
            );
            let cur_idx = self
                .tabs
                .workspaces
                .iter()
                .position(|w| w.id == ws.id)
                .unwrap_or(0);
            let ws_name: String = if ws.name.chars().count() > 14 {
                format!("{}…", ws.name.chars().take(13).collect::<String>())
            } else {
                ws.name.clone()
            };
            let btn: Element<'_, Message> = if is_compact {
                button(
                    container(
                        image(ws_icon)
                            .width(Length::Fixed(16.0))
                            .height(Length::Fixed(16.0)),
                    )
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .center_x(Length::Fill)
                    .center_y(Length::Fill),
                )
                .on_press(Message::ToggleWorkspacePopover)
                .padding(0)
                .width(Length::Fixed(34.0))
                .height(Length::Fixed(34.0))
                .style(move |_, status| button::Style {
                    background: Some(Background::Color(if matches!(status, button::Status::Hovered) {
                        Color::from_rgba(ws_col.r, ws_col.g, ws_col.b, 0.22)
                    } else {
                        Color::from_rgba(ws_col.r, ws_col.g, ws_col.b, 0.12)
                    })),
                    border: Border {
                        color: Color::from_rgba(ws_col.r, ws_col.g, ws_col.b, 0.55),
                        width: 1.2,
                        radius: 10.0.into(),
                    },
                    ..button::Style::default()
                })
                .into()
            } else {
                button(
                    row![
                        image(ws_icon)
                            .width(Length::Fixed(15.0))
                            .height(Length::Fixed(15.0)),
                        text(ws_name)
                            .size(12.0)
                            .color(p.text)
                            .wrapping(text::Wrapping::None),
                        Space::new().width(Length::Fill),
                        text(format!("^{}", cur_idx + 1))
                            .size(10.5)
                            .color(ws_col),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .on_press(Message::ToggleWorkspacePopover)
                .padding([6, 10])
                .width(Length::Fill)
                .style(move |_, status| button::Style {
                    background: Some(Background::Color(if matches!(status, button::Status::Hovered) {
                        Color::from_rgba(ws_col.r, ws_col.g, ws_col.b, 0.20)
                    } else {
                        Color::from_rgba(ws_col.r, ws_col.g, ws_col.b, 0.10)
                    })),
                    border: Border {
                        color: Color::from_rgba(ws_col.r, ws_col.g, ws_col.b, 0.45),
                        width: 1.1,
                        radius: 9.0.into(),
                    },
                    ..button::Style::default()
                })
                .into()
            };
            mouse_area(btn)
                .on_right_press(Message::ToggleWorkspaceMenu)
                .into()
        });

        let slide_pad = self.workspace_tab_slide_pad();
        let tab_list_el: Element<'_, Message> = if slide_pad > 0.1 {
            container(list)
                .padding(iced::Padding {
                    top: 0.0,
                    right: 0.0,
                    bottom: 0.0,
                    left: slide_pad,
                })
                .width(Length::Fill)
                .into()
        } else {
            list.into()
        };

        let mut body = column![
            mouse_area(crate::ui::viewport::boost_scrollable(
                scrollable(tab_list_el)
                    .direction(scrollable::Direction::Vertical(
                        scrollable::Scrollbar::new()
                            .width(0)
                            .scroller_width(0),
                    ))
                    .height(Length::Fill),
            ))
            .on_right_press(Message::OpenChromeMenu(ChromeContextMenu::SidebarEmpty)),
            container(Space::new().width(Length::Fill).height(Length::Fixed(1.0))).style(
                move |_| container::Style {
                    background: Some(Background::Color(p.divider)),
                    ..container::Style::default()
                }
            ),
        ]
        .spacing(8)
        .padding(8);
        if self.config.sidebar.show_web_panels {
            body = body.push(container(panel_strip).center_x(Length::Fill));
        }
        body = body.push(container(footer_tools).center_x(Length::Fill));

        if let Some(ws_btn) = active_ws_btn {
            body = body.push(container(ws_btn).center_x(Length::Fill));
        }

        Some(
            container(body)
                .width(Length::Fixed(width))
                .height(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(p.chrome)),
                    ..container::Style::default()
                })
                .into(),
        )
    }

    pub(super) fn view_bookmarks_drawer_inner(&self) -> Element<'_, Message> {
        let p = self.palette();
        let accent = self.ui_accent();
        let q = self.bookmarks_search.trim().to_lowercase();
        let search = text_input("Search bookmarks", &self.bookmarks_search)
            .on_input(Message::BookmarksSearchChanged)
            .padding([8, 12])
            .size(12.5)
            .style(move |_, status| text_input::Style {
                background: Background::Color(p.input_bg),
                border: Border {
                    color: if matches!(status, text_input::Status::Focused { .. }) {
                        accent
                    } else {
                        p.border
                    },
                    width: 1.2,
                    radius: 999.0.into(),
                },
                icon: p.text_muted,
                placeholder: p.text_muted,
                value: p.text,
                selection: Color::from_rgba(accent.r, accent.g, accent.b, 0.25),
            });

        let mut list = column![].spacing(2);
        if q.is_empty() {
            for folder in self.bookmarks.all_folders() {
                let is_open = self.expanded_bm_folders.contains(&folder);
                let depth = folder.matches('/').count();
                let left_pad = (depth as f32) * 14.0;
                let label = BookmarkStore::folder_display_name(&folder).to_string();
                let f_toggle = folder.clone();
                let folder_btn = button(
                    row![
                        text(if is_open { "v" } else { ">" })
                            .size(11)
                            .color(p.text_muted),
                        text(label)
                            .size(13)
                            .color(p.text)
                            .wrapping(text::Wrapping::None),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .on_press(Message::ToggleBookmarkTreeFolder(f_toggle))
                .padding([6, 8])
                .width(Length::Fill)
                .style(move |_, status| button::Style {
                    background: if matches!(status, button::Status::Hovered) {
                        Some(Background::Color(p.surface_hover))
                    } else {
                        None
                    },
                    border: Border {
                        radius: 7.0.into(),
                        ..Border::default()
                    },
                    ..button::Style::default()
                });
                list = list.push(
                    container(folder_btn).padding(iced::Padding {
                        top: 0.0,
                        left: left_pad,
                        right: 0.0,
                        bottom: 0.0,
                    }),
                );

                if is_open {
                    for bm in self
                        .bookmarks
                        .entries
                        .iter()
                        .filter(|b| b.folder == folder && !b.is_separator())
                    {
                        let u = bm.url.clone();
                        let u_del = bm.url.clone();
                        let title = if bm.title.chars().count() > 24 {
                            format!("{}…", bm.title.chars().take(23).collect::<String>())
                        } else {
                            bm.title.clone()
                        };
                        let item_row = row![
                            button(
                                row![
                                    self.tab_visual(&bm.url, false, 15.0),
                                    text(title)
                                        .size(12.5)
                                        .color(p.text)
                                        .wrapping(text::Wrapping::None),
                                ]
                                .spacing(8)
                                .align_y(Alignment::Center),
                            )
                            .on_press(Message::OpenShortcut(u))
                            .padding([6, 8])
                            .width(Length::Fill)
                            .style(move |_, status| button::Style {
                                background: if matches!(status, button::Status::Hovered) {
                                    Some(Background::Color(p.surface_hover))
                                } else {
                                    None
                                },
                                border: Border {
                                    radius: 7.0.into(),
                                    ..Border::default()
                                },
                                ..button::Style::default()
                            }),
                            Self::svg_btn(
                                self.icons.close_tab.clone(),
                                11.0,
                                Message::RemoveBookmark(u_del),
                                true,
                            ),
                        ]
                        .spacing(2)
                        .align_y(Alignment::Center);
                        list = list.push(
                            container(item_row).padding(iced::Padding {
                                top: 0.0,
                                left: left_pad + 16.0,
                                right: 0.0,
                                bottom: 0.0,
                            }),
                        );
                    }
                }
            }
        } else {
            for bm in &self.bookmarks.entries {
                if bm.is_separator() {
                    continue;
                }
                if !bm.title.to_lowercase().contains(&q) && !bm.url.to_lowercase().contains(&q) {
                    continue;
                }
                let u = bm.url.clone();
                let u_del = bm.url.clone();
                let title = if bm.title.chars().count() > 26 {
                    format!("{}…", bm.title.chars().take(25).collect::<String>())
                } else {
                    bm.title.clone()
                };
                let item_row = row![
                    button(
                        row![
                            self.tab_visual(&bm.url, false, 15.0),
                            text(title)
                                .size(12.5)
                                .color(p.text)
                                .wrapping(text::Wrapping::None),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center),
                    )
                    .on_press(Message::OpenShortcut(u))
                    .padding([6, 8])
                    .width(Length::Fill)
                    .style(move |_, status| button::Style {
                        background: if matches!(status, button::Status::Hovered) {
                            Some(Background::Color(p.surface_hover))
                        } else {
                            None
                        },
                        border: Border {
                            radius: 7.0.into(),
                            ..Border::default()
                        },
                        ..button::Style::default()
                    }),
                    Self::svg_btn(
                        self.icons.close_tab.clone(),
                        11.0,
                        Message::RemoveBookmark(u_del),
                        true,
                    ),
                ]
                .spacing(2)
                .align_y(Alignment::Center);
                list = list.push(item_row);
            }
        }

        column![
            row![
                text("Bookmarks").size(14.5).color(p.text),
                Space::new().width(Length::Fill),
                Self::svg_btn(self.icons.close.clone(), 12.0, Message::CloseDrawer, true),
            ]
            .align_y(Alignment::Center),
            search,
            crate::ui::viewport::boost_scrollable(
                scrollable(list)
                    .direction(Self::slim_scrollbar_dir())
                    .style(Self::slim_scrollbar_style(p.is_light))
                    .height(Length::Fill),
            ),
        ]
        .spacing(10)
        .padding(14)
        .into()
    }

}
