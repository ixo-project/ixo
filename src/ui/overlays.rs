use iced::widget::{
    button, checkbox, column, container, image, mouse_area, pick_list, row, rule, scrollable,
    text, text_input, toggler, Space,
};
use iced::{Alignment, Background, Border, Color, ContentFit, Element, Length};

use crate::config::TabLayout;
use crate::storage::{BookmarkStore, PermissionState, SitePermissionKind};
use crate::tab::manager::{TabWakeStatus, ACTIVE_WORK_GRACE_SECS};
use crate::ui::app::{is_internal_page, Message, IxoApp, ACCENT};
use crate::ui::loading::PopoverArrow;

impl IxoApp {
    pub(super) fn view_suggest_dropdown(&self) -> Option<Element<'_, Message>> {
        let items = self.build_suggestions();
        if items.is_empty() {
            return None;
        }
        let p = self.palette();
        let accent = self.ui_accent();
        let mut col = column![].spacing(2).padding(8);
        let mut local_header_shown = false;

        for (idx, item) in items.iter().enumerate() {
            if item.is_local && !local_header_shown {
                local_header_shown = true;
                col = col.push(
                    container(text("Ixo Suggest").size(11).color(p.text_muted)).padding([6, 8]),
                );
            }
            let is_sel = idx == self.suggest_selected;
            let icon: Element<'_, Message> = if let Some(ref u) = item.url_for_icon {
                self.tab_visual(u, false, 14.0)
            } else {
                image(self.icons.search.clone())
                    .width(Length::Fixed(14.0))
                    .height(Length::Fixed(14.0))
                    .into()
            };

            let lbl = if item.label.chars().count() > 42 {
                format!("{}…", item.label.chars().take(41).collect::<String>())
            } else {
                item.label.clone()
            };
            let sub_txt = if item.sub.chars().count() > 34 {
                format!("{}…", item.sub.chars().take(33).collect::<String>())
            } else {
                item.sub.clone()
            };

            let mut r = row![
                icon,
                text(lbl)
                    .size(13)
                    .color(p.text)
                    .wrapping(text::Wrapping::None),
            ]
            .spacing(8)
            .align_y(Alignment::Center);
            if let Some(ref b) = item.badge {
                r = r.push(
                    container(
                        text(b.clone())
                            .size(10.5)
                            .color(accent)
                            .wrapping(text::Wrapping::None),
                    )
                    .padding([2, 7])
                    .style(move |_| container::Style {
                        background: Some(Background::Color(Color::from_rgba(
                            accent.r, accent.g, accent.b, 0.16,
                        ))),
                        border: Border {
                            radius: 6.0.into(),
                            ..Border::default()
                        },
                        ..container::Style::default()
                    }),
                );
            }
            if !sub_txt.is_empty() {
                r = r.push(Space::new().width(Length::Fill)).push(
                    text(sub_txt)
                        .size(11.5)
                        .color(p.text_muted)
                        .wrapping(text::Wrapping::None),
                );
            }

            let btn = button(r)
                .on_press(Message::ActivateSuggestion(idx))
                .padding([8, 12])
                .width(Length::Fill)
                .style(move |_, status| button::Style {
                    background: if is_sel {
                        Some(Background::Color(Color::from_rgba(
                            accent.r, accent.g, accent.b, 0.15,
                        )))
                    } else if matches!(status, button::Status::Hovered) {
                        Some(Background::Color(p.surface_hover))
                    } else {
                        None
                    },
                    border: Border {
                        color: if is_sel { accent } else { Color::TRANSPARENT },
                        width: if is_sel { 1.0 } else { 0.0 },
                        radius: 8.0.into(),
                    },
                    ..button::Style::default()
                });
            col = col.push(btn);
        }

        let card = container(col)
            .width(Length::Fixed(560.0))
            .style(move |_| container::Style {
                background: Some(Background::Color(p.menu)),
                border: Border {
                    color: p.border,
                    width: 1.0,
                    radius: 12.0.into(),
                },
                ..container::Style::default()
            });

        Some(
            container(card)
                .padding([46, 0])
                .center_x(Length::Fill)
                .into(),
        )
    }

    pub(super) fn view_engine_picker_overlay(&self) -> Option<Element<'_, Message>> {
        if !self.engine_picker_open {
            return None;
        }
        let p = self.palette();
        let sep = || -> Element<'_, Message> {
            container(
                container(Space::new().width(Length::Fill).height(Length::Fixed(1.0))).style(move |_| {
                    container::Style {
                        background: Some(Background::Color(p.divider)),
                        ..container::Style::default()
                    }
                }),
            )
            .padding([4, 6])
            .into()
        };

        let mut col = column![container(text("Search with:").size(12).color(p.text_muted)).padding([2, 6])]
            .spacing(2)
            .padding(8);

        for eng in self.config.search.engines.iter().filter(|e| e.enabled) {
            let active = eng.url_template == self.config.general.search_engine;
            let tmpl = eng.url_template.clone();
            let ico = self.engine_visual(&eng.url_template, 16.0);
            let mut r = row![ico, text(eng.name.clone()).size(13).color(p.text)]
                .spacing(10)
                .align_y(Alignment::Center);
            if active {
                r = r.push(Space::new().width(Length::Fill)).push(
                    image(self.icons.check.clone())
                        .width(Length::Fixed(14.0))
                        .height(Length::Fixed(14.0)),
                );
            }
            let btn = button(r)
                .on_press(Message::SelectSearchEngine(tmpl))
                .padding([0, 10])
                .width(Length::Fill)
                .height(Length::Fixed(32.0))
                .style(move |_, status| button::Style {
                    background: if matches!(status, button::Status::Hovered) {
                        Some(Background::Color(p.surface_hover))
                    } else {
                        None
                    },
                    border: Border {
                        radius: 8.0.into(),
                        ..Border::default()
                    },
                    ..button::Style::default()
                });
            col = col.push(btn);
        }

        let quick_row = |ico: image::Handle,
                         label: &'static str,
                         hint: Option<&'static str>,
                         msg: Message|
         -> Element<'_, Message> {
            let mut r = row![
                image(ico).width(Length::Fixed(14.0)).height(Length::Fixed(14.0)),
                text(label).size(13).color(p.text),
            ]
            .spacing(10)
            .align_y(Alignment::Center);
            if let Some(h) = hint {
                r = r
                    .push(Space::new().width(Length::Fill))
                    .push(text(h).size(11).color(p.text_muted));
            }
            button(r)
                .on_press(msg)
                .padding([0, 10])
                .width(Length::Fill)
                .height(Length::Fixed(32.0))
                .style(move |_, status| button::Style {
                    background: if matches!(status, button::Status::Hovered) {
                        Some(Background::Color(p.surface_hover))
                    } else {
                        None
                    },
                    border: Border {
                        radius: 8.0.into(),
                        ..Border::default()
                    },
                    ..button::Style::default()
                })
                .into()
        };

        col = col
            .push(sep())
            .push(quick_row(
                self.icons.star_muted.clone(),
                "Bookmarks",
                None,
                Message::ToggleBookmarksDrawer,
            ))
            .push(quick_row(
                self.icons.folder_muted.clone(),
                "Tabs",
                Some("Ctrl+Shift+A"),
                Message::ToggleSidebar,
            ))
            .push(quick_row(
                self.icons.history_muted.clone(),
                "History",
                None,
                Message::ToggleHistoryDrawer,
            ))
            .push(quick_row(
                self.icons.bolt_muted.clone(),
                "Actions",
                None,
                Message::CloseOverlays,
            ))
            .push(sep())
            .push(quick_row(
                self.icons.settings_muted.clone(),
                "Settings",
                None,
                Message::OpenInternalPage("ixo://settings".to_string()),
            ));

        let card = container(col)
            .width(Length::Fixed(248.0))
            .style(move |_| container::Style {
                background: Some(Background::Color(p.menu)),
                border: Border {
                    color: p.border,
                    width: 1.0,
                    radius: 12.0.into(),
                },
                ..container::Style::default()
            });

        let arrow = container(PopoverArrow::up(p.menu, p.border))
            .padding(iced::Padding {
                top: 0.0,
                left: 20.0,
                right: 0.0,
                bottom: 0.0,
            });

        let pop = column![arrow, card].spacing(0);
        let slide = self.popover_slide_offset();

        let aligned = row![
            Space::new().width(Length::Fixed(148.0)),
            Space::new().width(Length::FillPortion(1)),
            container(pop).width(Length::FillPortion(3)),
            Space::new().width(Length::FillPortion(1)),
            Space::new().width(Length::Fixed(132.0)),
        ]
        .width(Length::Fill);

        Some(
            mouse_area(
                container(aligned)
                    .padding(iced::Padding {
                        top: 38.0 + slide,
                        left: 0.0,
                        right: 0.0,
                        bottom: 0.0,
                    })
                    .width(Length::Fill)
                    .height(Length::Fill),
            )
            .on_press(Message::CloseOverlays)
            .into(),
        )
    }

    pub(super) fn view_pwa_install_popover_overlay(&self) -> Option<Element<'_, Message>> {
        if !self.pwa_popover_open {
            return None;
        }
        let active = self.tabs.active_tab()?;
        let active_url = active.url.as_str();
        if is_internal_page(active_url) || active_url.is_empty() {
            return None;
        }
        let p = self.palette();
        let accent = self.ui_accent();
        let pop_bg = p.menu;
        let pop_border = p.border;
        let installed = self.pwa_store.find_for_url(active_url).cloned();
        let host = crate::filter::extract_host_lower(active_url).unwrap_or_default();

        let site_icon: Element<'_, Message> = if let Some(fav) = self.favicons.get_cached_handle(active_url) {
            image(fav)
                .width(Length::Fixed(22.0))
                .height(Length::Fixed(22.0))
                .into()
        } else {
            image(self.icons.install_app.clone())
                .width(Length::Fixed(22.0))
                .height(Length::Fixed(22.0))
                .into()
        };
        let mut col = column![
            row![
                site_icon,
                column![
                    text(if installed.is_some() {
                        "Web App Installed"
                    } else {
                        "Install Web App"
                    })
                    .size(13.5)
                    .color(p.text),
                    text(host).size(11.5).color(p.text_muted),
                ]
                .spacing(1),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
            container(Space::new().width(Length::Fill).height(Length::Fixed(1.0))).style(move |_| {
                container::Style {
                    background: Some(Background::Color(p.divider)),
                    ..container::Style::default()
                }
            }),
        ]
        .spacing(10)
        .padding(14)
        .width(Length::Fixed(310.0));

        if let Some(app) = installed {
            col = col
                .push(
                    text(format!(
                        "\"{}\" is installed as a standalone app with its own launcher shortcut.",
                        app.name
                    ))
                    .size(12.0)
                    .color(p.text_muted),
                )
                .push(
                    row![
                        button(
                            container(text("Uninstall").size(12.0).color(Color::from_rgb8(248, 113, 113)))
                                .center_x(Length::Fill),
                        )
                        .on_press(Message::UninstallInstalledPwa(app.id.clone()))
                        .padding([7, 12])
                        .width(Length::FillPortion(1))
                        .style(move |_, status| button::Style {
                            background: Some(Background::Color(if matches!(status, button::Status::Hovered) {
                                Color::from_rgba(0.94, 0.27, 0.27, 0.20)
                            } else {
                                Color::from_rgba(0.94, 0.27, 0.27, 0.10)
                            })),
                            border: Border {
                                color: Color::from_rgba(0.94, 0.27, 0.27, 0.40),
                                width: 1.0,
                                radius: 8.0.into(),
                            },
                            ..button::Style::default()
                        }),
                        button(
                            container(text("Open App").size(12.0).color(Color::WHITE))
                                .center_x(Length::Fill),
                        )
                        .on_press(Message::LaunchInstalledPwa(app.id))
                        .padding([7, 12])
                        .width(Length::FillPortion(1))
                        .style(move |_, status| button::Style {
                            background: Some(Background::Color(if matches!(status, button::Status::Hovered) {
                                Color::from_rgba(accent.r, accent.g, accent.b, 0.90)
                            } else {
                                accent
                            })),
                            border: Border {
                                radius: 8.0.into(),
                                ..Border::default()
                            },
                            ..button::Style::default()
                        }),
                    ]
                    .spacing(8),
                );
        } else {
            col = col
                .push(text("App name").size(12.0).color(p.text))
                .push(
                    text_input("App name", &self.pwa_name_input)
                        .on_input(Message::PwaNameChanged)
                        .on_submit(Message::ConfirmInstallPwa)
                        .padding([7, 10])
                        .size(12.5)
                        .style(move |_, status| text_input::Style {
                            background: Background::Color(p.input_bg),
                            border: Border {
                                color: if matches!(status, text_input::Status::Focused { .. }) {
                                    accent
                                } else {
                                    p.border
                                },
                                width: 1.3,
                                radius: 8.0.into(),
                            },
                            icon: p.text_muted,
                            placeholder: p.text_muted,
                            value: p.text,
                            selection: Color::from_rgba(accent.r, accent.g, accent.b, 0.25),
                        }),
                )
                .push(
                    checkbox(self.pwa_add_desktop_shortcut)
                        .label("Add desktop shortcut")
                        .on_toggle(Message::PwaToggleDesktopShortcut)
                        .size(16)
                        .text_size(12)
                        .style(Self::themed_checkbox_style(accent, p.is_light)),
                )
                .push(
                    text("Adds a launcher shortcut and opens in its own standalone window sharing your Ixo session.")
                        .size(11.0)
                        .color(p.text_muted),
                );
            if let Some(ref msg) = self.pwa_status_msg {
                col = col.push(
                    text(msg.clone())
                        .size(11.5)
                        .color(Color::from_rgb8(248, 113, 113)),
                );
            }
            let install_label = if self.pwa_installing {
                "Installing..."
            } else {
                "Install"
            };
            let mut install_btn = button(
                container(text(install_label).size(12.0).color(Color::WHITE))
                    .center_x(Length::Fill),
            )
            .padding([7, 12])
            .width(Length::FillPortion(1))
            .style(move |_, status| button::Style {
                background: Some(Background::Color(if matches!(status, button::Status::Hovered) {
                    Color::from_rgba(accent.r, accent.g, accent.b, 0.90)
                } else {
                    accent
                })),
                border: Border {
                    radius: 8.0.into(),
                    ..Border::default()
                },
                ..button::Style::default()
            });
            if !self.pwa_installing {
                install_btn = install_btn.on_press(Message::ConfirmInstallPwa);
            }
            col = col.push(
                row![
                    button(
                        container(text("Cancel").size(12.0).color(p.text))
                            .center_x(Length::Fill),
                    )
                    .on_press(Message::CloseOverlays)
                    .padding([7, 12])
                    .width(Length::FillPortion(1))
                    .style(move |_, status| button::Style {
                        background: Some(Background::Color(if matches!(status, button::Status::Hovered) {
                            p.surface_hover
                        } else {
                            p.input_bg
                        })),
                        border: Border {
                            color: p.border,
                            width: 1.0,
                            radius: 8.0.into(),
                        },
                        ..button::Style::default()
                    }),
                    install_btn,
                ]
                .spacing(8),
            );
        }

        let card = container(col).style(move |_| container::Style {
            background: Some(Background::Color(pop_bg)),
            border: Border {
                color: pop_border,
                width: 1.0,
                radius: 12.0.into(),
            },
            ..container::Style::default()
        });

        let (card_left, arrow_left) =
            self.popover_horizontal_placement(310.0, (self.window_width - 280.0).max(200.0));
        let top_y = self.popover_top_y();
        let pop_with_arrow = column![
            container(PopoverArrow::up(pop_bg, pop_border))
                .width(Length::Fixed(310.0))
                .padding(iced::Padding {
                    top: 0.0,
                    right: 0.0,
                    bottom: 0.0,
                    left: arrow_left,
                }),
            card,
        ]
        .spacing(0);

        Some(
            mouse_area(
                container(pop_with_arrow)
                    .padding(iced::Padding {
                        top: top_y,
                        right: 0.0,
                        bottom: 0.0,
                        left: card_left,
                    })
                    .width(Length::Fill)
                    .height(Length::Fill),
            )
            .on_press(Message::CloseOverlays)
            .into(),
        )
    }

    /// Non-blocking top-right prompt shown once when a genuine installable PWA is detected
    /// on the active tab (never shown again after Cancel until history/cookies/site data are cleared).
    pub(super) fn view_pwa_auto_prompt_overlay(&self) -> Option<Element<'_, Message>> {
        if self.pwa_popover_open || self.pwa_app.is_some() {
            return None;
        }
        let prompt = self.pwa_auto_prompt.as_ref()?;
        let active = self.tabs.active_tab()?;
        if active.id != prompt.tab_id {
            return None;
        }
        if self.pwa_store.find_for_url(&prompt.candidate.start_url).is_some() {
            return None;
        }
        let p = self.palette();
        let accent = self.ui_accent();
        let cand = &prompt.candidate;

        let app_icon: Element<'_, Message> =
            if let Some(fav) = self.favicons.get_cached_handle(&active.url) {
                image(fav)
                    .width(Length::Fixed(34.0))
                    .height(Length::Fixed(34.0))
                    .into()
            } else {
                image(self.icons.install_app.clone())
                    .width(Length::Fixed(34.0))
                    .height(Length::Fixed(34.0))
                    .into()
            };

        let icon_badge = container(app_icon)
            .padding(4)
            .style(move |_| container::Style {
                background: Some(Background::Color(p.input_bg)),
                border: Border {
                    color: p.border,
                    width: 1.0,
                    radius: 8.0.into(),
                },
                ..container::Style::default()
            });

        let dest_label = crate::browser::pwa::install_destination_label();
        let dest_sub = format!("Ixo Apps › {}", cand.name);

        let install_label = if self.pwa_installing {
            "Installing..."
        } else {
            "Install"
        };
        let mut install_btn = button(
            container(text(install_label).size(12.0).color(Color::WHITE)).center_x(Length::Shrink),
        )
        .padding([7, 18])
        .style(move |_, status| button::Style {
            background: Some(Background::Color(if matches!(status, button::Status::Hovered) {
                Color::from_rgba(accent.r, accent.g, accent.b, 0.90)
            } else {
                accent
            })),
            border: Border {
                radius: 8.0.into(),
                ..Border::default()
            },
            ..button::Style::default()
        });
        if !self.pwa_installing {
            install_btn = install_btn.on_press(Message::AcceptPwaAutoPrompt);
        }

        let cancel_btn = button(
            container(text("Cancel").size(12.0).color(p.text)).center_x(Length::Shrink),
        )
        .on_press(Message::DismissPwaAutoPrompt)
        .padding([7, 16])
        .style(move |_, status| button::Style {
            background: Some(Background::Color(if matches!(status, button::Status::Hovered) {
                p.surface_hover
            } else {
                p.input_bg
            })),
            border: Border {
                color: p.border,
                width: 1.0,
                radius: 8.0.into(),
            },
            ..button::Style::default()
        });

        let mut col = column![
            row![
                text("Install app").size(14.5).color(p.text),
                Space::new().width(Length::Fill),
                text(cand.host.clone()).size(11.0).color(p.text_muted),
            ]
            .align_y(Alignment::Center),
            row![
                icon_badge,
                column![
                    text(dest_label).size(11.5).color(p.text_muted),
                    text(dest_sub).size(12.5).color(p.text),
                ]
                .spacing(2),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
            checkbox(self.pwa_add_desktop_shortcut)
                .label("Add desktop shortcut")
                .on_toggle(Message::PwaToggleDesktopShortcut)
                .size(16)
                .text_size(12)
                .style(Self::themed_checkbox_style(accent, p.is_light)),
        ]
        .spacing(11)
        .padding(14);

        if let Some(ref msg) = self.pwa_status_msg {
            col = col.push(
                text(msg.clone())
                    .size(11.5)
                    .color(Color::from_rgb8(248, 113, 113)),
            );
        }

        col = col.push(
            row![
                Space::new().width(Length::Fill),
                install_btn,
                cancel_btn,
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        );

        let card = container(col)
            .width(Length::Fixed(348.0))
            .style(move |_| container::Style {
                background: Some(Background::Color(p.menu)),
                border: Border {
                    color: p.border_strong,
                    width: 1.0,
                    radius: 12.0.into(),
                },
                ..container::Style::default()
            });

        Some(
            container(card)
                .padding([52, 20])
                .width(Length::Fill)
                .align_x(iced::alignment::Horizontal::Right)
                .into(),
        )
    }

    pub(super) fn view_bookmark_popover_overlay(&self) -> Option<Element<'_, Message>> {
        if !self.bookmark_popover_open {
            return None;
        }
        let p = self.palette();
        let accent = self.ui_accent();
        let active_url = self
            .tabs
            .active_tab()
            .map(|t| t.url.clone())
            .unwrap_or_default();
        let exists = self.bookmarks.is_bookmarked(&active_url);

        let pop_bg = p.menu;
        let pop_border = p.border;
        let selected_label = BookmarkStore::folder_display_name(&self.bookmark_folder_input);

        let mut header_col = column![
            container(
                text(if exists { "Edit bookmark" } else { "Add bookmark" })
                    .size(13.5)
                    .color(p.text),
            )
            .center_x(Length::Fill),
            container(Space::new().width(Length::Fill).height(Length::Fixed(1.0))).style(move |_| container::Style {
                background: Some(Background::Color(p.divider)),
                ..container::Style::default()
            }),
            text("Name").size(12).color(p.text),
            text_input("Bookmark name", &self.bookmark_title_input)
                .on_input(Message::BookmarkTitleChanged)
                .padding([7, 10])
                .size(12.5)
                .style(move |_, status| text_input::Style {
                    background: Background::Color(p.input_bg),
                    border: Border {
                        color: if matches!(status, text_input::Status::Focused { .. }) {
                            accent
                        } else {
                            p.border
                        },
                        width: 1.3,
                        radius: 8.0.into(),
                    },
                    icon: p.text_muted,
                    placeholder: p.text_muted,
                    value: p.text,
                    selection: Color::from_rgba(accent.r, accent.g, accent.b, 0.25),
                }),
            text("Location").size(12).color(p.text),
            row![
                button(
                    row![
                        image(self.icons.folder.clone())
                            .width(Length::Fixed(14.0))
                            .height(Length::Fixed(14.0)),
                        text(selected_label).size(12.5).color(p.text),
                        Space::new().width(Length::Fill),
                        image(self.icons.chevron_down.clone())
                            .width(Length::Fixed(10.0))
                            .height(Length::Fixed(10.0)),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .on_press(Message::ToggleBookmarkFolderTree)
                .padding([7, 10])
                .width(Length::Fill)
                .style(move |_, _| button::Style {
                    background: Some(Background::Color(p.input_bg)),
                    border: Border {
                        color: p.border,
                        width: 1.0,
                        radius: 8.0.into(),
                    },
                    ..button::Style::default()
                }),
                button(
                    container(
                        image(if self.bookmark_folder_tree_open {
                            self.icons.chevron_up.clone()
                        } else {
                            self.icons.chevron_down.clone()
                        })
                        .width(Length::Fixed(10.0))
                        .height(Length::Fixed(10.0)),
                    )
                    .center_x(Length::Fill)
                    .center_y(Length::Fill),
                )
                .on_press(Message::ToggleBookmarkFolderTree)
                .width(Length::Fixed(34.0))
                .height(Length::Fixed(32.0))
                .style(move |_, status| button::Style {
                    background: Some(Background::Color(if matches!(
                        status,
                        button::Status::Hovered
                    ) {
                        p.card_hover
                    } else {
                        p.pill_bg
                    })),
                    border: Border {
                        color: p.border,
                        width: 1.0,
                        radius: 8.0.into(),
                    },
                    ..button::Style::default()
                }),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        ]
        .spacing(8);

        if self.bookmark_folder_tree_open {
            let mut folders_col = column![].spacing(3);
            for f in self.bookmarks.all_folders() {
                let selected = f == self.bookmark_folder_input;
                let f_clone = f.clone();
                let label = BookmarkStore::folder_display_name(&f).to_string();
                let ico = if f == "Bookmarks Toolbar" {
                    self.icons.star.clone()
                } else if f == "Bookmarks Menu" {
                    self.icons.menu.clone()
                } else {
                    self.icons.folder.clone()
                };
                let btn = button(
                    row![
                        image(ico).width(Length::Fixed(14.0)).height(Length::Fixed(14.0)),
                        text(label).size(12.5).color(p.text),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .on_press(Message::BookmarkFolderSelected(f_clone))
                .padding([7, 10])
                .width(Length::Fill)
                .style(move |_, status| button::Style {
                    background: Some(Background::Color(if selected {
                        Color::from_rgba(accent.r, accent.g, accent.b, 0.16)
                    } else if matches!(status, button::Status::Hovered) {
                        p.surface_hover
                    } else {
                        p.surface
                    })),
                    border: Border {
                        color: if selected { accent } else { p.border },
                        width: 1.0,
                        radius: 7.0.into(),
                    },
                    ..button::Style::default()
                });
                folders_col = folders_col.push(btn);
            }
            header_col = header_col.push(
                container(crate::ui::viewport::boost_scrollable(
                    scrollable(folders_col)
                        .direction(Self::slim_scrollbar_dir())
                        .style(Self::slim_scrollbar_style(p.is_light))
                        .height(Length::Fixed(118.0)),
                ))
                .padding(6)
                .style(move |_| container::Style {
                    background: Some(Background::Color(p.input_bg)),
                    border: Border {
                        color: p.border,
                        width: 1.0,
                        radius: 9.0.into(),
                    },
                    ..container::Style::default()
                }),
            );
        }

        header_col = header_col.push(
            button(
                row![
                    image(self.icons.folder.clone())
                        .width(Length::Fixed(14.0))
                        .height(Length::Fixed(14.0)),
                    text("New Folder").size(12).color(p.text),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .on_press(Message::ToggleBookmarkAddFolder)
            .padding([6, 12])
            .style(move |_, status| button::Style {
                background: Some(Background::Color(if matches!(status, button::Status::Hovered) {
                    p.card_hover
                } else {
                    p.pill_bg
                })),
                border: Border {
                    color: p.border,
                    width: 1.0,
                    radius: 8.0.into(),
                },
                ..button::Style::default()
            }),
        );

        if self.bookmark_adding_folder {
            header_col = header_col.push(
                row![
                    text_input("Folder name...", &self.new_folder_input)
                        .on_input(Message::NewFolderNameChanged)
                        .on_submit(Message::CreateBookmarkFolder)
                        .padding([6, 8])
                        .size(12)
                        .width(Length::Fill),
                    button(text("Create").size(11.5).color(Color::BLACK))
                        .on_press(Message::CreateBookmarkFolder)
                        .padding([6, 12])
                        .style(move |_, status| Self::themed_accent_btn_style(accent, status, 7.0)),
                ]
                .spacing(6),
            );
        }

        header_col = header_col
            .push(text("Tags").size(12).color(p.text))
            .push(
                text_input("Separate tags with commas", &self.bookmark_tags_input)
                    .on_input(Message::BookmarkTagsChanged)
                    .padding([7, 10])
                    .size(12.5)
                    .style(move |_, status| text_input::Style {
                        background: Background::Color(p.input_bg),
                        border: Border {
                            color: if matches!(status, text_input::Status::Focused { .. }) {
                                accent
                            } else {
                                p.border
                            },
                            width: 1.0,
                            radius: 8.0.into(),
                        },
                        icon: p.text_muted,
                        placeholder: p.text_muted,
                        value: p.text,
                        selection: Color::from_rgba(accent.r, accent.g, accent.b, 0.25),
                    }),
            );

        let mut actions = row![].spacing(8).align_y(Alignment::Center);
        if exists {
            actions = actions.push(
                button(text("Remove").size(12).color(p.text))
                    .on_press(Message::RemoveBookmark(active_url))
                    .padding([6, 14])
                    .style(move |_, status| button::Style {
                        background: Some(Background::Color(if matches!(
                            status,
                            button::Status::Hovered
                        ) {
                            p.card_hover
                        } else {
                            p.pill_bg
                        })),
                        border: Border {
                            color: p.border,
                            width: 1.0,
                            radius: 8.0.into(),
                        },
                        ..button::Style::default()
                    }),
            );
        }
        actions = actions
            .push(Space::new().width(Length::Fill))
            .push(
                button(text("Cancel").size(12).color(p.text))
                    .on_press(Message::CloseOverlays)
                    .padding([6, 14])
                    .style(move |_, status| button::Style {
                        background: Some(Background::Color(if matches!(
                            status,
                            button::Status::Hovered
                        ) {
                            p.card_hover
                        } else {
                            p.pill_bg
                        })),
                        border: Border {
                            color: p.border,
                            width: 1.0,
                            radius: 8.0.into(),
                        },
                        ..button::Style::default()
                    }),
            )
            .push(
                button(text("Save").size(12).color(Color::BLACK))
                    .on_press(Message::SaveBookmark)
                    .padding([6, 16])
                    .style(move |_, status| Self::themed_accent_btn_style(accent, status, 8.0)),
            );

        header_col = header_col.push(Space::new().height(2)).push(actions);

        let card = container(header_col.padding(14).width(Length::Fixed(310.0))).style(move |_| {
            container::Style {
                background: Some(Background::Color(pop_bg)),
                border: Border {
                    color: pop_border,
                    width: 1.0,
                    radius: 12.0.into(),
                },
                ..container::Style::default()
            }
        });

        let (card_left, arrow_left) =
            self.popover_horizontal_placement(310.0, (self.window_width - 235.0).max(200.0));
        let top_y = self.popover_top_y();
        let pop_with_arrow = column![
            container(PopoverArrow::up(pop_bg, pop_border))
                .width(Length::Fixed(310.0))
                .padding(iced::Padding {
                    top: 0.0,
                    right: 0.0,
                    bottom: 0.0,
                    left: arrow_left,
                }),
            card,
        ]
        .spacing(0);

        Some(
            mouse_area(
                container(pop_with_arrow)
                    .padding(iced::Padding {
                        top: top_y,
                        right: 0.0,
                        bottom: 0.0,
                        left: card_left,
                    })
                    .width(Length::Fill)
                    .height(Length::Fill),
            )
            .on_press(Message::CloseOverlays)
            .into(),
        )
    }

    pub(super) fn view_folder_dropdown_overlay(&self) -> Option<Element<'_, Message>> {
        let folder = self.open_folder_menu.as_ref()?;
        let p = self.palette();
        let accent = self.ui_accent();
        let accent_soft = self.ui_accent_soft();
        let mut col = column![].spacing(3).padding(8);
        for bm in self
            .bookmarks
            .entries
            .iter()
            .filter(|b| &b.folder == folder && !b.is_separator())
        {
            let u = bm.url.clone();
            let btn = button(
                row![
                    self.tab_visual(&bm.url, false, 14.0),
                    text(bm.title.clone()).size(12.5).color(p.text),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .on_press(Message::OpenShortcut(u))
            .padding([6, 10])
            .width(Length::Fill)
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
            col = col.push(btn);
        }
        col = col.push(rule::horizontal(1)).push(
            button(text("Open All in Tabs").size(12).color(accent))
                .on_press(Message::OpenBookmarkFolderInTabs(folder.clone()))
                .padding([6, 10])
                .width(Length::Fill)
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

        let card = container(col)
            .width(Length::Fixed(240.0))
            .style(move |_| container::Style {
                background: Some(Background::Color(p.menu)),
                border: Border {
                    color: p.border,
                    width: 1.0,
                    radius: 10.0.into(),
                },
                ..container::Style::default()
            });

        Some(
            mouse_area(
                container(card)
                    .padding([76, 20])
                    .width(Length::Fill)
                    .height(Length::Fill),
            )
            .on_press(Message::CloseOverlays)
            .into(),
        )
    }

    pub(super) fn view_site_controls_overlays(&self) -> Option<Element<'_, Message>> {
        let active_url = self
            .tabs
            .active_tab()
            .map(|t| t.url.as_str())
            .unwrap_or("");
        let host = crate::ui::favicon_cache::extract_host(active_url).unwrap_or_default();
        if host.is_empty() {
            return None;
        }
        let p = self.palette();
        let accent = self.ui_accent();
        let slide = self.popover_slide_offset();

        let pop_bg = p.menu;
        let pop_border = p.border;

        if self.site_shield_open {
            let on = self.config.privacy.adblock_enabled && self.site_prefs.shield_enabled(&host);
            let blocked_n = self
                .tabs
                .active_tab()
                .map(|t| crate::filter::tab_blocked_count(t.id))
                .unwrap_or(0);
            let is_https = active_url.starts_with("https://");
            let conn_label = if is_https {
                "Connection secure"
            } else {
                "Connection not secure"
            };
            let status_box = container(
                column![
                    text(if on {
                        "Ixo Shield is on"
                    } else {
                        "Ixo Shield is off"
                    })
                    .size(13)
                    .color(p.text),
                    text(format!("{} ads & trackers blocked on this tab", blocked_n))
                        .size(11.5)
                        .color(p.text_muted),
                ]
                .spacing(4),
            )
            .padding([10, 12])
            .width(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(if on {
                    Color::from_rgba(accent.r, accent.g, accent.b, 0.14)
                } else {
                    p.card
                })),
                border: Border {
                    color: if on { accent } else { p.border },
                    width: 1.0,
                    radius: 10.0.into(),
                },
                ..container::Style::default()
            });

            let card = container(
                column![
                    row![
                        text(host.clone()).size(12.5).color(p.text),
                        Space::new().width(Length::Fill),
                        text(conn_label).size(11.5).color(p.text_muted),
                    ]
                    .align_y(Alignment::Center),
                    status_box,
                    row![
                        text("Ad & Tracker Blocking").size(12.5).color(p.text),
                        Space::new().width(Length::Fill),
                        toggler(on)
                            .on_toggle(|_| Message::ToggleSiteShieldForActive)
                            .style(Self::themed_toggler_style(accent, p.is_light)),
                    ]
                    .align_y(Alignment::Center),
                    container(Space::new().width(Length::Fill).height(Length::Fixed(1.0))).style(move |_| {
                        container::Style {
                            background: Some(Background::Color(p.divider)),
                            ..container::Style::default()
                        }
                    }),
                    button(
                        container(text("Clear cookies & site data").size(12).color(p.text))
                            .center_x(Length::Fill),
                    )
                    .on_press(Message::ClearActiveSiteCookies)
                    .padding([6, 10])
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
                    button(
                        container(text("Privacy Settings").size(12).color(p.text))
                            .center_x(Length::Fill),
                    )
                    .on_press(Message::OpenPrivacySettings)
                    .padding([6, 10])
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
                ]
                .spacing(10)
                .padding(14),
            )
            .width(Length::Fixed(310.0))
            .style(move |_| container::Style {
                background: Some(Background::Color(pop_bg)),
                border: Border {
                    color: pop_border,
                    width: 1.0,
                    radius: 12.0.into(),
                },
                ..container::Style::default()
            });

            let (card_left, arrow_left) =
                self.popover_horizontal_placement(310.0, (self.window_width * 0.34).max(160.0));
            let top_y = self.popover_top_y() + slide;
            let pop = column![
                container(PopoverArrow::up(pop_bg, pop_border))
                    .width(Length::Fixed(310.0))
                    .padding(iced::Padding {
                        top: 0.0,
                        right: 0.0,
                        bottom: 0.0,
                        left: arrow_left,
                    }),
                card,
            ]
            .spacing(0);

            return Some(
                mouse_area(
                    container(pop)
                        .padding(iced::Padding {
                            top: top_y,
                            left: card_left,
                            right: 0.0,
                            bottom: 0.0,
                        })
                        .width(Length::Fill)
                        .height(Length::Fill),
                )
                .on_press(Message::CloseOverlays)
                .into(),
            );
        }

        if self.site_perms_open {
            let perm_row = |label: &'static str, kind: SitePermissionKind| -> Element<'_, Message> {
                let cur = self.site_prefs.permission(&host, kind);
                let next = match cur {
                    PermissionState::Ask => PermissionState::Allow,
                    PermissionState::Allow => PermissionState::Block,
                    PermissionState::Block => PermissionState::Ask,
                };
                let pill_txt = match cur {
                    PermissionState::Ask => "Ask",
                    PermissionState::Allow => "Allow",
                    PermissionState::Block => "Block",
                };
                let pill_color = match cur {
                    PermissionState::Allow => accent,
                    PermissionState::Block => Color::from_rgb8(0xf8, 0x71, 0x71),
                    PermissionState::Ask => p.text,
                };
                row![
                    text(label).size(12.5).color(p.text),
                    Space::new().width(Length::Fill),
                    button(text(pill_txt).size(11.5).color(pill_color))
                        .on_press(Message::SetSitePermission(kind, next))
                        .padding([4, 12])
                        .style(move |_, status| button::Style {
                            background: Some(Background::Color(if matches!(
                                status,
                                button::Status::Hovered
                            ) {
                                p.card_hover
                            } else {
                                p.pill_bg
                            })),
                            border: Border {
                                color: p.border_strong,
                                width: 1.0,
                                radius: 999.0.into(),
                            },
                            ..button::Style::default()
                        }),
                ]
                .align_y(Alignment::Center)
                .into()
            };

            let card = container(
                column![
                    text(format!("Permissions for {}", host))
                        .size(12.5)
                        .color(p.text_muted),
                    container(Space::new().width(Length::Fill).height(Length::Fixed(1.0))).style(move |_| {
                        container::Style {
                            background: Some(Background::Color(p.divider)),
                            ..container::Style::default()
                        }
                    }),
                    perm_row("Send notifications", SitePermissionKind::Notifications),
                    perm_row("Use the camera", SitePermissionKind::Camera),
                    perm_row("Use the microphone", SitePermissionKind::Microphone),
                    perm_row("Access your location", SitePermissionKind::Location),
                    perm_row("Read & write clipboard", SitePermissionKind::Clipboard),
                ]
                .spacing(9)
                .padding(14),
            )
            .width(Length::Fixed(310.0))
            .style(move |_| container::Style {
                background: Some(Background::Color(pop_bg)),
                border: Border {
                    color: pop_border,
                    width: 1.0,
                    radius: 12.0.into(),
                },
                ..container::Style::default()
            });

            let (card_left, arrow_left) =
                self.popover_horizontal_placement(310.0, (self.window_width * 0.37).max(180.0));
            let top_y = self.popover_top_y() + slide;
            let pop = column![
                container(PopoverArrow::up(pop_bg, pop_border))
                    .width(Length::Fixed(310.0))
                    .padding(iced::Padding {
                        top: 0.0,
                        right: 0.0,
                        bottom: 0.0,
                        left: arrow_left,
                    }),
                card,
            ]
            .spacing(0);

            return Some(
                mouse_area(
                    container(pop)
                        .padding(iced::Padding {
                            top: top_y,
                            left: card_left,
                            right: 0.0,
                            bottom: 0.0,
                        })
                        .width(Length::Fill)
                        .height(Length::Fill),
                )
                .on_press(Message::CloseOverlays)
                .into(),
            );
        }

        if self.translate_open {
            const LANGS: &[&str] = &[
                "Indonesian",
                "English",
                "Japanese",
                "Korean",
                "Spanish",
                "French",
                "German",
                "Chinese (Simplified)",
                "Arabic",
                "Russian",
            ];
            let picker = pick_list(LANGS, Some(self.translate_target_lang.as_str()), |s| {
                Message::TranslateLangSelected(s.to_string())
            })
            .width(Length::Fill)
            .padding([7, 10])
            .text_size(12.5);

            let card = container(
                column![
                    text("Translate Page").size(13).color(p.text_muted),
                    picker,
                    row![
                        button(
                            container(text("Translate").size(12.5).color(Color::BLACK))
                                .center_x(Length::Fill),
                        )
                        .on_press(Message::ConfirmTranslatePage)
                        .padding([8, 12])
                        .width(Length::Fill)
                        .style(move |_, status| Self::themed_accent_btn_style(accent, status, 8.0)),
                        button(
                            container(text("Original").size(12.5).color(p.text))
                                .center_x(Length::Fill),
                        )
                        .on_press(Message::RestoreOriginalPage)
                        .padding([8, 12])
                        .width(Length::Fill)
                        .style(move |_, status| button::Style {
                            background: Some(Background::Color(if matches!(
                                status,
                                button::Status::Hovered
                            ) {
                                p.card_hover
                            } else {
                                p.pill_bg
                            })),
                            border: Border {
                                color: p.border_strong,
                                width: 1.0,
                                radius: 8.0.into(),
                            },
                            ..button::Style::default()
                        }),
                    ]
                    .spacing(8),
                ]
                .spacing(10)
                .padding(14),
            )
            .width(Length::Fixed(260.0))
            .style(move |_| container::Style {
                background: Some(Background::Color(pop_bg)),
                border: Border {
                    color: pop_border,
                    width: 1.0,
                    radius: 12.0.into(),
                },
                ..container::Style::default()
            });

            let (card_left, arrow_left) =
                self.popover_horizontal_placement(260.0, (self.window_width - 280.0).max(180.0));
            let top_y = self.popover_top_y() + slide;
            let pop = column![
                container(PopoverArrow::up(pop_bg, pop_border))
                    .width(Length::Fixed(260.0))
                    .padding(iced::Padding {
                        top: 0.0,
                        right: 0.0,
                        bottom: 0.0,
                        left: arrow_left,
                    }),
                card,
            ]
            .spacing(0);

            return Some(
                mouse_area(
                    container(pop)
                        .padding(iced::Padding {
                            top: top_y,
                            left: card_left,
                            right: 0.0,
                            bottom: 0.0,
                        })
                        .width(Length::Fill)
                        .height(Length::Fill),
                )
                .on_press(Message::CloseOverlays)
                .into(),
            );
        }

        None
    }

    pub(super) fn view_tab_hover_preview(&self) -> Option<Element<'_, Message>> {
        if !self.config.tabs.show_tab_hover_preview
            || self.tab_menu_id.is_some()
            || self.drag_active
        {
            return None;
        }
        let since = self.hovered_tab_since?;
        let elapsed_ms = since.elapsed().as_millis();
        if elapsed_ms < 380 {
            return None;
        }
        let tid = self.hovered_tab?;
        if Some(tid) == self.tabs.active_tab_id {
            return None;
        }
        let (cx, cy) = self.live_cursor_pos();
        if !self.is_pos_in_tab_strip(cx, cy) {
            return None;
        }
        let tab = self.tabs.get_tab(tid)?;
        let p = self.palette();
        let accent = self.ui_accent();
        let title = if tab.title.chars().count() > 30 {
            format!("{}…", tab.title.chars().take(29).collect::<String>())
        } else {
            tab.title.clone()
        };
        let host = crate::ui::favicon_cache::extract_host(&tab.url)
            .unwrap_or_else(|| tab.url.clone());

        let format_mins = |secs: u64| -> String {
            if secs < 60 {
                "<1m".to_string()
            } else {
                format!("{}m", secs / 60)
            }
        };
        let eff_idle_mins = self.effective_hibernate_after_minutes();
        let wake_status = self.tabs.tab_wake_status(
            tid,
            eff_idle_mins,
            self.config.performance.keep_audio_awake,
            self.config.performance.keep_pinned_awake,
        );
        let status_caption: Option<(String, Color)> = match wake_status {
            TabWakeStatus::Permanent { label } => Some((format!("★ {label}"), accent)),
            TabWakeStatus::ActiveWork {
                remaining_secs,
                brightness,
            } => {
                let t = ((brightness - 0.15) / 0.85).clamp(0.0, 1.0);
                let col = Color::from_rgba(
                    p.text_muted.r + (accent.r - p.text_muted.r) * t,
                    p.text_muted.g + (accent.g - p.text_muted.g) * t,
                    p.text_muted.b + (accent.b - p.text_muted.b) * t,
                    (0.55 + 0.45 * brightness).clamp(0.0, 1.0),
                );
                Some((
                    format!("★ Active work · sleeps in {}", format_mins(remaining_secs)),
                    col,
                ))
            }
            TabWakeStatus::NormalLive { remaining_secs } => {
                if eff_idle_mins == 0 {
                    if tab.is_frozen {
                        Some(("Frozen · 0% CPU".to_string(), p.text_muted))
                    } else {
                        None
                    }
                } else if tab.is_frozen {
                    Some((
                        format!("Frozen · sleeps in {}", format_mins(remaining_secs)),
                        p.text_muted,
                    ))
                } else {
                    Some((format!("Sleeps in {}", format_mins(remaining_secs)), p.text_muted))
                }
            }
            TabWakeStatus::Sleeping => Some(("Sleeping · 0 MB".to_string(), p.text_muted)),
            TabWakeStatus::Active => {
                if tab.keep_awake_session {
                    Some(("★ Kept awake (until closed)".to_string(), accent))
                } else if tab
                    .has_active_work_grace(std::time::Instant::now(), ACTIVE_WORK_GRACE_SECS)
                {
                    Some(("★ Active work (30m grace)".to_string(), accent))
                } else if self.tabs.is_url_protected_from_hibernation(&tab.url) {
                    Some(("★ Never hibernate".to_string(), accent))
                } else {
                    None
                }
            }
        };

        let mut col = column![
            text(title).size(12.5).color(p.text),
            text(host).size(11).color(p.text_muted),
        ]
        .spacing(2);

        if let Some((caption, caption_col)) = status_caption {
            col = col.push(
                text(caption)
                    .size(10.5)
                    .color(caption_col)
                    .wrapping(text::Wrapping::None),
            );
        }

        if !self.effective_eco_mode() {
            if let Some((thumb_id, ref handle)) = self.hovered_tab_thumb {
                if thumb_id == tid {
                    col = col.push(Space::new().height(6)).push(
                        container(
                            image(handle.clone())
                                .width(Length::Fixed(240.0))
                                .height(Length::Fixed(140.0))
                                .content_fit(ContentFit::Cover),
                        )
                        .clip(true)
                        .style(move |_| container::Style {
                            border: Border {
                                color: p.border,
                                width: 1.0,
                                radius: 8.0.into(),
                            },
                            ..container::Style::default()
                        }),
                    );
                }
            }
        }

        let card = container(col.padding(10))
            .width(Length::Fixed(262.0))
            .style(move |_| container::Style {
                background: Some(Background::Color(p.menu)),
                border: Border {
                    color: p.border,
                    width: 1.0,
                    radius: 12.0.into(),
                },
                ..container::Style::default()
            });

        let t = (((elapsed_ms - 380) as f32) / 140.0).clamp(0.0, 1.0);
        let slide = (1.0 - (1.0 - t).powi(3)) * 0.0 + (1.0 - t).powi(3) * 8.0;

        if self.config.tabs.tab_layout == TabLayout::Horizontal {
            let tab_cx = self.horiz_tab_center_x(tid);
            let card_left = (tab_cx - 131.0).clamp(8.0, (self.window_width - 270.0).max(8.0));
            let arrow_left = (tab_cx - card_left - 8.0).clamp(16.0, 230.0);
            let pop = column![
                container(PopoverArrow::up(p.menu, p.border))
                .width(Length::Fixed(262.0))
                .padding(iced::Padding {
                    top: 0.0,
                    left: arrow_left,
                    right: 0.0,
                    bottom: 0.0,
                }),
                card,
            ]
            .spacing(0);
            return Some(
                container(pop)
                    .padding(iced::Padding {
                        top: 34.0 + slide,
                        left: card_left,
                        right: 0.0,
                        bottom: 0.0,
                    })
                    .into(),
            );
        }

        let arrow = container(PopoverArrow::left(p.menu, p.border))
        .padding(iced::Padding {
            top: 16.0,
            left: 0.0,
            right: 0.0,
            bottom: 0.0,
        });

        let pop = row![arrow, card].spacing(0).align_y(Alignment::Start);
        let top = (self.tab_row_top(tid) - 4.0).max(42.0);

        Some(
            container(pop)
                .padding(iced::Padding {
                    top,
                    left: self.sidebar_width + 2.0 + slide,
                    right: 0.0,
                    bottom: 0.0,
                })
                .into(),
        )
    }

    pub(super) fn view_tab_menu(&self, tid: u64) -> Option<Element<'_, Message>> {
        let tab = self.tabs.get_tab(tid)?;
        let p = self.palette();
        let sep = || -> Element<'_, Message> {
            container(
                container(Space::new().width(Length::Fill).height(Length::Fixed(1.0))).style(move |_| {
                    container::Style {
                        background: Some(Background::Color(p.divider)),
                        ..container::Style::default()
                    }
                }),
            )
            .padding([4, 8])
            .into()
        };
        let menu_item = |label: String, danger: bool, msg: Message| -> Element<'_, Message> {
            let txt_col = if danger {
                Color::from_rgb8(0xf8, 0x71, 0x71)
            } else {
                p.text
            };
            button(text(label).size(13).color(txt_col))
                .on_press(msg)
                .padding([8, 12])
                .width(Length::Fill)
                .style(move |_, status| button::Style {
                    background: if matches!(status, button::Status::Hovered) {
                        Some(Background::Color(p.surface_hover))
                    } else {
                        None
                    },
                    text_color: txt_col,
                    border: Border {
                        radius: 8.0.into(),
                        ..Border::default()
                    },
                    ..button::Style::default()
                })
                .into()
        };

        let mut items = column![
            menu_item("New Tab".to_string(), false, Message::NewTab),
            sep(),
            menu_item("Reload Tab".to_string(), false, Message::ReloadTab(tid)),
            menu_item(
                if tab.is_pinned { "Unpin Tab" } else { "Pin Tab" }.to_string(),
                false,
                Message::TogglePinTab(tid),
            ),
            menu_item(
                if tab.is_muted { "Unmute Tab" } else { "Mute Tab" }.to_string(),
                false,
                Message::ToggleMuteTab(tid),
            ),
            menu_item(
                "Split View with This Tab".to_string(),
                false,
                Message::OpenInSplitView(tid),
            ),
            menu_item("Unload Tab (Sleep)".to_string(), false, Message::SleepTab(tid)),
            menu_item(
                if tab.keep_awake_session {
                    "✓ Keep Awake (Until Closed)"
                } else {
                    "Keep Awake (Until Closed)"
                }
                .to_string(),
                false,
                Message::TabToggleKeepAwake(tid),
            ),
        ]
        .spacing(2)
        .padding(8)
        .width(Length::Fixed(244.0));

        if !is_internal_page(&tab.url) {
            if let Some(host) = crate::filter::extract_host_lower(&tab.url) {
                let already = self
                    .config
                    .performance
                    .never_hibernate_hosts
                    .iter()
                    .any(|h| h.trim().eq_ignore_ascii_case(&host));
                let short_host = if host.chars().count() > 18 {
                    format!("{}…", host.chars().take(17).collect::<String>())
                } else {
                    host
                };
                let label = if already {
                    format!("✓ Never Hibernate {short_host}")
                } else {
                    format!("Never Hibernate {short_host}")
                };
                items = items.push(menu_item(label, false, Message::TabNeverHibernateHost(tid)));
            }
        }

        items = items
            .push(menu_item(
                "Duplicate Tab".to_string(),
                false,
                Message::DuplicateTab(tid),
            ))
            .push(menu_item(
                "Move Tab to New Window".to_string(),
                false,
                Message::MoveTabToNewWindow(tid),
            ));

        if self.tabs.workspaces.len() > 1 {
            items = items.push(sep());
            items = items.push(
                container(text("Move to Space").size(11).color(p.text_muted)).padding([2, 10]),
            );
            for ws in &self.tabs.workspaces {
                if ws.id == tab.workspace_id {
                    continue;
                }
                let ws_col = crate::ui::icons::parse_hex_color(&ws.color_hex);
                let ws_id = ws.id.clone();
                let ws_name = ws.name.clone();
                items = items.push(
                    button(
                        row![
                            container(
                                Space::new()
                                    .width(Length::Fixed(7.0))
                                    .height(Length::Fixed(7.0))
                            )
                            .style(move |_| container::Style {
                                background: Some(Background::Color(ws_col)),
                                border: Border {
                                    radius: 99.0.into(),
                                    ..Border::default()
                                },
                                ..container::Style::default()
                            }),
                            text(ws_name).size(12.5).color(p.text),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center),
                    )
                    .on_press(Message::MoveTabToWorkspace(tid, ws_id))
                    .padding([7, 12])
                    .width(Length::Fill)
                    .style(move |_, status| button::Style {
                        background: if matches!(status, button::Status::Hovered) {
                            Some(Background::Color(p.surface_hover))
                        } else {
                            None
                        },
                        border: Border {
                            radius: 8.0.into(),
                            ..Border::default()
                        },
                        ..button::Style::default()
                    }),
                );
            }
        }

        items = items
            .push(sep())
            .push(menu_item("Close Tab".to_string(), true, Message::CloseTab(tid)))
            .push(menu_item(
                "Close Other Tabs".to_string(),
                false,
                Message::CloseOtherTabs(tid),
            ));

        let card = container(items).style(move |_| container::Style {
            background: Some(Background::Color(p.menu)),
            border: Border {
                color: p.border,
                width: 1.0,
                radius: 12.0.into(),
            },
            ..container::Style::default()
        });

        let arrow = container(PopoverArrow::left(p.menu, p.border))
        .padding(iced::Padding {
            top: 16.0,
            left: 0.0,
            right: 0.0,
            bottom: 0.0,
        });
        let pop = row![arrow, card].spacing(0).align_y(Alignment::Start);
        let top = (self.tab_row_top(tid) - 4.0).max(42.0);
        let slide = self.popover_slide_offset();

        let backdrop = mouse_area(
            container(pop)
                .padding(iced::Padding {
                    top,
                    left: self.sidebar_width + 2.0 + slide,
                    right: 0.0,
                    bottom: 0.0,
                })
                .width(Length::Fill)
                .height(Length::Fill),
        )
        .on_press(Message::CloseOverlays);

        Some(backdrop.into())
    }


    pub(super) fn view_confirm_dialog_overlay(&self) -> Option<Element<'_, Message>> {
        let p = self.palette();
        let accent = self.ui_accent();
        let (title, body, cancel_msg, ok_label, ok_msg, is_warning) = if self.pending_confirm_quit {
            (
                "Quit Ixo?".to_string(),
                format!(
                    "You have {} open tabs. Are you sure you want to quit?",
                    self.tabs.tab_count()
                ),
                Message::DismissConfirmQuit,
                "Quit",
                Message::ConfirmQuitNow,
                false,
            )
        } else if let Some(keep_id) = self.pending_confirm_close_others {
            let count = self
                .tabs
                .tabs
                .iter()
                .filter(|t| t.id != keep_id && !t.is_pinned)
                .count();
            (
                "Close multiple tabs?".to_string(),
                format!("Close {} other unpinned tabs?", count),
                Message::DismissConfirmCloseOthers,
                "Close Tabs",
                Message::ConfirmCloseOthersNow(keep_id),
                false,
            )
        } else if self.pending_confirm_freeze_only {
            (
                "Enable Freeze Only Mode?".to_string(),
                "• Background tabs freeze after 75s (0% CPU, instant resume, no reloads) and ignore the Max Active Tabs cap.\n• Tabs left untouched for 1 full hour still auto-hibernate to 0 MB.\n• Warning: Keeping frozen tab processes alive uses noticeably more RAM than normal Hibernate mode when many heavy tabs are open.".to_string(),
                Message::DismissConfirmFreezeOnlyMode,
                "OK, Enable",
                Message::ConfirmEnableFreezeOnlyMode,
                true,
            )
        } else {
            return None;
        };

        let amber_border = Color::from_rgba(0.96, 0.62, 0.04, 0.55);
        let amber_bg = Color::from_rgba(0.96, 0.62, 0.04, 0.12);
        let amber_fg = Color::from_rgb8(0xf5, 0x9e, 0x0b);

        let mut card_col = column![
            row![
                text(title).size(15).color(p.text),
                Space::new().width(Length::Fill),
                if is_warning {
                    Element::from(
                        container(text("Higher RAM").size(10.5).color(amber_fg))
                            .padding([3, 8])
                            .style(move |_| container::Style {
                                background: Some(Background::Color(amber_bg)),
                                border: Border {
                                    color: amber_border,
                                    width: 1.0,
                                    radius: 999.0.into(),
                                },
                                ..container::Style::default()
                            }),
                    )
                } else {
                    Space::new().width(Length::Fixed(0.0)).into()
                },
            ]
            .align_y(Alignment::Center),
        ]
        .spacing(12)
        .padding(20);

        if is_warning {
            card_col = card_col.push(
                container(text(body).size(12.2).color(p.text))
                    .padding([10, 12])
                    .width(Length::Fill)
                    .style(move |_| container::Style {
                        background: Some(Background::Color(amber_bg)),
                        border: Border {
                            color: amber_border,
                            width: 1.0,
                            radius: 10.0.into(),
                        },
                        ..container::Style::default()
                    }),
            );
        } else {
            card_col = card_col.push(text(body).size(12.5).color(p.text_muted));
        }

        card_col = card_col.push(
            row![
                Space::new().width(Length::Fill),
                button(text("Cancel").size(12.5).color(p.text))
                    .on_press(cancel_msg.clone())
                    .padding([7, 16])
                    .style(move |_, status| button::Style {
                        background: Some(Background::Color(if matches!(status, button::Status::Hovered) {
                            p.card_hover
                        } else {
                            p.pill_bg
                        })),
                        border: Border {
                            color: p.border_strong,
                            width: 1.0,
                            radius: 999.0.into(),
                        },
                        ..button::Style::default()
                    }),
                button(text(ok_label).size(12.5).color(Color::BLACK))
                    .on_press(ok_msg)
                    .padding([7, 18])
                    .style(move |_, status| {
                        let btn_color = if is_warning { amber_fg } else { accent };
                        Self::themed_accent_btn_style(btn_color, status, 999.0)
                    }),
            ]
            .spacing(8),
        );

        let card = container(card_col)
            .width(Length::Fixed(if is_warning { 420.0 } else { 380.0 }))
            .style(move |_| container::Style {
                background: Some(Background::Color(p.menu)),
                border: Border {
                    color: if is_warning { amber_border } else { p.border },
                    width: 1.0,
                    radius: 14.0.into(),
                },
                ..container::Style::default()
            });

        Some(
            mouse_area(
                container(card)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .center_x(Length::Fill)
                    .center_y(Length::Fill)
                    .style(|_| container::Style {
                        background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.55))),
                        ..container::Style::default()
                    }),
            )
            .on_press(cancel_msg)
            .into(),
        )
    }

    pub(super) fn view_drag_split_zone_overlay(&self) -> Option<Element<'_, Message>> {
        if !self.drag_active || !self.drag_split_target {
            return None;
        }
        let sb_w = self.sidebar_width;
        let top_min = self.popover_top_y() + 2.0;
        let vp_left = if sb_w >= 1.0
            && self.config.tabs.tab_layout != TabLayout::Horizontal
            && !self.config.sidebar.position_right
        {
            sb_w
        } else {
            0.0
        };
        let vp_w = (self.window_width - sb_w).max(200.0);
        let zone_left = vp_left + vp_w * 0.50;
        let zone_w = (vp_w * 0.50 - 10.0).max(120.0);

        let zone = container(
            container(
                text("Drop here for Split View")
                    .size(15)
                    .color(ACCENT),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgba(0.976, 0.451, 0.086, 0.14))),
                border: Border {
                    color: ACCENT,
                    width: 2.0,
                    radius: 14.0.into(),
                },
                ..container::Style::default()
            }),
        )
        .width(Length::Fixed(zone_w))
        .height(Length::Fill);

        Some(
            container(zone)
                .padding(iced::Padding {
                    top: top_min,
                    left: zone_left,
                    right: 8.0,
                    bottom: 8.0,
                })
                .width(Length::Fill)
                .height(Length::Fill)
                .into(),
        )
    }

    pub(super) fn view_drag_lifted_tab_overlay(&self) -> Option<Element<'_, Message>> {
        if !self.drag_active {
            return None;
        }
        let (drag_tid, _, _) = self.dragging_tab?;
        let tab = self.tabs.get_tab(drag_tid)?;
        let p = self.palette();
        let accent = self.ui_accent();
        let is_horizontal = self.config.tabs.tab_layout == TabLayout::Horizontal;
        let (cx, cy) = self.cursor_pos;

        if is_horizontal {
            let (pin_x, pin_stride, reg_x, reg_stride) = self.horiz_tab_metrics();
            let reg_w = self.horiz_regular_tab_width();
            let pill_w = if tab.is_pinned { 34.0 } else { reg_w };

            let group_len = self
                .tabs
                .tabs
                .iter()
                .filter(|t| t.is_pinned == tab.is_pinned)
                .count();
            let (min_x, max_x) = if tab.is_pinned {
                let end = pin_x + (group_len.saturating_sub(1) as f32) * pin_stride;
                (pin_x, end.max(pin_x))
            } else {
                let end = reg_x + (group_len.saturating_sub(1) as f32) * reg_stride;
                (reg_x, end.max(reg_x))
            };
            let left = (cx - pill_w * 0.5).clamp(min_x, max_x);

            let content: Element<'_, Message> = if tab.is_pinned {
                container(self.tab_visual(&tab.url, tab.is_loading, 16.0))
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .center_x(Length::Fill)
                    .center_y(Length::Fill)
                    .into()
            } else {
                let max_chars = ((reg_w - 40.0) / 6.8).floor().clamp(6.0, 20.0) as usize;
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
                row![
                    self.tab_visual(&tab.url, tab.is_loading, 15.0),
                    text(short)
                        .size(12)
                        .color(p.text)
                        .wrapping(text::Wrapping::None),
                ]
                .spacing(6)
                .align_y(Alignment::Center)
                .padding([0, 8])
                .into()
            };

            let lifted = container(content)
                .width(Length::Fixed(pill_w))
                .height(Length::Fixed(30.0))
                .center_y(Length::Fixed(30.0))
                .style(move |_| container::Style {
                    background: Some(Background::Color(p.card)),
                    border: Border {
                        color: accent,
                        width: 1.5,
                        radius: 8.0.into(),
                    },
                    ..container::Style::default()
                });

            return Some(
                container(lifted)
                    .padding(iced::Padding {
                        top: 4.0,
                        left,
                        right: 0.0,
                        bottom: 0.0,
                    })
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .into(),
            );
        }

        let sb_w = self.sidebar_width;
        if sb_w < 1.0 {
            return None;
        }
        let is_compact = sb_w < 110.0;
        let (reg_y, row_h, row_stride, pin_y) = self.vertical_tab_metrics();
        let group_len = self
            .tabs
            .tabs
            .iter()
            .filter(|t| t.is_pinned == tab.is_pinned)
            .count();

        let (pill_w, pill_h, left, top) = if tab.is_pinned && !is_compact {
            let pin_start_x = if self.config.sidebar.position_right {
                self.window_width - sb_w + 8.0
            } else {
                8.0
            };
            let w = ((sb_w - 16.0 - 6.0 * (group_len.saturating_sub(1) as f32))
                / (group_len.max(1) as f32))
                .max(24.0);
            let max_x = pin_start_x + (group_len.saturating_sub(1) as f32) * (w + 6.0);
            (
                w,
                34.0,
                (cx - w * 0.5).clamp(pin_start_x, max_x.max(pin_start_x)),
                pin_y,
            )
        } else {
            let w = (sb_w - 16.0).max(34.0);
            let x = if self.config.sidebar.position_right {
                self.window_width - sb_w + 8.0
            } else {
                8.0
            };
            let (min_y, max_y, h) = if tab.is_pinned {
                let end = pin_y + (group_len.saturating_sub(1) as f32) * 38.0;
                (pin_y, end.max(pin_y), 34.0)
            } else {
                let end = reg_y + (group_len.saturating_sub(1) as f32) * row_stride;
                (reg_y, end.max(reg_y), row_h)
            };
            (w, h, x, (cy - h * 0.5).clamp(min_y, max_y))
        };

        let is_logo_tab =
            tab.url.is_empty() || tab.url == "about:blank" || tab.url == "ixo://start";
        let ico = if tab.is_pinned {
            self.tab_visual(&tab.url, tab.is_loading, if is_logo_tab { 22.0 } else { 16.0 })
        } else if is_logo_tab {
            self.tab_visual(&tab.url, tab.is_loading, if is_compact { 26.0 } else { 20.0 })
        } else {
            self.tab_visual(&tab.url, tab.is_loading, 16.0)
        };

        let content: Element<'_, Message> = if is_compact || tab.is_pinned {
            container(ico)
                .width(Length::Fill)
                .height(Length::Fill)
                .center_x(Length::Fill)
                .center_y(Length::Fill)
                .into()
        } else {
            let short = if tab.title.chars().count() > 17 {
                format!("{}…", tab.title.chars().take(16).collect::<String>())
            } else {
                tab.title.clone()
            };
            row![
                ico,
                text(short)
                    .size(12.5)
                    .color(p.text)
                    .wrapping(text::Wrapping::None),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .padding([0, 10])
            .into()
        };

        let lifted = container(content)
            .width(Length::Fixed(pill_w))
            .height(Length::Fixed(pill_h))
            .center_y(Length::Fixed(pill_h))
            .style(move |_| container::Style {
                background: Some(Background::Color(p.card)),
                border: Border {
                    color: accent,
                    width: 1.5,
                    radius: if is_compact || tab.is_pinned {
                        10.0.into()
                    } else {
                        8.0.into()
                    },
                },
                ..container::Style::default()
            });

        Some(
            container(lifted)
                .padding(iced::Padding {
                    top,
                    left,
                    right: 0.0,
                    bottom: 0.0,
                })
                .width(Length::Fill)
                .height(Length::Fill)
                .into(),
        )
    }

    pub(super) fn view_drag_preview_overlay(&self) -> Option<Element<'_, Message>> {
        if !self.drag_active {
            return None;
        }
        let (cx, cy) = self.cursor_pos;
        let is_horizontal = self.config.tabs.tab_layout == TabLayout::Horizontal;
        let sb_w = self.sidebar_width;
        let in_bar = if is_horizontal {
            cy <= 54.0
        } else if sb_w >= 1.0 {
            if self.config.sidebar.position_right {
                cx >= self.window_width - sb_w - 18.0
            } else {
                cx <= sb_w + 18.0
            }
        } else {
            false
        };
        let p = self.palette();
        let accent = self.ui_accent();
        let (drag_tid, _, _) = self.dragging_tab?;
        let tab = self.tabs.get_tab(drag_tid)?;
        let title = if tab.title.chars().count() > 24 {
            format!("{}…", tab.title.chars().take(23).collect::<String>())
        } else {
            tab.title.clone()
        };

        let mut col = column![
            row![
                self.tab_visual(&tab.url, false, 14.0),
                text(title).size(12).color(p.text),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        ]
        .spacing(6);

        if let Some(ref handle) = self.drag_thumb {
            col = col.push(
                container(
                    image(handle.clone())
                        .width(Length::Fixed(186.0))
                        .height(Length::Fixed(104.0))
                        .content_fit(ContentFit::Cover),
                )
                .clip(true)
                .style(move |_| container::Style {
                    border: Border {
                        color: p.border,
                        width: 1.0,
                        radius: 6.0.into(),
                    },
                    ..container::Style::default()
                }),
            );
        }

        let card = container(col.padding(8))
            .width(Length::Fixed(204.0))
            .style(move |_| container::Style {
                background: Some(Background::Color(p.menu)),
                border: Border {
                    color: accent,
                    width: 1.5,
                    radius: 10.0.into(),
                },
                ..container::Style::default()
            });

        let (left, top) = if in_bar && !is_horizontal {
            let l = if self.config.sidebar.position_right {
                (self.window_width - sb_w - 214.0).max(8.0)
            } else {
                (sb_w + 10.0).min((self.window_width - 216.0).max(8.0))
            };
            let t = (cy - 24.0).clamp(42.0, (self.window_height - 156.0).max(42.0));
            (l, t)
        } else if in_bar && is_horizontal {
            let l = (cx - 102.0).clamp(8.0, (self.window_width - 216.0).max(8.0));
            (l, 42.0)
        } else {
            (
                (cx + 18.0).clamp(8.0, (self.window_width - 216.0).max(8.0)),
                (cy - 16.0).clamp(40.0, (self.window_height - 148.0).max(40.0)),
            )
        };

        Some(
            container(card)
                .padding(iced::Padding {
                    top,
                    left,
                    right: 0.0,
                    bottom: 0.0,
                })
                .width(Length::Fill)
                .height(Length::Fill)
                .into(),
        )
    }

    pub(super) fn view_web_drag_preview_overlay(&self) -> Option<Element<'_, Message>> {
        let preview = self.web_drag_preview.as_ref()?;
        let (cx, cy) = self.cursor_pos;
        if let Some(ref handle) = preview.handle {
            let w = preview.width.max(16.0);
            let h = preview.height.max(16.0);
            let left = (cx - preview.hotspot_x).clamp(0.0, (self.window_width - w).max(0.0));
            let top = (cy - preview.hotspot_y).clamp(0.0, (self.window_height - h).max(0.0));
            let ghost = container(
                image(handle.clone())
                    .width(Length::Fixed(w))
                    .height(Length::Fixed(h))
                    .content_fit(ContentFit::Fill),
            )
            .width(Length::Fixed(w))
            .height(Length::Fixed(h))
            .style(|_| container::Style {
                shadow: iced::Shadow {
                    color: Color::from_rgba(0.0, 0.0, 0.0, 0.35),
                    offset: iced::Vector::new(0.0, 8.0),
                    blur_radius: 18.0,
                },
                ..container::Style::default()
            });
            return Some(
                container(ghost)
                    .padding(iced::Padding {
                        top,
                        left,
                        right: 0.0,
                        bottom: 0.0,
                    })
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .into(),
            );
        }
        let label = preview.label.as_deref()?;
        let p = self.palette();
        let accent = self.ui_accent();
        let chip = container(
            text(label)
                .size(12)
                .color(p.text),
        )
        .padding([6, 10])
        .style(move |_| container::Style {
            background: Some(Background::Color(Color::from_rgba(
                p.menu.r, p.menu.g, p.menu.b, 0.92,
            ))),
            border: Border {
                color: Color::from_rgba(accent.r, accent.g, accent.b, 0.65),
                width: 1.0,
                radius: 8.0.into(),
            },
            shadow: iced::Shadow {
                color: Color::from_rgba(0.0, 0.0, 0.0, 0.35),
                offset: iced::Vector::new(0.0, 6.0),
                blur_radius: 14.0,
            },
            ..container::Style::default()
        });
        let left = (cx + 14.0).clamp(8.0, (self.window_width - 220.0).max(8.0));
        let top = (cy + 14.0).clamp(8.0, (self.window_height - 40.0).max(8.0));
        Some(
            container(chip)
                .padding(iced::Padding {
                    top,
                    left,
                    right: 0.0,
                    bottom: 0.0,
                })
                .width(Length::Fill)
                .height(Length::Fill)
                .into(),
        )
    }

    pub(super) fn view_web_panel_menu(
        &self,
        idx: usize,
        anchor_x: f32,
        anchor_y: f32,
    ) -> Option<Element<'_, Message>> {
        let wp = self.config.web_panels.get(idx)?;
        let p = self.palette();
        let is_open = self.active_drawer == crate::ui::app::ActiveDrawer::WebPanel(idx);
        let is_live = self.web_panel_views.contains_key(&idx);

        let menu_item = |label: &'static str, msg: Message, danger: bool| {
            button(
                text(label)
                    .size(12.5)
                    .color(if danger {
                        Color::from_rgb(0.95, 0.42, 0.42)
                    } else {
                        p.text
                    }),
            )
            .on_press(msg)
            .width(Length::Fill)
            .padding([7, 12])
            .style(move |_, status| button::Style {
                background: if matches!(status, button::Status::Hovered) {
                    Some(Background::Color(if danger {
                        Color::from_rgba(0.92, 0.28, 0.28, 0.16)
                    } else {
                        p.surface_hover
                    }))
                } else {
                    None
                },
                border: Border {
                    radius: 6.0.into(),
                    ..Border::default()
                },
                ..button::Style::default()
            })
        };

        let title = if wp.title.chars().count() > 22 {
            format!("{}…", wp.title.chars().take(21).collect::<String>())
        } else {
            wp.title.clone()
        };

        let mut col = column![
            container(text(title).size(11.5).color(p.text_muted)).padding([4, 12]),
            menu_item(
                if is_open { "Hide Panel" } else { "Open Panel" },
                Message::ToggleWebPanel(idx),
                false,
            ),
            menu_item("Reload", Message::ReloadWebPanel(idx), false),
            menu_item("Open in Full Tab", Message::OpenWebPanelInTab(idx), false),
        ]
        .spacing(2);

        if is_live {
            col = col.push(menu_item(
                "Sleep Panel (0 MB)",
                Message::SleepWebPanel(idx),
                false,
            ));
        }

        col = col
            .push(
                container(Space::new().width(Length::Fill).height(Length::Fixed(1.0))).style(
                    move |_| container::Style {
                        background: Some(Background::Color(p.divider)),
                        ..container::Style::default()
                    },
                ),
            )
            .push(menu_item(
                "Remove Panel",
                Message::RemoveWebPanel(idx),
                true,
            ));

        let card = container(col.padding(6))
            .width(Length::Fixed(188.0))
            .style(move |_| container::Style {
                background: Some(Background::Color(p.menu)),
                border: Border {
                    color: p.border,
                    width: 1.0,
                    radius: 10.0.into(),
                },
                shadow: iced::Shadow {
                    color: Color::from_rgba(0.0, 0.0, 0.0, 0.45),
                    offset: iced::Vector::new(0.0, 8.0),
                    blur_radius: 24.0,
                },
                ..container::Style::default()
            });

        let left = (anchor_x + 8.0).clamp(8.0, (self.window_width - 196.0).max(8.0));
        let top = (anchor_y - 120.0).clamp(44.0, (self.window_height - 220.0).max(44.0));

        Some(
            mouse_area(
                container(mouse_area(card).on_press(Message::GlanceNoop))
                    .padding(iced::Padding {
                        top,
                        left,
                        right: 0.0,
                        bottom: 0.0,
                    })
                    .width(Length::Fill)
                    .height(Length::Fill),
            )
            .on_press(Message::CloseOverlays)
            .into(),
        )
    }

    pub(super) fn view_workspace_modal_overlay(&self) -> Option<Element<'_, Message>> {
        if !self.workspace_modal_open {
            return None;
        }
        let p = self.palette();
        let accent = crate::ui::icons::parse_hex_color(&self.workspace_modal_color);
        let ws_idx = self
            .workspace_modal_edit_id
            .as_deref()
            .and_then(|id| self.tabs.workspaces.iter().position(|w| w.id == id))
            .unwrap_or(0);

        let colors = [
            "#f97316", "#3b82f6", "#10b981", "#a855f7", "#ec4899", "#06b6d4", "#eab308", "#f43f5e",
            "#84cc16",
        ];
        let mut color_row = row![].spacing(7).align_y(Alignment::Center);
        for hex in colors {
            let col = crate::ui::icons::parse_hex_color(hex);
            let selected = self.workspace_modal_color.eq_ignore_ascii_case(hex);
            color_row = color_row.push(
                button(Space::new().width(Length::Fixed(20.0)).height(Length::Fixed(20.0)))
                    .on_press(Message::WorkspaceModalColorSelected(hex.to_string()))
                    .padding(0)
                    .style(move |_, _| button::Style {
                        background: Some(Background::Color(col)),
                        border: Border {
                            color: if selected {
                                Color::WHITE
                            } else {
                                Color::TRANSPARENT
                            },
                            width: if selected { 2.0 } else { 0.0 },
                            radius: 99.0.into(),
                        },
                        ..button::Style::default()
                    }),
            );
        }

        let mut icon_row = row![].spacing(6).align_y(Alignment::Center);
        for &ikey in crate::ui::icons::WORKSPACE_ICON_KEYS {
            let selected = self.workspace_modal_icon == ikey;
            let handle = crate::ui::icons::icon_handle_colored(
                crate::ui::icons::workspace_icon_svg(ikey),
                if selected {
                    &self.workspace_modal_color
                } else {
                    "#a1a1aa"
                },
                16,
            );
            icon_row = icon_row.push(
                button(
                    container(image(handle).width(Length::Fixed(16.0)).height(Length::Fixed(16.0)))
                        .center_x(Length::Fill)
                        .center_y(Length::Fill),
                )
                .on_press(Message::WorkspaceModalIconSelected(ikey.to_string()))
                .padding(0)
                .width(Length::Fixed(30.0))
                .height(Length::Fixed(30.0))
                .style(move |_, status| button::Style {
                    background: Some(Background::Color(if selected {
                        Color::from_rgba(accent.r, accent.g, accent.b, 0.20)
                    } else if matches!(status, button::Status::Hovered) {
                        p.surface_hover
                    } else {
                        p.surface
                    })),
                    border: Border {
                        color: if selected { accent } else { p.border },
                        width: if selected { 1.4 } else { 1.0 },
                        radius: 8.0.into(),
                    },
                    ..button::Style::default()
                }),
            );
        }

        let chip = |label: &'static str, selected: bool, msg: Message| -> Element<'_, Message> {
            button(
                text(label)
                    .size(11.5)
                    .color(if selected { Color::WHITE } else { p.text_muted }),
            )
            .on_press(msg)
            .padding([5, 10])
            .style(move |_, status| button::Style {
                background: Some(Background::Color(if selected {
                    accent
                } else if matches!(status, button::Status::Hovered) {
                    p.surface_hover
                } else {
                    p.surface
                })),
                border: Border {
                    color: if selected { accent } else { p.border },
                    width: 1.0,
                    radius: 8.0.into(),
                },
                ..button::Style::default()
            })
            .into()
        };

        let theme_row = row![
            chip(
                "Global",
                self.workspace_modal_theme.is_none(),
                Message::WorkspaceModalThemeSelected(None)
            ),
            chip(
                "Dark",
                self.workspace_modal_theme.as_deref() == Some("dark"),
                Message::WorkspaceModalThemeSelected(Some("dark".to_string()))
            ),
            chip(
                "Light",
                self.workspace_modal_theme.as_deref() == Some("light"),
                Message::WorkspaceModalThemeSelected(Some("light".to_string()))
            ),
        ]
        .spacing(6);

        let wp_row = row![
            chip(
                "Global",
                self.workspace_modal_wallpaper.is_none(),
                Message::WorkspaceModalWallpaperSelected(None)
            ),
            chip(
                "BG 1",
                self.workspace_modal_wallpaper.as_deref() == Some("bg1"),
                Message::WorkspaceModalWallpaperSelected(Some("bg1".to_string()))
            ),
            chip(
                "BG 2",
                self.workspace_modal_wallpaper.as_deref() == Some("bg2"),
                Message::WorkspaceModalWallpaperSelected(Some("bg2".to_string()))
            ),
            chip(
                "Solid",
                self.workspace_modal_wallpaper.as_deref() == Some("obsidian"),
                Message::WorkspaceModalWallpaperSelected(Some("obsidian".to_string()))
            ),
            chip(
                "Black",
                self.workspace_modal_wallpaper.as_deref() == Some("pure_black"),
                Message::WorkspaceModalWallpaperSelected(Some("pure_black".to_string()))
            ),
        ]
        .spacing(6);

        let name_input = text_input("Space name", &self.workspace_modal_name)
            .on_input(Message::WorkspaceModalNameChanged)
            .on_submit(Message::SaveWorkspaceModal)
            .padding([8, 12])
            .size(13.5);

        let actions = row![
            Space::new().width(Length::Fill),
            button(text("Cancel").size(12.5).color(p.text_muted))
                .on_press(Message::CloseWorkspaceModal)
                .padding([7, 14])
                .style(move |_, status| button::Style {
                    background: Some(Background::Color(if matches!(status, button::Status::Hovered) {
                        p.surface_hover
                    } else {
                        p.surface
                    })),
                    border: Border {
                        color: p.border,
                        width: 1.0,
                        radius: 8.0.into(),
                    },
                    ..button::Style::default()
                }),
            button(text("Save").size(12.5).color(Color::WHITE))
                .on_press(Message::SaveWorkspaceModal)
                .padding([7, 16])
                .style(move |_, status| button::Style {
                    background: Some(Background::Color(if matches!(status, button::Status::Hovered) {
                        Color::from_rgba(accent.r, accent.g, accent.b, 0.85)
                    } else {
                        accent
                    })),
                    border: Border {
                        radius: 8.0.into(),
                        ..Border::default()
                    },
                    ..button::Style::default()
                }),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        let card = container(
            column![
                row![
                    text(format!("Customize Space {}", ws_idx + 1))
                        .size(15.5)
                        .color(p.text),
                    Space::new().width(Length::Fill),
                    text(format!("Ctrl+{}", ws_idx + 1))
                        .size(11.5)
                        .color(accent),
                ]
                .align_y(Alignment::Center),
                text("Each Space has its own accent, icon, theme, and wallpaper. Inactive Spaces auto-hibernate.")
                    .size(11.5)
                    .color(p.text_muted),
                name_input,
                column![text("Icon").size(11.5).color(p.text_muted), icon_row].spacing(5),
                column![text("Accent").size(11.5).color(p.text_muted), color_row].spacing(5),
                column![text("Theme").size(11.5).color(p.text_muted), theme_row].spacing(5),
                column![text("Startpage Wallpaper").size(11.5).color(p.text_muted), wp_row]
                    .spacing(5),
                actions,
            ]
            .spacing(11)
            .padding(18),
        )
        .width(Length::Fixed(376.0))
        .style(move |_| container::Style {
            background: Some(Background::Color(p.menu)),
            border: Border {
                color: p.border,
                width: 1.0,
                radius: 14.0.into(),
            },
            shadow: iced::Shadow {
                color: Color::from_rgba(0.0, 0.0, 0.0, 0.55),
                offset: iced::Vector::new(0.0, 12.0),
                blur_radius: 32.0,
            },
            ..container::Style::default()
        });

        Some(
            mouse_area(
                container(mouse_area(card).on_press(Message::GlanceNoop))
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .center_x(Length::Fill)
                    .center_y(Length::Fill)
                    .style(|_| container::Style {
                        background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.45))),
                        ..container::Style::default()
                    }),
            )
            .on_press(Message::CloseWorkspaceModal)
            .into(),
        )
    }

    pub(super) fn view_workspace_popover_overlay(&self) -> Option<Element<'_, Message>> {
        if !self.workspace_popover_open {
            return None;
        }
        let ws = self.tabs.active_workspace()?;
        let p = self.palette();
        let ws_col = crate::ui::icons::parse_hex_color(&ws.color_hex);
        let cur_idx = self
            .tabs
            .workspaces
            .iter()
            .position(|w| w.id == ws.id)
            .unwrap_or(0);
        let ws_icon = crate::ui::icons::icon_handle_colored(
            crate::ui::icons::workspace_icon_svg(&ws.icon),
            &ws.color_hex,
            18,
        );
        let tab_cnt = self.tabs.workspace_tab_count(&ws.id);
        let awake_cnt = self
            .tabs
            .tabs
            .iter()
            .filter(|t| t.workspace_id == ws.id && !t.is_sleeping())
            .count();

        let header = row![
            container(image(ws_icon).width(Length::Fixed(18.0)).height(Length::Fixed(18.0)))
                .width(Length::Fixed(34.0))
                .height(Length::Fixed(34.0))
                .center_x(Length::Fill)
                .center_y(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(Color::from_rgba(
                        ws_col.r, ws_col.g, ws_col.b, 0.18,
                    ))),
                    border: Border {
                        color: Color::from_rgba(ws_col.r, ws_col.g, ws_col.b, 0.50),
                        width: 1.0,
                        radius: 9.0.into(),
                    },
                    ..container::Style::default()
                }),
            column![
                row![
                    text(ws.name.clone()).size(14.0).color(p.text),
                    Space::new().width(Length::Fill),
                    text(format!("Ctrl+{}", cur_idx + 1))
                        .size(11.0)
                        .color(ws_col),
                ]
                .align_y(Alignment::Center),
                text(format!("{tab_cnt} tabs · {awake_cnt} awake"))
                    .size(11.0)
                    .color(p.text_muted),
            ]
            .spacing(2)
            .width(Length::Fill),
        ]
        .spacing(10)
        .align_y(Alignment::Center);

        // Compact 3x3 grid of all 9 Spaces for quick glance or 1-click jump
        let mut grid = column![].spacing(4);
        for chunk_start in (0..self.tabs.workspaces.len()).step_by(3) {
            let mut r = row![].spacing(4);
            for idx in chunk_start..(chunk_start + 3).min(self.tabs.workspaces.len()) {
                let w = &self.tabs.workspaces[idx];
                let is_cur = w.id == self.tabs.active_workspace_id;
                let col = crate::ui::icons::parse_hex_color(&w.color_hex);
                let ic = crate::ui::icons::icon_handle_colored(
                    crate::ui::icons::workspace_icon_svg(&w.icon),
                    if is_cur { &w.color_hex } else { "#a1a1aa" },
                    13,
                );
                let cnt = self.tabs.workspace_tab_count(&w.id);
                let short_n: String = w.name.chars().take(7).collect();
                let target_id = w.id.clone();
                r = r.push(
                    button(
                        column![
                            row![
                                image(ic).width(Length::Fixed(13.0)).height(Length::Fixed(13.0)),
                                Space::new().width(Length::Fill),
                                text(if cnt > 0 {
                                    format!("{cnt}")
                                } else {
                                    format!("{}", idx + 1)
                                })
                                .size(10.0)
                                .color(if is_cur { col } else { p.text_muted }),
                            ]
                            .align_y(Alignment::Center),
                            text(short_n)
                                .size(10.5)
                                .color(if is_cur { p.text } else { p.text_muted })
                                .wrapping(text::Wrapping::None),
                        ]
                        .spacing(3),
                    )
                    .on_press(Message::SwitchWorkspace(target_id))
                    .padding([6, 7])
                    .width(Length::Fill)
                    .style(move |_, status| button::Style {
                        background: Some(Background::Color(if is_cur {
                            Color::from_rgba(col.r, col.g, col.b, 0.18)
                        } else if matches!(status, button::Status::Hovered) {
                            p.surface_hover
                        } else {
                            p.surface
                        })),
                        border: Border {
                            color: if is_cur { col } else { p.border },
                            width: if is_cur { 1.3 } else { 1.0 },
                            radius: 8.0.into(),
                        },
                        ..button::Style::default()
                    }),
                );
            }
            grid = grid.push(r);
        }

        let footer = row![
            button(text("Customize").size(11.5).color(p.text))
                .on_press(Message::OpenWorkspaceModal(Some(ws.id.clone())))
                .padding([5, 10])
                .style(move |_, status| button::Style {
                    background: Some(Background::Color(if matches!(status, button::Status::Hovered) {
                        p.surface_hover
                    } else {
                        p.surface
                    })),
                    border: Border {
                        color: p.border,
                        width: 1.0,
                        radius: 7.0.into(),
                    },
                    ..button::Style::default()
                }),
            Space::new().width(Length::Fill),
            button(text("View All").size(11.5).color(ws_col))
                .on_press(Message::OpenAllWorkspacesModal)
                .padding([5, 10])
                .style(move |_, status| button::Style {
                    background: Some(Background::Color(if matches!(status, button::Status::Hovered) {
                        Color::from_rgba(ws_col.r, ws_col.g, ws_col.b, 0.22)
                    } else {
                        Color::from_rgba(ws_col.r, ws_col.g, ws_col.b, 0.12)
                    })),
                    border: Border {
                        color: Color::from_rgba(ws_col.r, ws_col.g, ws_col.b, 0.45),
                        width: 1.0,
                        radius: 7.0.into(),
                    },
                    ..button::Style::default()
                }),
        ]
        .align_y(Alignment::Center);

        let card = container(column![header, grid, footer].spacing(10).padding(12))
            .width(Length::Fixed(256.0))
            .style(move |_| container::Style {
                background: Some(Background::Color(p.menu)),
                border: Border {
                    color: p.border,
                    width: 1.0,
                    radius: 12.0.into(),
                },
                shadow: iced::Shadow {
                    color: Color::from_rgba(0.0, 0.0, 0.0, 0.50),
                    offset: iced::Vector::new(0.0, 10.0),
                    blur_radius: 28.0,
                },
                ..container::Style::default()
            });

        let left = if self.config.tabs.tab_layout == TabLayout::Horizontal {
            12.0
        } else if self.config.sidebar.position_right {
            (self.window_width - self.sidebar_width - 268.0).max(8.0)
        } else {
            self.sidebar_width + 8.0
        };
        let top = if self.config.tabs.tab_layout == TabLayout::Horizontal {
            42.0
        } else {
            (self.window_height - 280.0).max(48.0)
        };

        Some(
            mouse_area(
                container(mouse_area(card).on_press(Message::GlanceNoop))
                    .padding(iced::Padding {
                        top,
                        left,
                        right: 0.0,
                        bottom: 0.0,
                    })
                    .width(Length::Fill)
                    .height(Length::Fill),
            )
            .on_press(Message::CloseOverlays)
            .into(),
        )
    }

    pub(super) fn view_workspace_menu_overlay(&self) -> Option<Element<'_, Message>> {
        if !self.workspace_menu_open {
            return None;
        }
        let ws = self.tabs.active_workspace()?;
        let p = self.palette();
        let ws_col = crate::ui::icons::parse_hex_color(&ws.color_hex);
        let cur_idx = self
            .tabs
            .workspaces
            .iter()
            .position(|w| w.id == ws.id)
            .unwrap_or(0);

        let menu_btn = |label: &'static str, accent_txt: bool, msg: Message| -> Element<'_, Message> {
            let col = if accent_txt { ws_col } else { p.text };
            button(text(label).size(12.5).color(col))
                .on_press(msg)
                .padding([7, 11])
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
                })
                .into()
        };

        let col = column![
            container(
                row![
                    text(ws.name.clone()).size(11.5).color(p.text_muted),
                    Space::new().width(Length::Fill),
                    text(format!("Ctrl+{}", cur_idx + 1))
                        .size(10.5)
                        .color(ws_col),
                ]
                .align_y(Alignment::Center),
            )
            .padding([4, 10]),
            menu_btn(
                "Customize This Space",
                false,
                Message::OpenWorkspaceModal(Some(ws.id.clone())),
            ),
            menu_btn(
                "Sleep Inactive Spaces (Free RAM)",
                false,
                Message::SleepInactiveWorkspaces,
            ),
            container(Space::new().width(Length::Fill).height(Length::Fixed(1.0))).style(
                move |_| container::Style {
                    background: Some(Background::Color(p.divider)),
                    ..container::Style::default()
                },
            ),
            menu_btn(
                "View All Workspaces",
                true,
                Message::OpenAllWorkspacesModal,
            ),
        ]
        .spacing(2)
        .padding(6);

        let card = container(col)
            .width(Length::Fixed(228.0))
            .style(move |_| container::Style {
                background: Some(Background::Color(p.menu)),
                border: Border {
                    color: p.border,
                    width: 1.0,
                    radius: 11.0.into(),
                },
                shadow: iced::Shadow {
                    color: Color::from_rgba(0.0, 0.0, 0.0, 0.48),
                    offset: iced::Vector::new(0.0, 8.0),
                    blur_radius: 24.0,
                },
                ..container::Style::default()
            });

        let left = if self.config.tabs.tab_layout == TabLayout::Horizontal {
            12.0
        } else if self.config.sidebar.position_right {
            (self.window_width - self.sidebar_width - 236.0).max(8.0)
        } else {
            self.sidebar_width + 8.0
        };
        let top = if self.config.tabs.tab_layout == TabLayout::Horizontal {
            42.0
        } else {
            (self.window_height - 170.0).max(48.0)
        };

        Some(
            mouse_area(
                container(mouse_area(card).on_press(Message::GlanceNoop))
                    .padding(iced::Padding {
                        top,
                        left,
                        right: 0.0,
                        bottom: 0.0,
                    })
                    .width(Length::Fill)
                    .height(Length::Fill),
            )
            .on_press(Message::CloseOverlays)
            .into(),
        )
    }

    pub(super) fn view_all_workspaces_modal_overlay(&self) -> Option<Element<'_, Message>> {
        if !self.workspace_all_modal_open {
            return None;
        }
        let p = self.palette();
        let accent = self.ui_accent();

        let mut list = column![].spacing(6);
        for (idx, ws) in self.tabs.workspaces.iter().enumerate() {
            let is_cur = ws.id == self.tabs.active_workspace_id;
            let ws_col = crate::ui::icons::parse_hex_color(&ws.color_hex);
            let ws_icon = crate::ui::icons::icon_handle_colored(
                crate::ui::icons::workspace_icon_svg(&ws.icon),
                &ws.color_hex,
                16,
            );
            let tab_cnt = self.tabs.workspace_tab_count(&ws.id);
            let theme_lbl = ws
                .theme_override
                .as_deref()
                .unwrap_or("global");
            let wp_lbl = ws
                .wallpaper_override
                .as_deref()
                .unwrap_or("global");
            let switch_id = ws.id.clone();
            let edit_id = ws.id.clone();

            let row_card = container(
                row![
                    container(image(ws_icon).width(Length::Fixed(16.0)).height(Length::Fixed(16.0)))
                        .width(Length::Fixed(32.0))
                        .height(Length::Fixed(32.0))
                        .center_x(Length::Fill)
                        .center_y(Length::Fill)
                        .style(move |_| container::Style {
                            background: Some(Background::Color(Color::from_rgba(
                                ws_col.r, ws_col.g, ws_col.b, 0.16,
                            ))),
                            border: Border {
                                color: Color::from_rgba(ws_col.r, ws_col.g, ws_col.b, 0.50),
                                width: 1.0,
                                radius: 8.0.into(),
                            },
                            ..container::Style::default()
                        }),
                    column![
                        row![
                            text(ws.name.clone()).size(13.0).color(p.text),
                            text(format!("Ctrl+{}", idx + 1))
                                .size(10.5)
                                .color(ws_col),
                            if is_cur {
                                text("· Active").size(10.5).color(ws_col)
                            } else {
                                text("").size(10.5)
                            },
                        ]
                        .spacing(6)
                        .align_y(Alignment::Center),
                        text(format!("{tab_cnt} tabs · theme: {theme_lbl} · wp: {wp_lbl}"))
                            .size(11.0)
                            .color(p.text_muted),
                    ]
                    .spacing(2)
                    .width(Length::Fill),
                    button(text("Edit").size(11.5).color(p.text))
                        .on_press(Message::OpenWorkspaceModal(Some(edit_id)))
                        .padding([5, 11])
                        .style(move |_, status| button::Style {
                            background: Some(Background::Color(if matches!(status, button::Status::Hovered) {
                                p.surface_hover
                            } else {
                                p.surface
                            })),
                            border: Border {
                                color: p.border,
                                width: 1.0,
                                radius: 7.0.into(),
                            },
                            ..button::Style::default()
                        }),
                    button(text(if is_cur { "Open" } else { "Switch" }).size(11.5).color(if is_cur {
                        p.text_muted
                    } else {
                        Color::WHITE
                    }))
                        .on_press(Message::SwitchWorkspace(switch_id))
                        .padding([5, 11])
                        .style(move |_, status| button::Style {
                            background: Some(Background::Color(if is_cur {
                                p.surface
                            } else if matches!(status, button::Status::Hovered) {
                                Color::from_rgba(ws_col.r, ws_col.g, ws_col.b, 0.85)
                            } else {
                                ws_col
                            })),
                            border: Border {
                                color: if is_cur { p.border } else { ws_col },
                                width: 1.0,
                                radius: 7.0.into(),
                            },
                            ..button::Style::default()
                        }),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            )
            .padding([8, 10])
            .style(move |_| container::Style {
                background: Some(Background::Color(if is_cur {
                    Color::from_rgba(ws_col.r, ws_col.g, ws_col.b, 0.08)
                } else {
                    p.surface
                })),
                border: Border {
                    color: if is_cur { ws_col } else { p.border },
                    width: if is_cur { 1.2 } else { 1.0 },
                    radius: 10.0.into(),
                },
                ..container::Style::default()
            });

            list = list.push(row_card);
        }

        let card = container(
            column![
                row![
                    column![
                        text("All Workspaces").size(16.0).color(p.text),
                        text("Switch with Ctrl+1..9 or edit any Space's name, icon, accent, theme & wallpaper.")
                            .size(11.5)
                            .color(p.text_muted),
                    ]
                    .spacing(2),
                    Space::new().width(Length::Fill),
                    button(text("Done").size(12.0).color(Color::WHITE))
                        .on_press(Message::CloseAllWorkspacesModal)
                        .padding([6, 14])
                        .style(move |_, status| button::Style {
                            background: Some(Background::Color(if matches!(status, button::Status::Hovered) {
                                Color::from_rgba(accent.r, accent.g, accent.b, 0.85)
                            } else {
                                accent
                            })),
                            border: Border {
                                radius: 8.0.into(),
                                ..Border::default()
                            },
                            ..button::Style::default()
                        }),
                ]
                .align_y(Alignment::Center),
                crate::ui::viewport::boost_scrollable(
                    scrollable(list)
                        .direction(Self::slim_scrollbar_dir())
                        .style(Self::slim_scrollbar_style(self.is_light_theme()))
                        .height(Length::Fixed(420.0)),
                ),
            ]
            .spacing(12)
            .padding(18),
        )
        .width(Length::Fixed(520.0))
        .style(move |_| container::Style {
            background: Some(Background::Color(p.menu)),
            border: Border {
                color: p.border,
                width: 1.0,
                radius: 14.0.into(),
            },
            shadow: iced::Shadow {
                color: Color::from_rgba(0.0, 0.0, 0.0, 0.55),
                offset: iced::Vector::new(0.0, 12.0),
                blur_radius: 32.0,
            },
            ..container::Style::default()
        });

        Some(
            mouse_area(
                container(mouse_area(card).on_press(Message::GlanceNoop))
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .center_x(Length::Fill)
                    .center_y(Length::Fill)
                    .style(|_| container::Style {
                        background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.45))),
                        ..container::Style::default()
                    }),
            )
            .on_press(Message::CloseAllWorkspacesModal)
            .into(),
        )
    }

    pub(super) fn view_eco_dashboard_overlay(&self) -> Option<Element<'_, Message>> {
        if !self.eco_popover_open {
            return None;
        }
        let p = self.palette();
        let accent = self.ui_accent();
        let eco_on = self.effective_eco_mode();
        let global_stats = crate::engine::global_window_stats_snapshot();
        let (awake_tabs, sleeping_tabs, live_panels) = if global_stats.window_count > 0 {
            (
                global_stats.awake_tabs,
                global_stats.sleeping_tabs,
                global_stats.live_panels,
            )
        } else {
            let real_tabs: Vec<_> = self
                .tabs
                .tabs
                .iter()
                .filter(|t| !crate::ui::app::is_internal_page(&t.url) && !t.url.is_empty())
                .collect();
            (
                real_tabs.iter().filter(|t| !t.is_sleeping()).count(),
                self.tabs.tabs.iter().filter(|t| t.is_sleeping()).count(),
                self.web_panel_views.len(),
            )
        };
        let ram_str = if self.cached_process_ram_bytes > 0 {
            crate::storage::format_bytes(self.cached_process_ram_bytes)
        } else {
            "Measuring…".to_string()
        };

        let stat_box = |label: &'static str, val: String, col: Color| -> Element<'_, Message> {
            container(
                column![
                    text(val).size(15.0).color(col),
                    text(label).size(10.5).color(p.text_muted),
                ]
                .spacing(2)
                .align_x(Alignment::Center),
            )
            .padding([8, 6])
            .width(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(p.surface)),
                border: Border {
                    color: p.border,
                    width: 1.0,
                    radius: 9.0.into(),
                },
                ..container::Style::default()
            })
            .into()
        };

        let mut col = column![
            row![
                column![
                    text("Memory & Eco").size(14.5).color(p.text),
                    text(format!("Total Ixo RAM: {ram_str}"))
                        .size(11.5)
                        .color(accent),
                ]
                .spacing(2),
                Space::new().width(Length::Fill),
                button(
                    text(if self.config.performance.eco_mode {
                        "Eco: ON"
                    } else if eco_on {
                        "Eco: AUTO"
                    } else {
                        "Eco: OFF"
                    })
                    .size(11.0)
                    .color(if eco_on { Color::WHITE } else { p.text_muted }),
                )
                .on_press(Message::SettingEcoMode(!self.config.performance.eco_mode))
                .padding([5, 10])
                .style(move |_, status| button::Style {
                    background: Some(Background::Color(if eco_on {
                        Color::from_rgb8(0x16, 0xa3, 0x4a)
                    } else if matches!(status, button::Status::Hovered) {
                        p.surface_hover
                    } else {
                        p.surface
                    })),
                    border: Border {
                        color: if eco_on {
                            Color::from_rgb8(0x22, 0xc5, 0x5e)
                        } else {
                            p.border
                        },
                        width: 1.0,
                        radius: 8.0.into(),
                    },
                    ..button::Style::default()
                }),
            ]
            .align_y(Alignment::Center),
            row![
                stat_box("Awake Tabs", format!("{awake_tabs}"), p.text),
                stat_box(
                    "Sleeping (0 MB)",
                    format!("{sleeping_tabs}"),
                    Color::from_rgb8(0x22, 0xc5, 0x5e)
                ),
                stat_box("Side Panels", format!("{live_panels}"), p.text_muted),
            ]
            .spacing(6),
            {
                let freeze_on = self.config.performance.freeze_only_mode;
                let amber = Color::from_rgb8(0xf5, 0x9e, 0x0b);
                container(
                    row![
                        column![
                            text("Freeze Only (1h Sleep)").size(12.0).color(p.text),
                            text(if freeze_on {
                                "Active · freeze at 75s, sleep after 1h"
                            } else {
                                "No reload on tab switch · higher RAM"
                            })
                            .size(10.5)
                            .color(if freeze_on { amber } else { p.text_muted }),
                        ]
                        .spacing(1),
                        Space::new().width(Length::Fill),
                        button(
                            text(if freeze_on { "ON" } else { "OFF" })
                                .size(11.0)
                                .color(if freeze_on { Color::BLACK } else { p.text_muted }),
                        )
                        .on_press(if freeze_on {
                            Message::SettingFreezeOnlyMode(false)
                        } else {
                            Message::RequestEnableFreezeOnlyMode
                        })
                        .padding([5, 11])
                        .style(move |_, status| button::Style {
                            background: Some(Background::Color(if freeze_on {
                                amber
                            } else if matches!(status, button::Status::Hovered) {
                                p.surface_hover
                            } else {
                                p.pill_bg
                            })),
                            border: Border {
                                color: if freeze_on { amber } else { p.border },
                                width: 1.0,
                                radius: 8.0.into(),
                            },
                            ..button::Style::default()
                        }),
                    ]
                    .align_y(Alignment::Center)
                    .spacing(8),
                )
                .padding([8, 10])
                .width(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(if freeze_on {
                        Color::from_rgba(0.96, 0.62, 0.04, 0.10)
                    } else {
                        p.surface
                    })),
                    border: Border {
                        color: if freeze_on {
                            Color::from_rgba(0.96, 0.62, 0.04, 0.45)
                        } else {
                            p.border
                        },
                        width: 1.0,
                        radius: 9.0.into(),
                    },
                    ..container::Style::default()
                })
            },
            button(
                container(
                    text("Free RAM Now (Hibernate Idle Tabs)")
                        .size(12.5)
                        .color(Color::WHITE),
                )
                .width(Length::Fill)
                .center_x(Length::Fill),
            )
            .on_press(Message::FreeRamNow)
            .padding([9, 12])
            .width(Length::Fill)
            .style(move |_, status| button::Style {
                background: Some(Background::Color(if matches!(status, button::Status::Hovered) {
                    Color::from_rgba(accent.r, accent.g, accent.b, 0.85)
                } else {
                    accent
                })),
                border: Border {
                    radius: 9.0.into(),
                    ..Border::default()
                },
                ..button::Style::default()
            }),
            button(
                row![
                    text("Task Manager · See All Usages")
                        .size(12.0)
                        .color(p.text),
                    Space::new().width(Length::Fill),
                    text("Shift+Esc").size(10.5).color(p.text_muted),
                ]
                .align_y(Alignment::Center)
                .width(Length::Fill),
            )
            .on_press(Message::OpenTaskManager)
            .padding([8, 12])
            .width(Length::Fill)
            .style(move |_, status| button::Style {
                background: Some(Background::Color(if matches!(status, button::Status::Hovered) {
                    p.surface_hover
                } else {
                    p.surface
                })),
                border: Border {
                    color: p.border,
                    width: 1.0,
                    radius: 9.0.into(),
                },
                ..button::Style::default()
            }),
        ]
        .spacing(10)
        .padding(14);

        if let Some((at, ref msg)) = self.free_ram_toast {
            if at.elapsed().as_secs() < 6 {
                col = col.push(
                    container(
                        text(msg.clone())
                            .size(11.5)
                            .color(Color::from_rgb8(0x4a, 0xde, 0x80)),
                    )
                    .padding([6, 10])
                    .width(Length::Fill)
                    .style(|_| container::Style {
                        background: Some(Background::Color(Color::from_rgba(
                            0.13, 0.77, 0.37, 0.14,
                        ))),
                        border: Border {
                            color: Color::from_rgba(0.13, 0.77, 0.37, 0.40),
                            width: 1.0,
                            radius: 8.0.into(),
                        },
                        ..container::Style::default()
                    }),
                );
            }
        }

        let card = container(col)
            .width(Length::Fixed(316.0))
            .style(move |_| container::Style {
                background: Some(Background::Color(p.menu)),
                border: Border {
                    color: p.border,
                    width: 1.0,
                    radius: 13.0.into(),
                },
                shadow: iced::Shadow {
                    color: Color::from_rgba(0.0, 0.0, 0.0, 0.50),
                    offset: iced::Vector::new(0.0, 10.0),
                    blur_radius: 28.0,
                },
                ..container::Style::default()
            });

        let left = (self.window_width - 316.0 - 110.0).max(8.0);
        let top = self.popover_top_y() + 4.0;

        Some(
            mouse_area(
                container(mouse_area(card).on_press(Message::GlanceNoop))
                    .padding(iced::Padding {
                        top,
                        left,
                        right: 0.0,
                        bottom: 0.0,
                    })
                    .width(Length::Fill)
                    .height(Length::Fill),
            )
            .on_press(Message::CloseOverlays)
            .into(),
        )
    }

    pub(super) fn view_tools_popover_overlay(&self) -> Option<Element<'_, Message>> {
        use crate::ui::app::ActiveDrawer;
        if !self.tools_popover_open {
            return None;
        }
        let p = self.palette();
        let accent = self.ui_accent();
        let accent_soft = self.ui_accent_soft();

        let tile = |icon: image::Handle, label: &'static str, active: bool, msg: Message| -> Element<'_, Message> {
            button(
                row![
                    image(icon).width(Length::Fixed(15.0)).height(Length::Fixed(15.0)),
                    text(label).size(12.0).color(if active { accent } else { p.text }),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .on_press(msg)
            .padding([8, 10])
            .width(Length::Fill)
            .style(move |_, status| button::Style {
                background: Some(Background::Color(if active {
                    accent_soft
                } else if matches!(status, button::Status::Hovered) {
                    p.surface_hover
                } else {
                    p.surface
                })),
                border: Border {
                    color: if active { accent } else { p.border },
                    width: 1.0,
                    radius: 9.0.into(),
                },
                ..button::Style::default()
            })
            .into()
        };

        let grid = column![
            row![
                text("Browser Tools").size(13.0).color(p.text),
                Space::new().width(Length::Fill),
                text("Quick access").size(11.0).color(p.text_muted),
            ]
            .align_y(Alignment::Center),
            row![
                tile(
                    if self.active_drawer == ActiveDrawer::Bookmarks {
                        self.icons.star_filled.clone()
                    } else {
                        self.icons.star.clone()
                    },
                    "Bookmarks",
                    self.active_drawer == ActiveDrawer::Bookmarks,
                    Message::ToggleBookmarksDrawer,
                ),
                tile(
                    self.icons.history.clone(),
                    "History",
                    self.active_drawer == ActiveDrawer::History,
                    Message::ToggleHistoryDrawer,
                ),
            ]
            .spacing(8),
            row![
                tile(
                    self.icons.key.clone(),
                    "Passwords",
                    self.active_drawer == ActiveDrawer::Passwords,
                    Message::TogglePasswordsDrawer,
                ),
                tile(
                    self.icons.download.clone(),
                    "Downloads",
                    false,
                    Message::OpenInternalPage("ixo://downloads".to_string()),
                ),
            ]
            .spacing(8),
            row![
                tile(
                    self.icons.scratchpad.clone(),
                    "Scratchpad",
                    self.active_drawer == ActiveDrawer::Scratchpad,
                    Message::ToggleScratchpadDrawer,
                ),
                tile(
                    self.icons.settings.clone(),
                    "Customize",
                    self.active_drawer == ActiveDrawer::Customize,
                    Message::ToggleCustomizeDrawer,
                ),
            ]
            .spacing(8),
            container(Space::new().width(Length::Fill).height(Length::Fixed(1.0))).style(move |_| {
                container::Style {
                    background: Some(Background::Color(p.divider)),
                    ..container::Style::default()
                }
            }),
            button(
                row![
                    image(self.icons.settings.clone())
                        .width(Length::Fixed(14.0))
                        .height(Length::Fixed(14.0)),
                    text("Open Ixo Settings").size(12.0).color(accent),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .on_press(Message::OpenInternalPage("ixo://settings".to_string()))
            .padding([7, 10])
            .width(Length::Fill)
            .style(move |_, status| button::Style {
                background: if matches!(status, button::Status::Hovered) {
                    Some(Background::Color(accent_soft))
                } else {
                    None
                },
                border: Border {
                    radius: 8.0.into(),
                    ..Border::default()
                },
                ..button::Style::default()
            }),
        ]
        .spacing(8)
        .padding(12);

        let card_w = 272.0;
        let card = container(grid)
            .width(Length::Fixed(card_w))
            .style(move |_| container::Style {
                background: Some(Background::Color(p.menu)),
                border: Border {
                    color: p.border,
                    width: 1.0,
                    radius: 13.0.into(),
                },
                shadow: iced::Shadow {
                    color: Color::from_rgba(0.0, 0.0, 0.0, 0.50),
                    offset: iced::Vector::new(0.0, 10.0),
                    blur_radius: 28.0,
                },
                ..container::Style::default()
            });

        let sb_w = self.sidebar_width;
        let left = if self.config.sidebar.position_right {
            (self.window_width - sb_w - card_w - 10.0).max(8.0)
        } else {
            (sb_w + 10.0).min((self.window_width - card_w - 8.0).max(8.0))
        };
        let top = (self.window_height - 248.0).max(self.popover_top_y() + 8.0);

        Some(
            mouse_area(
                container(mouse_area(card).on_press(Message::GlanceNoop))
                    .padding(iced::Padding {
                        top,
                        left,
                        right: 0.0,
                        bottom: 0.0,
                    })
                    .width(Length::Fill)
                    .height(Length::Fill),
            )
            .on_press(Message::CloseOverlays)
            .into(),
        )
    }

    pub(super) fn view_video_download_popover_overlay(&self) -> Option<Element<'_, Message>> {
        if !self.video_dl_popover_open {
            return None;
        }
        let active_url = self.tabs.active_tab().map(|t| t.url.as_str()).unwrap_or("");
        let site = crate::browser::video_download::detect_video_site(active_url)?;
        let p = self.palette();
        let accent = self.ui_accent();
        let accent_soft = self.ui_accent_soft();
        let has_ytdlp = self.video_dl_has_ytdlp.unwrap_or(false);

        let mut body = column![
            row![
                text("Download Video").size(13.5).color(p.text),
                Space::new().width(Length::Fill),
                container(text(site).size(10.5).color(accent))
                    .padding([2, 7])
                    .style(move |_| container::Style {
                        background: Some(Background::Color(accent_soft)),
                        border: Border {
                            color: Color::from_rgba(accent.r, accent.g, accent.b, 0.45),
                            width: 1.0,
                            radius: 999.0.into(),
                        },
                        ..container::Style::default()
                    }),
            ]
            .align_y(Alignment::Center),
        ]
        .spacing(10)
        .padding(14);

        if has_ytdlp {
            let quality_btn = |q: crate::browser::video_download::VideoQuality,
                               sub: &'static str|
             -> Element<'_, Message> {
                button(
                    row![
                        text(q.label()).size(12.5).color(p.text),
                        Space::new().width(Length::Fill),
                        text(sub).size(11.0).color(p.text_muted),
                    ]
                    .align_y(Alignment::Center),
                )
                .on_press(Message::StartVideoDownload(q))
                .padding([8, 11])
                .width(Length::Fill)
                .style(move |_, status| button::Style {
                    background: Some(Background::Color(if matches!(status, button::Status::Hovered) {
                        p.surface_hover
                    } else {
                        p.surface
                    })),
                    border: Border {
                        color: if matches!(status, button::Status::Hovered) {
                            accent
                        } else {
                            p.border
                        },
                        width: 1.0,
                        radius: 9.0.into(),
                    },
                    ..button::Style::default()
                })
                .into()
            };
            body = body
                .push(quality_btn(
                    crate::browser::video_download::VideoQuality::Best1080p,
                    "Best up to 1080p",
                ))
                .push(quality_btn(
                    crate::browser::video_download::VideoQuality::Standard720p,
                    "Lighter file",
                ))
                .push(quality_btn(
                    crate::browser::video_download::VideoQuality::AudioMp3,
                    "Audio only",
                ))
                .push(
                    text("Saves to your Downloads folder via yt-dlp.")
                        .size(11.0)
                        .color(p.text_muted),
                );
        } else {
            let hint = crate::browser::video_download::install_hint();
            let installing = self.video_dl_installing;
            let mut install_btn = button(
                text(if installing {
                    "Installing yt-dlp…"
                } else {
                    "Install yt-dlp (1-Click)"
                })
                .size(12.0)
                .color(Color::BLACK),
            )
            .padding([8, 12])
            .width(Length::Fill)
            .style(move |_, status| Self::themed_accent_btn_style(accent, status, 8.0));
            if !installing {
                install_btn = install_btn.on_press(Message::InstallYtDlp);
            }
            body = body
                .push(
                    text("yt-dlp is needed once to download TikTok, Instagram & YouTube videos (0 MB added to Ixo):")
                        .size(11.5)
                        .color(p.text_muted),
                )
                .push(install_btn)
                .push(
                    row![
                        container(text(hint).size(11.0).color(p.text_muted))
                            .padding([5, 8])
                            .width(Length::Fill)
                            .style(move |_| container::Style {
                                background: Some(Background::Color(p.input_bg)),
                                border: Border {
                                    color: p.border,
                                    width: 1.0,
                                    radius: 7.0.into(),
                                },
                                ..container::Style::default()
                            }),
                        button(text("Copy").size(11.0).color(p.text))
                            .on_press(Message::CopyVideoInstallHint)
                            .padding([5, 9])
                            .style(move |_, status| button::Style {
                                background: Some(Background::Color(if matches!(status, button::Status::Hovered) {
                                    p.surface_hover
                                } else {
                                    p.surface
                                })),
                                border: Border {
                                    color: p.border,
                                    width: 1.0,
                                    radius: 7.0.into(),
                                },
                                ..button::Style::default()
                            }),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                );
        }

        if let Some((is_err, ref msg)) = self.video_dl_status {
            let col = if is_err {
                Color::from_rgb8(0xf8, 0x71, 0x71)
            } else {
                accent
            };
            body = body.push(text(msg).size(11.0).color(col));
        }

        let card_w = 296.0;
        let card = container(body)
            .width(Length::Fixed(card_w))
            .style(move |_| container::Style {
                background: Some(Background::Color(p.menu)),
                border: Border {
                    color: p.border,
                    width: 1.0,
                    radius: 13.0.into(),
                },
                shadow: iced::Shadow {
                    color: Color::from_rgba(0.0, 0.0, 0.0, 0.50),
                    offset: iced::Vector::new(0.0, 10.0),
                    blur_radius: 28.0,
                },
                ..container::Style::default()
            });

        let left = ((self.window_width * 0.5) + 60.0).min((self.window_width - card_w - 16.0).max(8.0));
        let top = self.popover_top_y() + 4.0;

        Some(
            mouse_area(
                container(mouse_area(card).on_press(Message::GlanceNoop))
                    .padding(iced::Padding {
                        top,
                        left,
                        right: 0.0,
                        bottom: 0.0,
                    })
                    .width(Length::Fill)
                    .height(Length::Fill),
            )
            .on_press(Message::CloseOverlays)
            .into(),
        )
    }

    pub(super) fn build_command_palette_items(&self) -> Vec<CommandPaletteItem> {
        let q = self.cmd_palette_query.trim().to_ascii_lowercase();
        let mut scored: Vec<(i32, CommandPaletteItem)> = Vec::new();
        let mut push_item = |category: &'static str,
                             title: String,
                             subtitle: String,
                             shortcut: String,
                             action: Message,
                             base_bonus: i32| {
            let score = if q.is_empty() {
                base_bonus
            } else {
                let s1 = fuzzy_match_score(&q, &title);
                let s2 = fuzzy_match_score(&q, &subtitle).map(|v| v - 10);
                let s3 = fuzzy_match_score(&q, category).map(|v| v - 18);
                match [s1, s2, s3].into_iter().flatten().max() {
                    Some(v) => v + base_bonus / 10,
                    None => return,
                }
            };
            scored.push((
                score,
                CommandPaletteItem {
                    category,
                    title,
                    subtitle,
                    shortcut,
                    action,
                },
            ));
        };

        // 1. Built-in power actions
        let actions: Vec<(&str, &str, &str, Message)> = vec![
            (
                "Free RAM Now",
                "Hibernate idle tabs & trim memory",
                "",
                Message::FreeRamNow,
            ),
            (
                "Task Manager",
                "Inspect real tabs, subframes, workers & OS processes",
                "Shift+Esc",
                Message::OpenTaskManager,
            ),
            (
                "Toggle Eco Mode",
                "Switch battery & memory saver mode",
                "",
                Message::SettingEcoMode(!self.config.performance.eco_mode),
            ),
            (
                "Toggle Reader Mode",
                "Distraction-free article reading",
                "",
                Message::ToggleReaderMode,
            ),
            (
                "Quick Scratchpad",
                "Open local scratchpad.md notes drawer",
                "",
                Message::ToggleScratchpadDrawer,
            ),
            (
                "View All Workspaces",
                "Inspect & customize all 9 Spaces",
                "",
                Message::OpenAllWorkspacesModal,
            ),
            ("New Tab", "Open a new tab in current Space", "Ctrl+T", Message::NewTab),
            (
                "New Window",
                "Open a new browser window sharing this profile",
                "Ctrl+N",
                Message::NewWindow,
            ),
            (
                "New Private Window",
                "Open an isolated private window",
                "Ctrl+Shift+N",
                Message::NewPrivateWindow,
            ),
            (
                "Ixo AI Side Panel",
                "Open BYOK / Local Ollama AI assistant",
                "",
                Message::ToggleAiDrawer,
            ),
            (
                "Reminders (Local Tasks & Alarms)",
                "Schedule desktop / ntfy.sh / .ics reminders",
                "",
                Message::OpenRemindersDrawer,
            ),
            (
                "AI: Summarize Page (/tldr)",
                "Bullet-point summary of the active tab",
                "/tldr",
                Message::AiRunSkill("/tldr".to_string()),
            ),
            (
                "AI: Explain Page (/explain)",
                "Explain this page simply and clearly",
                "/explain",
                Message::AiRunSkill("/explain".to_string()),
            ),
            (
                "AI: Draft Reply (/email)",
                "Draft a concise reply from this page",
                "/email",
                Message::AiRunSkill("/email".to_string()),
            ),
            (
                "AI: Translate Page (/translate)",
                "Translate main content or selection",
                "/translate",
                Message::AiRunSkill("/translate".to_string()),
            ),
            (
                "Reopen Closed Tab",
                "Restore last closed tab",
                "Ctrl+Shift+T",
                Message::ReopenClosedTab,
            ),
            (
                "Toggle Split View",
                "Side-by-side dual tab view",
                "Ctrl+Shift+S",
                Message::ToggleSplitView,
            ),
            (
                "Toggle Sidebar",
                "Expand or collapse sidebar",
                "Ctrl+B",
                Message::ToggleSidebar,
            ),
            (
                "Open Extensions",
                "Manage userscripts & micro-extensions",
                "",
                Message::OpenInternalPage("ixo://extensions".to_string()),
            ),
            (
                "Open Downloads",
                "View parallel Turbo downloads",
                "Ctrl+J",
                Message::OpenInternalPage("ixo://downloads".to_string()),
            ),
            (
                "Open History",
                "Browse visited pages",
                "Ctrl+H",
                Message::OpenInternalPage("ixo://history".to_string()),
            ),
            (
                "Open Settings",
                "Configure Ixo preferences",
                "Ctrl+,",
                Message::OpenInternalPage("ixo://settings".to_string()),
            ),
            (
                "Check for Updates",
                "Check GitHub Releases for a newer Ixo version",
                "",
                Message::UpdaterCheckNow,
            ),
            (
                "What's New in Ixo",
                "View highlights & fixes for this version",
                "",
                Message::OpenInternalPage("ixo://whats-new".to_string()),
            ),
            (
                "Developer Tools",
                "Inspect active webpage",
                "F12",
                Message::ToggleDevTools,
            ),
        ];
        for (title, sub, kb, msg) in actions {
            push_item(
                "Action",
                title.to_string(),
                sub.to_string(),
                kb.to_string(),
                msg,
                100,
            );
        }

        // 2. Workspaces (Spaces 1..9)
        for (idx, ws) in self.tabs.workspaces.iter().enumerate() {
            let cnt = self.tabs.workspace_tab_count(&ws.id);
            push_item(
                "Space",
                format!("Switch to {}", ws.name),
                format!("{cnt} tab(s)"),
                format!("Ctrl+{}", idx + 1),
                Message::SwitchWorkspace(ws.id.clone()),
                90,
            );
        }

        // 3. Open Tabs across all Spaces
        for tab in &self.tabs.tabs {
            let ws_name = self
                .tabs
                .workspaces
                .iter()
                .find(|w| w.id == tab.workspace_id)
                .map(|w| w.name.as_str())
                .unwrap_or("Space");
            push_item(
                "Tab",
                tab.title.clone(),
                format!("{ws_name} · {}", tab.url),
                if tab.is_sleeping() {
                    "Sleeping".to_string()
                } else {
                    String::new()
                },
                Message::SwitchTab(tab.id),
                95,
            );
        }

        // 4. Web Panels
        for (idx, wp) in self.config.web_panels.iter().enumerate() {
            push_item(
                "Panel",
                wp.title.clone(),
                wp.url.clone(),
                String::new(),
                Message::ToggleWebPanel(idx),
                80,
            );
        }

        // 5. Bookmarks & History (when typing a query)
        if !q.is_empty() {
            for bm in &self.bookmarks.entries {
                if bm.is_separator() {
                    continue;
                }
                push_item(
                    "Bookmark",
                    bm.title.clone(),
                    bm.url.clone(),
                    String::new(),
                    Message::OpenShortcut(bm.url.clone()),
                    70,
                );
            }
            for h in self.history.entries.iter().take(80) {
                push_item(
                    "History",
                    if h.title.is_empty() {
                        h.url.clone()
                    } else {
                        h.title.clone()
                    },
                    h.url.clone(),
                    String::new(),
                    Message::OpenShortcut(h.url.clone()),
                    60,
                );
            }
        }

        scored.sort_by(|a, b| b.0.cmp(&a.0));
        scored.into_iter().take(10).map(|(_, it)| it).collect()
    }

    pub(super) fn view_command_palette_overlay(&self) -> Option<Element<'_, Message>> {
        if !self.cmd_palette_open {
            return None;
        }
        let p = self.palette();
        let accent = self.ui_accent();
        let items = self.build_command_palette_items();
        let selected_idx = self.cmd_palette_selected.min(items.len().saturating_sub(1));

        let input = text_input(
            "Jump to tab, Space, bookmark, history, or run action...",
            &self.cmd_palette_query,
        )
        .id(self.cmd_palette_input_id.clone())
        .on_input(Message::CommandPaletteQueryChanged)
        .on_submit(Message::CommandPaletteSubmit)
        .padding([11, 14])
        .size(14.5);

        let mut list = column![].spacing(3);
        if items.is_empty() {
            list = list.push(
                container(text("No matching commands or pages").size(12.5).color(p.text_muted))
                    .padding([16, 12])
                    .center_x(Length::Fill),
            );
        } else {
            for (i, item) in items.iter().enumerate() {
                let is_sel = i == selected_idx;
                let badge_col = match item.category {
                    "Action" => accent,
                    "Space" => Color::from_rgb8(0x3b, 0x82, 0xf6),
                    "Tab" => Color::from_rgb8(0x10, 0xb9, 0x81),
                    "Panel" => Color::from_rgb8(0xa8, 0x55, 0xf7),
                    "Bookmark" => Color::from_rgb8(0xea, 0xb3, 0x08),
                    _ => p.text_muted,
                };
                let short_title: String = if item.title.chars().count() > 44 {
                    format!("{}…", item.title.chars().take(43).collect::<String>())
                } else {
                    item.title.clone()
                };
                let short_sub: String = if item.subtitle.chars().count() > 54 {
                    format!("{}…", item.subtitle.chars().take(53).collect::<String>())
                } else {
                    item.subtitle.clone()
                };
                let row_el = button(
                    row![
                        container(text(item.category).size(10.0).color(badge_col))
                            .padding([2, 7])
                            .style(move |_| container::Style {
                                background: Some(Background::Color(Color::from_rgba(
                                    badge_col.r,
                                    badge_col.g,
                                    badge_col.b,
                                    0.15,
                                ))),
                                border: Border {
                                    color: Color::from_rgba(
                                        badge_col.r,
                                        badge_col.g,
                                        badge_col.b,
                                        0.40,
                                    ),
                                    width: 1.0,
                                    radius: 6.0.into(),
                                },
                                ..container::Style::default()
                            }),
                        column![
                            text(short_title)
                                .size(13.0)
                                .color(p.text)
                                .wrapping(text::Wrapping::None),
                            text(short_sub)
                                .size(10.5)
                                .color(p.text_muted)
                                .wrapping(text::Wrapping::None),
                        ]
                        .spacing(1)
                        .width(Length::Fill),
                        if !item.shortcut.is_empty() {
                            container(text(item.shortcut.clone()).size(10.5).color(p.text_muted))
                                .padding([2, 7])
                                .style(move |_| container::Style {
                                    background: Some(Background::Color(p.surface)),
                                    border: Border {
                                        color: p.border,
                                        width: 1.0,
                                        radius: 5.0.into(),
                                    },
                                    ..container::Style::default()
                                })
                        } else {
                            container(Space::new().width(Length::Fixed(0.0)))
                        },
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                )
                .on_press(Message::CommandPaletteExecute(i))
                .padding([8, 10])
                .width(Length::Fill)
                .style(move |_, status| button::Style {
                    background: Some(Background::Color(if is_sel {
                        Color::from_rgba(accent.r, accent.g, accent.b, 0.16)
                    } else if matches!(status, button::Status::Hovered) {
                        p.surface_hover
                    } else {
                        Color::TRANSPARENT
                    })),
                    border: Border {
                        color: if is_sel { accent } else { Color::TRANSPARENT },
                        width: if is_sel { 1.0 } else { 0.0 },
                        radius: 9.0.into(),
                    },
                    ..button::Style::default()
                });
                list = list.push(row_el);
            }
        }

        let card = container(
            column![
                input,
                crate::ui::viewport::boost_scrollable(
                    scrollable(list)
                        .direction(Self::slim_scrollbar_dir())
                        .style(Self::slim_scrollbar_style(self.is_light_theme()))
                        .height(Length::Shrink),
                ),
                row![
                    text("↑↓ navigate · Enter run · Esc close")
                        .size(10.5)
                        .color(p.text_muted),
                    Space::new().width(Length::Fill),
                    text("Ixo Command Palette").size(10.5).color(accent),
                ]
                .padding([2, 6]),
            ]
            .spacing(8)
            .padding(12),
        )
        .width(Length::Fixed(560.0))
        .max_height(520.0)
        .style(move |_| container::Style {
            background: Some(Background::Color(p.menu)),
            border: Border {
                color: p.border,
                width: 1.0,
                radius: 14.0.into(),
            },
            shadow: iced::Shadow {
                color: Color::from_rgba(0.0, 0.0, 0.0, 0.58),
                offset: iced::Vector::new(0.0, 14.0),
                blur_radius: 36.0,
            },
            ..container::Style::default()
        });

        Some(
            mouse_area(
                container(mouse_area(card).on_press(Message::GlanceNoop))
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .center_x(Length::Fill)
                    .padding(iced::Padding {
                        top: 88.0,
                        right: 16.0,
                        bottom: 16.0,
                        left: 16.0,
                    })
                    .style(|_| container::Style {
                        background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.42))),
                        ..container::Style::default()
                    }),
            )
            .on_press(Message::CloseCommandPalette)
            .into(),
        )
    }
}

pub(super) struct CommandPaletteItem {
    pub(super) category: &'static str,
    pub(super) title: String,
    pub(super) subtitle: String,
    pub(super) shortcut: String,
    pub(super) action: Message,
}

fn fuzzy_match_score(query: &str, haystack: &str) -> Option<i32> {
    if query.is_empty() {
        return Some(0);
    }
    let h = haystack.to_ascii_lowercase();
    if h == query {
        return Some(120);
    }
    if h.starts_with(query) {
        return Some(100);
    }
    if h.contains(query) {
        return Some(80);
    }
    // Subsequence fuzzy match (e.g. "fr" -> "Free RAM Now")
    let mut score = 45i32;
    let mut prev_pos: Option<usize> = None;
    let mut search_from = 0usize;
    for ch in query.chars() {
        let rel = h[search_from..].find(ch)?;
        let pos = search_from + rel;
        if let Some(pp) = prev_pos {
            if pos == pp + 1 {
                score += 6;
            }
        }
        if pos == 0
            || h.as_bytes()
                .get(pos.wrapping_sub(1))
                .map(|b| !b.is_ascii_alphanumeric())
                .unwrap_or(false)
        {
            score += 8;
        }
        prev_pos = Some(pos);
        search_from = pos + ch.len_utf8();
    }
    Some(score)
}
