use std::path::Path;

use iced::widget::{
    button, checkbox, column, container, horizontal_rule, image, mouse_area, row, scrollable, text,
    text_input, Space,
};
use iced::{Alignment, Background, Border, Color, Element, Length};

use crate::storage::{format_bytes, DownloadEntry, DownloadStatus};
use crate::ui::app::{
    ActiveDrawer, ChromeContextMenu, Message, ShoclawApp, ACCENT, ACCENT_SOFT, BG_CARD, BG_MENU,
    BG_SURFACE, BORDER_SUBTLE, TEXT_MUTED, TEXT_PRIMARY,
};
use crate::ui::loading::PopoverArrow;

fn slim_scrollbar() -> scrollable::Direction {
    scrollable::Direction::Vertical(
        scrollable::Scrollbar::new()
            .width(5)
            .margin(2)
            .scroller_width(5),
    )
}

fn file_icon_for(icons: &crate::ui::app::CachedIcons, filename: &str) -> image::Handle {
    let ext = filename
        .rsplit('.')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "bmp" | "ico" => icons.file_image.clone(),
        "mp4" | "mkv" | "webm" | "mov" | "avi" => icons.file_video.clone(),
        "mp3" | "wav" | "flac" | "ogg" | "m4a" => icons.file_audio.clone(),
        "zip" | "tar" | "gz" | "xz" | "7z" | "rar" => icons.file_archive.clone(),
        "pdf" | "doc" | "docx" | "txt" | "md" | "csv" | "xlsx" | "pptx" => icons.file_doc.clone(),
        _ => icons.file_generic.clone(),
    }
}

fn dl_status_line(dl: &DownloadEntry) -> String {
    match dl.status {
        DownloadStatus::InProgress => {
            if dl.total_bytes > 0 {
                let pct = ((dl.received_bytes as f64 / dl.total_bytes as f64) * 100.0).min(100.0);
                format!(
                    "{}/s · {} / {} ({:.0}%)",
                    format_bytes(dl.speed_bytes_per_sec),
                    format_bytes(dl.received_bytes),
                    format_bytes(dl.total_bytes),
                    pct
                )
            } else {
                format!(
                    "Downloading — {} ({}/s)",
                    format_bytes(dl.received_bytes),
                    format_bytes(dl.speed_bytes_per_sec)
                )
            }
        }
        DownloadStatus::Completed => {
            let missing = !dl.destination.is_empty() && !Path::new(&dl.destination).exists();
            if missing {
                "File moved or missing".to_string()
            } else if dl.total_bytes > 0 {
                format!("Completed — {}", format_bytes(dl.total_bytes))
            } else {
                "Completed".to_string()
            }
        }
        DownloadStatus::Canceled => "Canceled".to_string(),
        DownloadStatus::Failed => "Failed".to_string(),
    }
}

impl ShoclawApp {
    /// Unified sliding side drawer (Bookmarks / History / Passwords).
    pub(super) fn view_sliding_drawer(&self) -> Option<Element<'_, Message>> {
        if self.drawer_width <= 2.0 {
            return None;
        }
        let inner: Element<'_, Message> = match self.drawer_display {
            ActiveDrawer::Bookmarks => self.view_bookmarks_drawer_inner(),
            ActiveDrawer::History => self.view_history_drawer_inner(),
            ActiveDrawer::Passwords => self.view_passwords_drawer_inner(),
            ActiveDrawer::Customize => self.view_customize_drawer_inner(),
            ActiveDrawer::None => Space::new(Length::Fill, Length::Fill).into(),
        };

        Some(
            container(inner)
                .width(Length::Fixed(self.drawer_width))
                .height(Length::Fill)
                .clip(true)
                .style(|_| container::Style {
                    background: Some(Background::Color(Color::from_rgb8(0x0f, 0x11, 0x18))),
                    border: Border {
                        color: Color::from_rgb8(0x1e, 0x22, 0x2e),
                        width: 1.0,
                        ..Border::default()
                    },
                    ..container::Style::default()
                })
                .into(),
        )
    }

    fn view_customize_drawer_inner(&self) -> Element<'_, Message> {
        let is_vert = self.config.tabs.tab_layout == crate::config::TabLayout::Vertical;
        let is_hidden = self.layout.mode == crate::config::SidebarMode::Hidden;

        let accent = self.ui_accent();
        let tool_row = |ico: image::Handle, label: &'static str, val: bool, msg: fn(bool) -> Message| {
            row![
                checkbox("", val)
                    .on_toggle(msg)
                    .size(16)
                    .style(Self::themed_checkbox_style(accent)),
                image(ico).width(Length::Fixed(16.0)).height(Length::Fixed(16.0)),
                text(label).size(13).color(TEXT_PRIMARY),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
        };

        column![
            row![
                text("Customize sidebar").size(14).color(TEXT_PRIMARY),
                Space::with_width(Length::Fill),
                Self::svg_btn(self.icons.close.clone(), 12.0, Message::CloseDrawer, true),
            ]
            .align_y(Alignment::Center),
            Space::with_height(4),
            text("Settings").size(12.5).color(TEXT_MUTED),
            checkbox("Vertical tabs", is_vert)
                .on_toggle(|v| {
                    Message::SettingSidebarLayout(
                        if v {
                            crate::config::TabLayout::Vertical
                        } else {
                            crate::config::TabLayout::Horizontal
                        },
                        self.layout.mode,
                    )
                })
                .size(16)
                .text_size(13)
                .style(Self::themed_checkbox_style(accent)),
            container(
                column![
                    checkbox("Expand sidebar on hover", self.config.sidebar.expand_on_hover)
                        .on_toggle(Message::SettingSidebarHoverExpand)
                        .size(16)
                        .text_size(13)
                        .style(Self::themed_checkbox_style(accent)),
                    checkbox("Hide tabs and sidebar", is_hidden)
                        .on_toggle(Message::SettingSidebarHide)
                        .size(16)
                        .text_size(13)
                        .style(Self::themed_checkbox_style(accent)),
                ]
                .spacing(10),
            )
            .padding(iced::Padding {
                top: 0.0,
                left: 18.0,
                right: 0.0,
                bottom: 0.0,
            }),
            checkbox("Move sidebar to the right", self.config.sidebar.position_right)
                .on_toggle(Message::SettingSidebarRight)
                .size(16)
                .text_size(13)
                .style(Self::themed_checkbox_style(accent)),
            Space::with_height(10),
            text("Tools").size(12.5).color(TEXT_MUTED),
            tool_row(
                self.icons.star.clone(),
                "Bookmarks",
                self.config.sidebar.show_bookmarks,
                Message::SettingSidebarToolBookmarks,
            ),
            tool_row(
                self.icons.history.clone(),
                "History",
                self.config.sidebar.show_history,
                Message::SettingSidebarToolHistory,
            ),
            tool_row(
                self.icons.key.clone(),
                "Passwords",
                self.config.sidebar.show_passwords,
                Message::SettingSidebarToolPasswords,
            ),
            tool_row(
                self.icons.download.clone(),
                "Downloads",
                self.config.sidebar.show_downloads,
                Message::SettingSidebarToolDownloads,
            ),
            Space::with_height(Length::Fill),
            container(Space::new(Length::Fill, Length::Fixed(1.0))).style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgb8(0x1f, 0x23, 0x30))),
                ..container::Style::default()
            }),
            button(
                row![
                    image(self.icons.settings.clone())
                        .width(Length::Fixed(16.0))
                        .height(Length::Fixed(16.0)),
                    text("Manage Shoclaw settings").size(12.5).color(ACCENT),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .on_press(Message::OpenInternalPage("shoclaw://settings".to_string()))
            .padding([8, 6])
            .width(Length::Fill)
            .style(|_, status| button::Style {
                background: if matches!(status, button::Status::Hovered) {
                    Some(Background::Color(Color::from_rgb8(0x21, 0x18, 0x13)))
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
        .spacing(10)
        .padding(14)
        .into()
    }

    fn view_history_drawer_inner(&self) -> Element<'_, Message> {
        let q = self.history_search.trim().to_lowercase();
        let search = text_input("Search history...", &self.history_search)
            .on_input(Message::HistorySearchChanged)
            .padding([8, 12])
            .size(12.5)
            .style(|_, status| text_input::Style {
                background: Background::Color(Color::from_rgb8(0x13, 0x16, 0x1f)),
                border: Border {
                    color: if matches!(status, text_input::Status::Focused) {
                        Color::from_rgb8(0xd9, 0x66, 0x1a)
                    } else {
                        Color::from_rgb8(0x26, 0x2a, 0x36)
                    },
                    width: 1.2,
                    radius: 999.0.into(),
                },
                icon: TEXT_MUTED,
                placeholder: TEXT_MUTED,
                value: TEXT_PRIMARY,
                selection: ACCENT_SOFT,
            });

        let cdp_host = format!("127.0.0.1:{}", crate::engine::cdp_port());
        let mut list = column![].spacing(2);
        let filtered: Vec<_> = self
            .history
            .entries
            .iter()
            .filter(|h| {
                !h.url.contains("chrome-devtools-frontend")
                    && !h.url.contains(&cdp_host)
                    && !h.url.starts_with("view-source:")
                    && (q.is_empty()
                        || h.title.to_lowercase().contains(&q)
                        || h.url.to_lowercase().contains(&q))
            })
            .take(80)
            .collect();

        if filtered.is_empty() {
            list = list.push(
                container(text("No browsing history yet.").size(12).color(TEXT_MUTED))
                    .padding([12, 4]),
            );
        } else {
            let mut last_date = String::new();
            for h in filtered {
                if h.visited_date != last_date {
                    last_date = h.visited_date.clone();
                    list = list.push(
                        container(text(last_date.clone()).size(12).color(TEXT_MUTED))
                            .padding([6, 4]),
                    );
                }
                let u = h.url.clone();
                let title = if h.title.chars().count() > 24 {
                    format!("{}…", h.title.chars().take(23).collect::<String>())
                } else {
                    h.title.clone()
                };
                let btn = button(
                    row![
                        self.tab_visual(&h.url, false, 15.0),
                        text(title)
                            .size(12.5)
                            .color(TEXT_PRIMARY)
                            .wrapping(text::Wrapping::None),
                        Space::with_width(Length::Fill),
                        text(h.visited_at.clone()).size(11).color(TEXT_MUTED),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .on_press(Message::OpenShortcut(u))
                .padding([7, 8])
                .width(Length::Fill)
                .style(|_, status| button::Style {
                    background: if matches!(status, button::Status::Hovered) {
                        Some(Background::Color(Color::from_rgb8(0x1c, 0x20, 0x2b)))
                    } else {
                        None
                    },
                    border: Border {
                        radius: 7.0.into(),
                        ..Border::default()
                    },
                    ..button::Style::default()
                });
                list = list.push(btn);
            }
        }

        column![
            row![
                text("History").size(14.5).color(TEXT_PRIMARY),
                Space::with_width(Length::Fill),
                Self::svg_btn(self.icons.close.clone(), 12.0, Message::CloseDrawer, true),
            ]
            .spacing(4)
            .align_y(Alignment::Center),
            search,
            scrollable(
                container(list).padding(iced::Padding {
                    top: 0.0,
                    right: 14.0,
                    bottom: 0.0,
                    left: 0.0,
                }),
            )
            .direction(slim_scrollbar())
            .height(Length::Fill),
            button(
                container(text("Clear History").size(12).color(Color::from_rgb8(0xf8, 0x71, 0x71)))
                    .center_x(Length::Fill)
            )
            .on_press(Message::ClearHistory)
            .padding([7, 10])
            .width(Length::Fill)
            .style(|_, status| button::Style {
                background: Some(Background::Color(if matches!(
                    status,
                    button::Status::Hovered
                ) {
                    Color::from_rgb8(0x2a, 0x16, 0x18)
                } else {
                    Color::from_rgb8(0x16, 0x19, 0x22)
                })),
                border: Border {
                    radius: 8.0.into(),
                    ..Border::default()
                },
                ..button::Style::default()
            }),
        ]
        .spacing(10)
        .padding(14)
        .into()
    }

    fn view_passwords_drawer_inner(&self) -> Element<'_, Message> {
        let locked = !self.config.privacy.primary_password_hash.is_empty() && !self.vault_unlocked;

        if locked {
            return column![
                row![
                    text("Passwords").size(15).color(TEXT_PRIMARY),
                    Space::with_width(Length::Fill),
                    Self::svg_btn(self.icons.close.clone(), 12.0, Message::CloseDrawer, true),
                ]
                .align_y(Alignment::Center),
                Space::with_height(24),
                text("Vault Locked").size(14).color(TEXT_PRIMARY),
                text("Enter your Primary Password to view saved logins.")
                    .size(12)
                    .color(TEXT_MUTED),
                text_input("Primary password...", &self.vault_unlock_input)
                    .secure(true)
                    .on_input(Message::VaultUnlockInputChanged)
                    .on_submit(Message::UnlockVault)
                    .padding([8, 10])
                    .size(13),
                button(container(text("Unlock Vault").size(12.5).color(TEXT_PRIMARY)).center_x(Length::Fill))
                    .on_press(Message::UnlockVault)
                    .padding([8, 12])
                    .width(Length::Fill)
                    .style(|_, status| Self::accent_btn_style(status, 8.0)),
            ]
            .spacing(10)
            .padding(14)
            .into();
        }

        let q = self.pw_search.trim().to_lowercase();
        let search = text_input("Search logins...", &self.pw_search)
            .on_input(Message::PwSearchChanged)
            .padding([8, 12])
            .size(12.5)
            .style(|_, status| text_input::Style {
                background: Background::Color(Color::from_rgb8(0x13, 0x16, 0x1f)),
                border: Border {
                    color: if matches!(status, text_input::Status::Focused) {
                        Color::from_rgb8(0xd9, 0x66, 0x1a)
                    } else {
                        Color::from_rgb8(0x26, 0x2a, 0x36)
                    },
                    width: 1.2,
                    radius: 999.0.into(),
                },
                icon: TEXT_MUTED,
                placeholder: TEXT_MUTED,
                value: TEXT_PRIMARY,
                selection: ACCENT_SOFT,
            });

        let mut list = column![].spacing(6);
        let filtered: Vec<_> = self
            .passwords
            .entries
            .iter()
            .filter(|p| {
                q.is_empty()
                    || p.origin.to_lowercase().contains(&q)
                    || p.username.to_lowercase().contains(&q)
            })
            .collect();

        if filtered.is_empty() {
            list = list.push(
                container(text("No saved passwords yet.").size(12).color(TEXT_MUTED))
                    .padding([12, 4]),
            );
        } else {
            for entry in filtered {
                let id = entry.id;
                let revealed = self.pw_revealed_ids.contains(&id);
                let pw_text = if revealed {
                    entry.password.clone()
                } else {
                    "••••••••••••".to_string()
                };
                let host = entry
                    .origin
                    .trim_start_matches("https://")
                    .trim_start_matches("http://")
                    .to_string();
                let card = container(
                    column![
                        row![
                            text(host).size(12.5).color(TEXT_PRIMARY),
                            Space::with_width(Length::Fill),
                            Self::svg_btn(
                                self.icons.close_tab.clone(),
                                10.0,
                                Message::DeletePassword(id),
                                true
                            ),
                        ]
                        .align_y(Alignment::Center),
                        row![
                            text(entry.username.clone()).size(11.5).color(TEXT_MUTED),
                            Space::with_width(Length::Fill),
                            button(text("Copy").size(10.5).color(ACCENT))
                                .on_press(Message::CopyText(entry.username.clone()))
                                .padding([2, 6])
                                .style(|_, _| button::Style {
                                    background: None,
                                    ..button::Style::default()
                                }),
                        ]
                        .align_y(Alignment::Center),
                        row![
                            text(pw_text).size(11.5).color(TEXT_PRIMARY),
                            Space::with_width(Length::Fill),
                            button(text(if revealed { "Hide" } else { "Show" }).size(10.5).color(TEXT_MUTED))
                                .on_press(Message::ToggleRevealPassword(id))
                                .padding([2, 5])
                                .style(|_, _| button::Style {
                                    background: None,
                                    ..button::Style::default()
                                }),
                            button(text("Copy").size(10.5).color(ACCENT))
                                .on_press(Message::CopyText(entry.password.clone()))
                                .padding([2, 6])
                                .style(|_, _| button::Style {
                                    background: None,
                                    ..button::Style::default()
                                }),
                        ]
                        .align_y(Alignment::Center),
                    ]
                    .spacing(3),
                )
                .padding(8)
                .width(Length::Fill)
                .style(|_| container::Style {
                    background: Some(Background::Color(BG_SURFACE)),
                    border: Border {
                        radius: 8.0.into(),
                        ..Border::default()
                    },
                    ..container::Style::default()
                });
                list = list.push(card);
            }
        }

        let mut col = column![
            row![
                text("Passwords").size(15).color(TEXT_PRIMARY),
                Space::with_width(Length::Fill),
                button(text("+ Add").size(11.5).color(ACCENT))
                    .on_press(Message::ToggleAddPassword)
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
                Self::svg_btn(self.icons.close.clone(), 12.0, Message::CloseDrawer, true),
            ]
            .spacing(4)
            .align_y(Alignment::Center),
            search,
        ]
        .spacing(8)
        .padding(12);

        if self.pw_adding {
            let add_form = container(
                column![
                    text_input("https://example.com", &self.pw_add_origin)
                        .on_input(Message::PwAddOriginChanged)
                        .padding([6, 8])
                        .size(12),
                    text_input("Username / Email", &self.pw_add_user)
                        .on_input(Message::PwAddUserChanged)
                        .padding([6, 8])
                        .size(12),
                    row![
                        text_input("Password", &self.pw_add_pass)
                            .on_input(Message::PwAddPassChanged)
                            .padding([6, 8])
                            .size(12)
                            .width(Length::Fill),
                        button(text("Gen").size(11).color(ACCENT))
                            .on_press(Message::GeneratePassword)
                            .padding([6, 8])
                            .style(|_, _| button::Style {
                                background: Some(Background::Color(ACCENT_SOFT)),
                                border: Border {
                                    radius: 6.0.into(),
                                    ..Border::default()
                                },
                                ..button::Style::default()
                            }),
                    ]
                    .spacing(4),
                    button(container(text("Save Login").size(12).color(TEXT_PRIMARY)).center_x(Length::Fill))
                        .on_press(Message::ConfirmAddPassword)
                        .padding([6, 10])
                        .width(Length::Fill)
                        .style(|_, status| Self::accent_btn_style(status, 7.0)),
                ]
                .spacing(6),
            )
            .padding(8)
            .style(|_| container::Style {
                background: Some(Background::Color(BG_CARD)),
                border: Border {
                    radius: 8.0.into(),
                    ..Border::default()
                },
                ..container::Style::default()
            });
            col = col.push(add_form);
        }

        col = col
            .push(
                scrollable(
                    container(list).padding(iced::Padding {
                        top: 0.0,
                        right: 12.0,
                        bottom: 0.0,
                        left: 0.0,
                    }),
                )
                .direction(slim_scrollbar())
                .height(Length::Fill),
            )
            .push(
            row![
                button(container(text("Import CSV").size(11.5).color(TEXT_PRIMARY)).center_x(Length::Fill))
                    .on_press(Message::ImportPasswordsCsv)
                    .padding([6, 8])
                    .width(Length::Fill)
                    .style(|_, status| button::Style {
                        background: Some(Background::Color(if matches!(status, button::Status::Hovered) {
                            ACCENT_SOFT
                        } else {
                            BG_SURFACE
                        })),
                        border: Border {
                            radius: 7.0.into(),
                            ..Border::default()
                        },
                        ..button::Style::default()
                    }),
                button(container(text("Export CSV").size(11.5).color(TEXT_PRIMARY)).center_x(Length::Fill))
                    .on_press(Message::ExportPasswordsCsv)
                    .padding([6, 8])
                    .width(Length::Fill)
                    .style(|_, status| button::Style {
                        background: Some(Background::Color(if matches!(status, button::Status::Hovered) {
                            ACCENT_SOFT
                        } else {
                            BG_SURFACE
                        })),
                        border: Border {
                            radius: 7.0.into(),
                            ..Border::default()
                        },
                        ..button::Style::default()
                    }),
            ]
            .spacing(6),
        );

        col.into()
    }

    /// Firefox-style Downloads Popover anchored top-right.
    pub(super) fn view_downloads_popover_overlay(&self) -> Option<Element<'_, Message>> {
        let p = if self.dl_pop_anim.is_some() {
            self.dl_pop_progress.clamp(0.0, 1.0)
        } else if self.downloads_popover_open {
            1.0
        } else {
            return None;
        };
        if p <= 0.01 && !self.downloads_popover_open {
            return None;
        }
        let mut list = column![].spacing(6);
        if self.downloads.entries.is_empty() {
            list = list.push(
                container(text("No downloads yet.").size(12.5).color(TEXT_MUTED)).padding([16, 8]),
            );
        } else {
            for dl in self.downloads.entries.iter().take(6) {
                list = list.push(self.view_download_row(dl));
            }
        }

        let pop_bg = Color::from_rgba(0x18 as f32 / 255.0, 0x1a as f32 / 255.0, 0x22 as f32 / 255.0, p);
        let pop_border = Color::from_rgba(0x2c as f32 / 255.0, 0x30 as f32 / 255.0, 0x3e as f32 / 255.0, p);

        let card = container(
            column![
                container(text("Downloads").size(13.5).color(Color::from_rgb8(0xd4, 0xd4, 0xd8)))
                    .padding([2, 4]),
                list,
                container(Space::new(Length::Fill, Length::Fixed(1.0))).style(|_| container::Style {
                    background: Some(Background::Color(Color::from_rgb8(0x26, 0x2a, 0x36))),
                    ..container::Style::default()
                }),
                button(
                    container(
                        text("Show all downloads")
                            .size(12.5)
                            .color(Color::from_rgb8(0xd4, 0xd4, 0xd8)),
                    )
                    .center_x(Length::Fill)
                )
                .on_press(Message::OpenInternalPage("shoclaw://downloads".to_string()))
                .padding([8, 10])
                .width(Length::Fill)
                .style(|_, status| button::Style {
                    background: if matches!(status, button::Status::Hovered) {
                        Some(Background::Color(Color::from_rgb8(0x24, 0x28, 0x34)))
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
            .spacing(10)
            .padding(12),
        )
        .width(Length::Fixed(340.0))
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
            self.popover_horizontal_placement(340.0, (self.window_width - 170.0).max(200.0));
        let top_y = (self.popover_top_y() - 10.0) + 10.0 * p;
        let popover_with_arrow = column![
            container(PopoverArrow::up(pop_bg, pop_border))
                .width(Length::Fixed(340.0))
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
                container(popover_with_arrow)
                    .padding(iced::Padding {
                        top: top_y,
                        right: 0.0,
                        bottom: 16.0,
                        left: card_left,
                    })
                    .width(Length::Fill)
                    .height(Length::Fill),
            )
            .on_press(Message::CloseOverlays)
            .into(),
        )
    }

    pub(super) fn view_download_row<'a>(&'a self, dl: &'a DownloadEntry) -> Element<'a, Message> {
        let icon_img = image(file_icon_for(&self.icons, &dl.filename))
            .width(Length::Fixed(24.0))
            .height(Length::Fixed(24.0));

        let fname = if dl.filename.chars().count() > 28 {
            format!("{}…", dl.filename.chars().take(27).collect::<String>())
        } else {
            dl.filename.clone()
        };
        let status_txt = dl_status_line(dl);
        let mut info_col = column![text(fname).size(13).color(Color::from_rgb8(0xe4, 0xe4, 0xe7))]
            .spacing(4)
            .width(Length::Fill);

        if dl.status == DownloadStatus::InProgress && dl.total_bytes > 0 {
            let pct = ((dl.received_bytes as f64 / dl.total_bytes as f64) * 100.0)
                .clamp(1.0, 100.0)
                .round() as u16;
            let rem = 100u16.saturating_sub(pct);
            let mut track_row = row![container(Space::new(Length::Fill, Length::Fixed(4.0)))
                .width(Length::FillPortion(pct))
                .style(|_| container::Style {
                    background: Some(Background::Color(Color::from_rgb8(0x93, 0xb8, 0xf8))),
                    border: Border {
                        radius: 2.0.into(),
                        ..Border::default()
                    },
                    ..container::Style::default()
                })];
            if rem > 0 {
                track_row = track_row.push(Space::with_width(Length::FillPortion(rem)));
            }
            let bar = container(track_row)
                .width(Length::Fill)
                .height(Length::Fixed(4.0))
                .style(|_| container::Style {
                    background: Some(Background::Color(Color::from_rgb8(0x2e, 0x33, 0x42))),
                    border: Border {
                        radius: 2.0.into(),
                        ..Border::default()
                    },
                    ..container::Style::default()
                });
            info_col = info_col.push(bar);
        }

        info_col = info_col.push(
            text(status_txt)
                .size(11.5)
                .color(Color::from_rgb8(0x94, 0x98, 0xa6)),
        );

        let dl_id = dl.id;
        let dl_path = dl.destination.clone();
        let dl_url = dl.url.clone();

        let action_btn: Element<'_, Message> = match dl.status {
            DownloadStatus::InProgress => Self::svg_btn(
                self.icons.close.clone(),
                12.0,
                Message::CancelDownload(dl_id),
                true,
            ),
            DownloadStatus::Canceled | DownloadStatus::Failed => Self::svg_btn(
                self.icons.reload.clone(),
                13.0,
                Message::RetryDownload(dl_url),
                true,
            ),
            DownloadStatus::Completed => button(
                container(
                    image(self.icons.folder_muted.clone())
                        .width(Length::Fixed(14.0))
                        .height(Length::Fixed(14.0)),
                )
                .width(Length::Fill)
                .height(Length::Fill)
                .center_x(Length::Fill)
                .center_y(Length::Fill),
            )
            .on_press(Message::RevealDownload(dl_path.clone()))
            .padding(0)
            .width(Length::Fixed(30.0))
            .height(Length::Fixed(30.0))
            .style(|_, status| button::Style {
                background: if matches!(status, button::Status::Hovered) {
                    Some(Background::Color(Color::from_rgb8(0x2e, 0x33, 0x42)))
                } else {
                    None
                },
                border: Border {
                    radius: 7.0.into(),
                    ..Border::default()
                },
                ..button::Style::default()
            })
            .into(),
        };

        let row_content = row![
            button(
                row![icon_img, info_col]
                    .spacing(12)
                    .align_y(Alignment::Center)
                    .width(Length::Fill),
            )
            .on_press(Message::OpenDownloadFile(dl_path))
            .padding([8, 10])
            .width(Length::Fill)
            .style(|_, status| button::Style {
                background: if matches!(status, button::Status::Hovered) {
                    Some(Background::Color(Color::from_rgb8(0x24, 0x28, 0x34)))
                } else {
                    None
                },
                border: Border {
                    radius: 8.0.into(),
                    ..Border::default()
                },
                ..button::Style::default()
            }),
            action_btn,
        ]
        .spacing(4)
        .align_y(Alignment::Center);

        mouse_area(
            container(row_content)
                .width(Length::Fill)
                .padding([2, 4])
                .style(|_| container::Style {
                    background: Some(Background::Color(Color::from_rgb8(0x20, 0x23, 0x2d))),
                    border: Border {
                        radius: 8.0.into(),
                        ..Border::default()
                    },
                    ..container::Style::default()
                }),
        )
        .on_right_press(Message::OpenDownloadMenu(dl_id))
        .into()
    }

    /// Full-page internal Downloads Library (`shoclaw://downloads`).
    pub(super) fn view_downloads_page(&self) -> Element<'_, Message> {
        let mut list = column![].spacing(8);
        if self.downloads.entries.is_empty() {
            list = list.push(
                container(text("No downloads yet.").size(14).color(TEXT_MUTED)).padding(24),
            );
        } else {
            for dl in &self.downloads.entries {
                list = list.push(self.view_download_row(dl));
            }
        }

        let body = column![
            row![
                text("Downloads").size(24).color(TEXT_PRIMARY),
                Space::with_width(Length::Fill),
                button(text("Open Downloads Folder").size(12.5).color(TEXT_PRIMARY))
                    .on_press(Message::OpenDownloadsFolder)
                    .padding([8, 14])
                    .style(|_, status| button::Style {
                        background: Some(Background::Color(if matches!(status, button::Status::Hovered) {
                            ACCENT_SOFT
                        } else {
                            BG_SURFACE
                        })),
                        border: Border {
                            radius: 8.0.into(),
                            ..Border::default()
                        },
                        ..button::Style::default()
                    }),
                button(text("Clear Completed").size(12.5).color(TEXT_MUTED))
                    .on_press(Message::ClearCompletedDownloads)
                    .padding([8, 14])
                    .style(|_, status| button::Style {
                        background: Some(Background::Color(if matches!(status, button::Status::Hovered) {
                            ACCENT_SOFT
                        } else {
                            BG_SURFACE
                        })),
                        border: Border {
                            radius: 8.0.into(),
                            ..Border::default()
                        },
                        ..button::Style::default()
                    }),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
            scrollable(list).height(Length::Fill),
        ]
        .spacing(16)
        .padding(32)
        .max_width(820);

        container(body)
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgb8(0x0e, 0x11, 0x17))),
                ..container::Style::default()
            })
            .into()
    }

    /// Full-page internal History View (`shoclaw://history`).
    pub(super) fn view_history_page(&self) -> Element<'_, Message> {
        let q = self.history_search.trim().to_lowercase();
        let mut list = column![].spacing(6);
        for h in self
            .history
            .entries
            .iter()
            .filter(|h| {
                q.is_empty()
                    || h.title.to_lowercase().contains(&q)
                    || h.url.to_lowercase().contains(&q)
            })
            .take(150)
        {
            let u = h.url.clone();
            let row_btn = button(
                row![
                    self.tab_visual(&h.url, false, 16.0),
                    text(h.title.clone()).size(13).color(TEXT_PRIMARY),
                    Space::with_width(Length::Fill),
                    text(h.visited_at.clone()).size(11.5).color(TEXT_MUTED),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            )
            .on_press(Message::OpenShortcut(u))
            .padding([10, 12])
            .width(Length::Fill)
            .style(|_, status| button::Style {
                background: Some(Background::Color(if matches!(status, button::Status::Hovered) {
                    ACCENT_SOFT
                } else {
                    BG_SURFACE
                })),
                border: Border {
                    radius: 8.0.into(),
                    ..Border::default()
                },
                ..button::Style::default()
            });
            list = list.push(row_btn);
        }

        let body = column![
            row![
                text("History").size(24).color(TEXT_PRIMARY),
                Space::with_width(Length::Fill),
                text_input("Search history...", &self.history_search)
                    .on_input(Message::HistorySearchChanged)
                    .padding([8, 12])
                    .width(Length::Fixed(260.0)),
                button(text("Clear History").size(12.5).color(Color::from_rgb8(0xf8, 0x71, 0x71)))
                    .on_press(Message::ClearHistory)
                    .padding([8, 14])
                    .style(|_, _| button::Style {
                        background: Some(Background::Color(BG_SURFACE)),
                        border: Border {
                            radius: 8.0.into(),
                            ..Border::default()
                        },
                        ..button::Style::default()
                    }),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
            scrollable(list).height(Length::Fill),
        ]
        .spacing(16)
        .padding(32)
        .max_width(860);

        container(body)
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgb8(0x0e, 0x11, 0x17))),
                ..container::Style::default()
            })
            .into()
    }

    /// Right-click context menu for a download row.
    pub(super) fn view_download_menu_overlay(&self) -> Option<Element<'_, Message>> {
        let dl_id = self.download_menu_id?;
        let dl = self.downloads.entries.iter().find(|d| d.id == dl_id)?;
        let path = dl.destination.clone();
        let url = dl.url.clone();

        let item = |label: &'static str, msg: Message| {
            button(text(label).size(12.5).color(TEXT_PRIMARY))
                .on_press(msg)
                .padding([7, 12])
                .width(Length::Fill)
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
                })
        };

        let card = container(
            column![
                item("Show in Folder", Message::RevealDownload(path.clone())),
                item("Go To Download Page", Message::OpenShortcut(url.clone())),
                item("Copy Download Link", Message::CopyText(url)),
                horizontal_rule(1),
                item("Delete File", Message::DeleteDownloadFile(dl_id)),
                item("Remove From History", Message::RemoveDownloadEntry(dl_id)),
                item("Clear Completed", Message::ClearCompletedDownloads),
            ]
            .spacing(2)
            .padding(6)
            .width(Length::Fixed(210.0)),
        )
        .style(|_| container::Style {
            background: Some(Background::Color(BG_MENU)),
            border: Border {
                color: BORDER_SUBTLE,
                width: 1.0,
                radius: 10.0.into(),
            },
            ..container::Style::default()
        });

        Some(
            mouse_area(
                container(card)
                    .padding([90, 28])
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .align_x(iced::alignment::Horizontal::Right),
            )
            .on_press(Message::CloseOverlays)
            .into(),
        )
    }

    /// Webpage Right-Click Context Menu overlay (v0.9.0 1:1 parity with 4-icon header bar).
    pub(super) fn view_web_context_menu_overlay(&self) -> Option<Element<'_, Message>> {
        let ctx = self.web_ctx_menu.as_ref()?;
        let divider = || {
            container(
                container(Space::new(Length::Fill, Length::Fixed(1.0))).style(|_| container::Style {
                    background: Some(Background::Color(Color::from_rgb8(0x26, 0x2a, 0x36))),
                    ..container::Style::default()
                }),
            )
            .padding([4, 6])
        };
        let item = |label: &'static str, msg: Message| {
            button(text(label).size(12.5).color(Color::from_rgb8(0xe4, 0xe4, 0xe7)))
                .on_press(msg)
                .padding([7, 12])
                .width(Length::Fill)
                .style(|_, status| button::Style {
                    background: if matches!(status, button::Status::Hovered) {
                        Some(Background::Color(Color::from_rgb8(0x24, 0x28, 0x34)))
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

        let is_bm = self.bookmarks.entries.iter().any(|b| b.url == ctx.page_url);
        let nav_icon = |ico: image::Handle, enabled: bool, msg: Message| -> Element<'_, Message> {
            let mut b = button(
                container(
                    image(ico)
                        .width(Length::Fixed(15.0))
                        .height(Length::Fixed(15.0)),
                )
                .width(Length::Fill)
                .height(Length::Fill)
                .center_x(Length::Fill)
                .center_y(Length::Fill),
            )
            .padding(0)
            .width(Length::Fill)
            .height(Length::Fixed(32.0))
            .style(move |_, status| button::Style {
                background: if enabled && matches!(status, button::Status::Hovered) {
                    Some(Background::Color(Color::from_rgb8(0x24, 0x28, 0x34)))
                } else {
                    None
                },
                border: Border {
                    radius: 7.0.into(),
                    ..Border::default()
                },
                ..button::Style::default()
            });
            if enabled {
                b = b.on_press(msg);
            }
            b.into()
        };

        let top_bar = row![
            nav_icon(
                if ctx.can_back {
                    self.icons.back_on.clone()
                } else {
                    self.icons.back_off.clone()
                },
                ctx.can_back,
                Message::GoBack,
            ),
            nav_icon(
                if ctx.can_fwd {
                    self.icons.fwd_on.clone()
                } else {
                    self.icons.fwd_off.clone()
                },
                ctx.can_fwd,
                Message::GoForward,
            ),
            nav_icon(self.icons.reload.clone(), true, Message::StopOrReload),
            nav_icon(
                if is_bm {
                    self.icons.star_filled.clone()
                } else {
                    self.icons.star.clone()
                },
                !ctx.page_url.is_empty(),
                Message::ToggleBookmarkPopover,
            ),
        ]
        .spacing(4)
        .align_y(Alignment::Center);

        let mut col = column![top_bar, divider()]
            .spacing(2)
            .padding(8)
            .width(Length::Fixed(230.0));

        if !ctx.link_url.is_empty() {
            col = col
                .push(item(
                    "Open Link in New Tab",
                    Message::OpenShortcut(ctx.link_url.clone()),
                ))
                .push(item(
                    "Copy Link Address",
                    Message::CopyText(ctx.link_url.clone()),
                ))
                .push(item(
                    "Save Link As...",
                    Message::SaveMediaAs(ctx.link_url.clone()),
                ))
                .push(divider());
        }
        if ctx.has_image && !ctx.source_url.is_empty() {
            col = col
                .push(item(
                    "Save Image As...",
                    Message::SaveMediaAs(ctx.source_url.clone()),
                ))
                .push(item(
                    "Open Image in New Tab",
                    Message::OpenShortcut(ctx.source_url.clone()),
                ))
                .push(item(
                    "Copy Image Address",
                    Message::CopyText(ctx.source_url.clone()),
                ))
                .push(divider());
        }
        if !ctx.selection.is_empty() {
            col = col
                .push(item("Copy", Message::CopyText(ctx.selection.clone())))
                .push(divider());
        }
        if !ctx.page_url.is_empty() {
            col = col.push(item(
                "Save Page As...",
                Message::SaveMediaAs(ctx.page_url.clone()),
            ));
        }
        col = col.push(item("Select All", Message::SelectAllActivePage));
        col = col.push(divider());
        if !ctx.page_url.is_empty() && !ctx.page_url.starts_with("view-source:") {
            col = col.push(item(
                "View Page Source",
                Message::OpenShortcut(format!("view-source:{}", ctx.page_url)),
            ));
        }
        col = col.push(item("Inspect", Message::InspectElementAt(ctx.x, ctx.y)));

        let card = container(col).style(|_| container::Style {
            background: Some(Background::Color(Color::from_rgb8(0x18, 0x1a, 0x22))),
            border: Border {
                color: Color::from_rgb8(0x2c, 0x30, 0x3e),
                width: 1.0,
                radius: 12.0.into(),
            },
            ..container::Style::default()
        });

        let pad_left = (ctx.x as f32 + self.sidebar_width).clamp(16.0, 960.0);
        let pad_top = (ctx.y as f32 + 44.0).clamp(48.0, 560.0);

        Some(
            mouse_area(
                container(card)
                    .padding(iced::Padding {
                        top: pad_top,
                        left: pad_left,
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

    /// Right-click context menus for URL bar, Topbar, Download button, Sidebar empty area, and '+' New Tab button.
    pub(super) fn view_chrome_context_menu_overlay(&self) -> Option<Element<'_, Message>> {
        let (kind, mx, my) = self.chrome_ctx_menu?;
        let divider = || {
            container(
                container(Space::new(Length::Fill, Length::Fixed(1.0))).style(|_| container::Style {
                    background: Some(Background::Color(Color::from_rgb8(0x26, 0x2a, 0x36))),
                    ..container::Style::default()
                }),
            )
            .padding([4, 6])
        };
        let item = |label: &'static str, msg: Message, enabled: bool| -> Element<'_, Message> {
            let txt_col = if enabled {
                Color::from_rgb8(0xe4, 0xe4, 0xe7)
            } else {
                Color::from_rgb8(0x6b, 0x70, 0x80)
            };
            let mut b = button(text(label).size(12.5).color(txt_col))
                .padding([7, 12])
                .width(Length::Fill)
                .style(move |_, status| button::Style {
                    background: if enabled && matches!(status, button::Status::Hovered) {
                        Some(Background::Color(Color::from_rgb8(0x24, 0x28, 0x34)))
                    } else {
                        None
                    },
                    border: Border {
                        radius: 6.0.into(),
                        ..Border::default()
                    },
                    ..button::Style::default()
                });
            if enabled {
                b = b.on_press(msg);
            }
            b.into()
        };

        let check_item = |label: &'static str, checked: bool, msg: Message| -> Element<'_, Message> {
            let icon_slot: Element<'_, Message> = if checked {
                image(self.icons.check.clone())
                    .width(Length::Fixed(13.0))
                    .height(Length::Fixed(13.0))
                    .into()
            } else {
                Space::with_width(Length::Fixed(13.0)).into()
            };
            button(
                row![
                    icon_slot,
                    text(label).size(12.5).color(Color::from_rgb8(0xe4, 0xe4, 0xe7)),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .on_press(msg)
            .padding([7, 12])
            .width(Length::Fill)
            .style(|_, status| button::Style {
                background: if matches!(status, button::Status::Hovered) {
                    Some(Background::Color(Color::from_rgb8(0x24, 0x28, 0x34)))
                } else {
                    None
                },
                border: Border {
                    radius: 6.0.into(),
                    ..Border::default()
                },
                ..button::Style::default()
            })
            .into()
        };

        let is_vert = self.config.tabs.tab_layout == crate::config::TabLayout::Vertical;
        let has_url_text = !self.url_input.is_empty();
        let bm_checked = self.config.general.show_bookmarks_bar;

        let mut col = column![].spacing(2).padding(6).width(Length::Fixed(220.0));
        match kind {
            ChromeContextMenu::UrlBar => {
                col = col
                    .push(item("Cut", Message::UrlBarCut, has_url_text))
                    .push(item("Copy", Message::UrlBarCopy, has_url_text))
                    .push(item("Paste", Message::UrlBarPaste, true))
                    .push(item("Paste & Go", Message::UrlBarPasteAndGo, true))
                    .push(divider())
                    .push(item("Delete", Message::UrlBarDelete, has_url_text))
                    .push(item("Select All", Message::UrlBarSelectAll, has_url_text));
            }
            ChromeContextMenu::Topbar => {
                col = col
                    .push(check_item("Bookmarks Toolbar", bm_checked, Message::ToggleBookmarksToolbar))
                    .push(divider())
                    .push(item("Customize Sidebar", Message::ToggleCustomizeDrawer, true))
                    .push(item(
                        if is_vert {
                            "Turn off Vertical Tabs"
                        } else {
                            "Turn on Vertical Tabs"
                        },
                        Message::ToggleTabLayout,
                        true,
                    ));
            }
            ChromeContextMenu::DownloadBtn => {
                col = col
                    .push(item(
                        "Show All Downloads",
                        Message::OpenInternalPage("shoclaw://downloads".to_string()),
                        true,
                    ))
                    .push(item("Open Downloads Folder", Message::OpenDownloadsFolder, true))
                    .push(item(
                        "Clear Completed",
                        Message::ClearCompletedDownloads,
                        !self.downloads.entries.is_empty(),
                    ))
                    .push(divider())
                    .push(check_item("Bookmarks Toolbar", bm_checked, Message::ToggleBookmarksToolbar))
                    .push(item("Customize Sidebar", Message::ToggleCustomizeDrawer, true));
            }
            ChromeContextMenu::SidebarEmpty => {
                col = col
                    .push(item("New Tab", Message::NewTab, true))
                    .push(divider())
                    .push(item("Reload Active Tab", Message::StopOrReload, true))
                    .push(item("Bookmark Active Tab", Message::ToggleBookmarkPopover, true))
                    .push(item("Reopen Closed Tab", Message::ReopenClosedTab, true))
                    .push(divider())
                    .push(item(
                        if is_vert {
                            "Turn off Vertical Tabs"
                        } else {
                            "Turn on Vertical Tabs"
                        },
                        Message::ToggleTabLayout,
                        true,
                    ))
                    .push(divider())
                    .push(check_item("Bookmarks Toolbar", bm_checked, Message::ToggleBookmarksToolbar))
                    .push(item("Customize Sidebar", Message::ToggleCustomizeDrawer, true));
            }
            ChromeContextMenu::NewTabBtn => {
                col = col
                    .push(item("New Tab", Message::NewTab, true))
                    .push(divider());
                for cp in &self.config.tabs.containers {
                    let cid = cp.id.clone();
                    let ico = crate::ui::icons::icon_handle_colored(
                        crate::ui::icons::container_icon_svg(&cp.icon),
                        &cp.color_hex,
                        15,
                    );
                    let crow = button(
                        row![
                            image(ico).width(Length::Fixed(15.0)).height(Length::Fixed(15.0)),
                            text(cp.name.clone())
                                .size(12.5)
                                .color(Color::from_rgb8(0xe4, 0xe4, 0xe7)),
                        ]
                        .spacing(9)
                        .align_y(Alignment::Center),
                    )
                    .on_press(Message::NewTabInContainer(cid))
                    .padding([7, 12])
                    .width(Length::Fill)
                    .style(|_, status| button::Style {
                        background: if matches!(status, button::Status::Hovered) {
                            Some(Background::Color(Color::from_rgb8(0x24, 0x28, 0x34)))
                        } else {
                            None
                        },
                        border: Border {
                            radius: 6.0.into(),
                            ..Border::default()
                        },
                        ..button::Style::default()
                    });
                    col = col.push(crow);
                }
                col = col
                    .push(divider())
                    .push(item("Add new container", Message::OpenAddContainerModal, true))
                    .push(item("Manage containers", Message::OpenManageContainers, true));
            }
        }

        let card = container(col).style(|_| container::Style {
            background: Some(Background::Color(Color::from_rgb8(0x18, 0x1a, 0x22))),
            border: Border {
                color: Color::from_rgb8(0x2c, 0x30, 0x3e),
                width: 1.0,
                radius: 11.0.into(),
            },
            ..container::Style::default()
        });

        let pad_left = mx.clamp(8.0, 980.0);
        let pad_top = my.clamp(38.0, 560.0);

        Some(
            mouse_area(
                container(card)
                    .padding(iced::Padding {
                        top: pad_top,
                        left: pad_left,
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

    /// Save / Update Password prompt overlay.
    pub(super) fn view_password_offer_overlay(&self) -> Option<Element<'_, Message>> {
        let offer = self.pending_password_offer.as_ref()?;
        let host = offer
            .origin
            .trim_start_matches("https://")
            .trim_start_matches("http://")
            .to_string();

        let card = container(
            column![
                text("Save Password?").size(14).color(TEXT_PRIMARY),
                text(format!("{} — {}", host, offer.username))
                    .size(12)
                    .color(TEXT_MUTED),
                row![
                    button(text("Not Now").size(12).color(TEXT_MUTED))
                        .on_press(Message::DismissPasswordOffer)
                        .padding([6, 12])
                        .style(|_, status| button::Style {
                            background: Some(Background::Color(if matches!(
                                status,
                                button::Status::Hovered
                            ) {
                                Color::from_rgb8(0x28, 0x2c, 0x3a)
                            } else {
                                BG_SURFACE
                            })),
                            border: Border {
                                radius: 8.0.into(),
                                ..Border::default()
                            },
                            ..button::Style::default()
                        }),
                    Space::with_width(Length::Fill),
                    button(text("Save").size(12).color(Color::BLACK))
                        .on_press(Message::AcceptPasswordOffer)
                        .padding([6, 16])
                        .style(|_, status| Self::accent_btn_style(status, 8.0)),
                ]
                .spacing(8),
            ]
            .spacing(10)
            .padding(14),
        )
        .width(Length::Fixed(310.0))
        .style(|_| container::Style {
            background: Some(Background::Color(BG_MENU)),
            border: Border {
                color: ACCENT,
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

    /// External Protocol Permission Modal (`vscode://`, `antigravity://`, `mailto:`, etc.).
    pub(super) fn view_external_protocol_modal(&self) -> Option<Element<'_, Message>> {
        let req = self.pending_external_protocol.as_ref()?;
        let origin_disp = if req.origin.is_empty() {
            "this website".to_string()
        } else if req.origin.starts_with("http://") || req.origin.starts_with("https://") {
            req.origin.clone()
        } else {
            format!("https://{}", req.origin)
        };

        let card = container(
            column![
                text(format!(
                    "Allow {} to open the {} link?",
                    origin_disp, req.scheme
                ))
                .size(14.5)
                .color(TEXT_PRIMARY),
                checkbox(
                    format!("Always allow {} to open {} links", origin_disp, req.scheme),
                    self.external_proto_always_allow,
                )
                .on_toggle(Message::ToggleExternalProtoAlwaysAllow)
                .size(16)
                .style(Self::themed_checkbox_style(self.ui_accent())),
                row![
                    Space::with_width(Length::Fill),
                    button(text("Cancel").size(12.5).color(TEXT_PRIMARY))
                        .on_press(Message::DismissExternalProtocol)
                        .padding([7, 16])
                        .style(|_, status| button::Style {
                            background: Some(Background::Color(if matches!(
                                status,
                                button::Status::Hovered
                            ) {
                                Color::from_rgb8(0x28, 0x2c, 0x3a)
                            } else {
                                Color::from_rgb8(0x1f, 0x22, 0x2d)
                            })),
                            border: Border {
                                color: Color::from_rgb8(0x52, 0x56, 0x6a),
                                width: 1.0,
                                radius: 999.0.into(),
                            },
                            ..button::Style::default()
                        }),
                    button(text("Open Link").size(12.5).color(Color::BLACK))
                        .on_press(Message::ConfirmExternalProtocol)
                        .padding([7, 18])
                        .style(|_, status| Self::accent_btn_style(status, 999.0)),
                ]
                .spacing(8),
            ]
            .spacing(14)
            .padding(20),
        )
        .width(Length::Fixed(460.0))
        .style(|_| container::Style {
            background: Some(Background::Color(Color::from_rgb8(0x18, 0x1a, 0x22))),
            border: Border {
                color: Color::from_rgb8(0x2c, 0x30, 0x3e),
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
            .on_press(Message::DismissExternalProtocol)
            .into(),
        )
    }

    /// Live Site Permission Prompt Modal (Camera, Microphone, Notifications, Location, Clipboard).
    pub(super) fn view_site_permission_modal(&self) -> Option<Element<'_, Message>> {
        let req = self.pending_site_permission.as_ref()?;
        let action_desc = if req.media_mask == 3 {
            "use your camera and microphone"
        } else {
            match req.kind {
                crate::storage::SitePermissionKind::Camera => "use your camera",
                crate::storage::SitePermissionKind::Microphone => "use your microphone",
                crate::storage::SitePermissionKind::Notifications => "send notifications",
                crate::storage::SitePermissionKind::Location => "access your location",
                crate::storage::SitePermissionKind::Clipboard => "read & write clipboard",
            }
        };

        let card = container(
            column![
                text(format!("Allow {} to {}?", req.host, action_desc))
                    .size(14.5)
                    .color(TEXT_PRIMARY),
                checkbox("Remember this decision", req.remember)
                    .on_toggle(Message::TogglePermissionRemember)
                    .size(16)
                    .style(Self::themed_checkbox_style(self.ui_accent())),
                row![
                    Space::with_width(Length::Fill),
                    button(text("Block").size(12.5).color(TEXT_PRIMARY))
                        .on_press(Message::ResolveSitePermission(false))
                        .padding([7, 16])
                        .style(|_, status| button::Style {
                            background: Some(Background::Color(if matches!(
                                status,
                                button::Status::Hovered
                            ) {
                                Color::from_rgb8(0x28, 0x2c, 0x3a)
                            } else {
                                Color::from_rgb8(0x20, 0x23, 0x2e)
                            })),
                            border: Border {
                                color: Color::from_rgb8(0x3a, 0x3f, 0x4e),
                                width: 1.0,
                                radius: 999.0.into(),
                            },
                            ..button::Style::default()
                        }),
                    button(text("Allow").size(12.5).color(Color::BLACK))
                        .on_press(Message::ResolveSitePermission(true))
                        .padding([7, 18])
                        .style(|_, status| Self::accent_btn_style(status, 999.0)),
                ]
                .spacing(8),
            ]
            .spacing(12)
            .padding(18),
        )
        .width(Length::Fixed(390.0))
        .style(|_| container::Style {
            background: Some(Background::Color(Color::from_rgb8(0x18, 0x1a, 0x22))),
            border: Border {
                color: Color::from_rgb8(0x2c, 0x30, 0x3e),
                width: 1.0,
                radius: 12.0.into(),
            },
            ..container::Style::default()
        });

        Some(
            container(card)
                .padding(iced::Padding {
                    top: 46.0,
                    left: 0.0,
                    right: 0.0,
                    bottom: 0.0,
                })
                .width(Length::Fill)
                .center_x(Length::Fill)
                .into(),
        )
    }

    /// Hamburger (≡) App Menu Popover matching v0.9.0.
    pub(super) fn view_app_menu_overlay(&self) -> Option<Element<'_, Message>> {
        if !self.app_menu_open {
            return None;
        }
        let pop_bg = Color::from_rgb8(0x18, 0x1a, 0x22);
        let pop_border = Color::from_rgb8(0x2c, 0x30, 0x3e);
        let divider = || {
            container(
                container(Space::new(Length::Fill, Length::Fixed(1.0))).style(|_| container::Style {
                    background: Some(Background::Color(Color::from_rgb8(0x26, 0x2a, 0x36))),
                    ..container::Style::default()
                }),
            )
            .padding([4, 6])
        };
        let row_btn = |label: &'static str, hint: &'static str, msg: Message| -> Element<'_, Message> {
            button(
                row![
                    text(label).size(12.5).color(Color::from_rgb8(0xe4, 0xe4, 0xe7)),
                    Space::with_width(Length::Fill),
                    text(hint).size(11).color(TEXT_MUTED),
                ]
                .align_y(Alignment::Center),
            )
            .on_press(msg)
            .padding([7, 12])
            .width(Length::Fill)
            .style(|_, status| button::Style {
                background: if matches!(status, button::Status::Hovered) {
                    Some(Background::Color(Color::from_rgb8(0x24, 0x28, 0x34)))
                } else {
                    None
                },
                border: Border {
                    radius: 6.0.into(),
                    ..Border::default()
                },
                ..button::Style::default()
            })
            .into()
        };

        let zoom_pct = (1.2_f64.powf(self.zoom_level) * 100.0).round() as i32;
        let zoom_row = row![
            text("Zoom").size(12.5).color(Color::from_rgb8(0xe4, 0xe4, 0xe7)),
            Space::with_width(Length::Fill),
            button(text("−").size(13).color(TEXT_MUTED))
                .on_press(Message::ZoomOut)
                .padding([3, 8])
                .style(|_, status| button::Style {
                    background: if matches!(status, button::Status::Hovered) {
                        Some(Background::Color(Color::from_rgb8(0x24, 0x28, 0x34)))
                    } else {
                        None
                    },
                    border: Border {
                        radius: 6.0.into(),
                        ..Border::default()
                    },
                    ..button::Style::default()
                }),
            button(text(format!("{}%", zoom_pct)).size(12).color(TEXT_MUTED))
                .on_press(Message::ZoomReset)
                .padding([3, 8])
                .style(|_, status| button::Style {
                    background: if matches!(status, button::Status::Hovered) {
                        Some(Background::Color(Color::from_rgb8(0x24, 0x28, 0x34)))
                    } else {
                        None
                    },
                    border: Border {
                        radius: 6.0.into(),
                        ..Border::default()
                    },
                    ..button::Style::default()
                }),
            button(text("+").size(13).color(TEXT_MUTED))
                .on_press(Message::ZoomIn)
                .padding([3, 8])
                .style(|_, status| button::Style {
                    background: if matches!(status, button::Status::Hovered) {
                        Some(Background::Color(Color::from_rgb8(0x24, 0x28, 0x34)))
                    } else {
                        None
                    },
                    border: Border {
                        radius: 6.0.into(),
                        ..Border::default()
                    },
                    ..button::Style::default()
                }),
        ]
        .padding([4, 12])
        .align_y(Alignment::Center);

        let col = column![
            row_btn("New Tab", "Ctrl+T", Message::NewTab),
            row_btn("Split View", "Ctrl+Shift+S", Message::ToggleSplitView),
            divider(),
            row_btn("History", "Ctrl+H", Message::ToggleHistoryDrawer),
            row_btn("Bookmarks", "Ctrl+Shift+O", Message::ToggleBookmarksDrawer),
            row_btn("Downloads", "Ctrl+J", Message::OpenInternalPage("shoclaw://downloads".to_string())),
            row_btn("Passwords", "", Message::TogglePasswordsDrawer),
            divider(),
            row_btn("Find in Page...", "Ctrl+F", Message::OpenFindBar),
            row_btn("Translate Page...", "", Message::ToggleTranslatePopover),
            zoom_row,
            divider(),
            row_btn("Developer Tools", "F12", Message::ToggleDevTools),
            row_btn("Responsive Mode", "Ctrl+Shift+M", Message::ToggleResponsiveMode),
            divider(),
            row_btn("Settings", "Ctrl+,", Message::OpenInternalPage("shoclaw://settings".to_string())),
            row_btn("Quit", "Ctrl+Q", Message::CloseWindow),
        ]
        .spacing(2)
        .padding(8)
        .width(Length::Fixed(260.0));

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
            self.popover_horizontal_placement(260.0, (self.window_width - 135.0).max(200.0));
        let top_y = self.popover_top_y();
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

        Some(
            mouse_area(
                container(pop)
                    .padding(iced::Padding {
                        top: top_y,
                        right: 0.0,
                        bottom: 16.0,
                        left: card_left,
                    })
                    .width(Length::Fill)
                    .height(Length::Fill),
            )
            .on_press(Message::CloseOverlays)
            .into(),
        )
    }

    /// Floating Find-in-Page Bar (`Ctrl+F` or Menu).
    pub(super) fn view_find_bar_overlay(&self) -> Option<Element<'_, Message>> {
        if !self.find_bar_open {
            return None;
        }
        let bar = container(
            row![
                text_input("Find in page...", &self.find_query)
                    .id(self.find_input_id.clone())
                    .on_input(Message::FindQueryChanged)
                    .on_submit(Message::FindNext(true))
                    .padding([5, 10])
                    .size(12.5)
                    .width(Length::Fixed(200.0)),
                Self::svg_btn(self.icons.chevron_up.clone(), 11.0, Message::FindNext(false), true),
                Self::svg_btn(self.icons.chevron_down.clone(), 11.0, Message::FindNext(true), true),
                Self::svg_btn(self.icons.close.clone(), 11.0, Message::CloseFindBar, true),
            ]
            .spacing(4)
            .align_y(Alignment::Center)
            .padding(6),
        )
        .style(|_| container::Style {
            background: Some(Background::Color(Color::from_rgb8(0x18, 0x1a, 0x22))),
            border: Border {
                color: Color::from_rgb8(0x2c, 0x30, 0x3e),
                width: 1.0,
                radius: 10.0.into(),
            },
            ..container::Style::default()
        });

        Some(
            container(bar)
                .padding(iced::Padding {
                    top: 46.0,
                    right: 20.0,
                    bottom: 0.0,
                    left: 0.0,
                })
                .width(Length::Fill)
                .align_x(iced::alignment::Horizontal::Right)
                .into(),
        )
    }

    /// Add / Edit Container Modal matching Firefox's Container dialog.
    pub(super) fn view_container_modal_overlay(&self) -> Option<Element<'_, Message>> {
        if !self.container_modal_open {
            return None;
        }
        const COLORS: &[&str] = &[
            "#e4e4e7", "#f59e0b", "#f97316", "#f43f5e", "#d946ef",
            "#a855f7", "#6366f1", "#3b82f6", "#06b6d4", "#10b981",
        ];
        const ICONS: &[&str] = &[
            "fingerprint", "briefcase", "dollar", "cart", "plane", "gift",
            "food", "fruit", "pet", "tree", "chill", "circle", "fence",
        ];

        let mut color_row = row![].spacing(10).align_y(Alignment::Center);
        for &hex in COLORS {
            let selected = self.container_color_input.eq_ignore_ascii_case(hex);
            let col = crate::ui::icons::parse_hex_color(hex);
            let h_str = hex.to_string();
            let swatch = button(Space::new(Length::Fixed(18.0), Length::Fixed(18.0)))
                .on_press(Message::ContainerColorSelected(h_str))
                .padding(3)
                .style(move |_, status| button::Style {
                    background: Some(Background::Color(col)),
                    border: Border {
                        color: if selected {
                            Color::from_rgb8(0x93, 0xb8, 0xf8)
                        } else if matches!(status, button::Status::Hovered) {
                            Color::WHITE
                        } else {
                            Color::TRANSPARENT
                        },
                        width: if selected { 2.5 } else { 1.0 },
                        radius: 999.0.into(),
                    },
                    ..button::Style::default()
                });
            color_row = color_row.push(swatch);
        }

        let mut icon_row = row![].spacing(8).align_y(Alignment::Center);
        for &ic_name in ICONS {
            let selected = self.container_icon_input == ic_name;
            let handle = crate::ui::icons::icon_handle_colored(
                crate::ui::icons::container_icon_svg(ic_name),
                if selected { "#ffffff" } else { "#cbd5e1" },
                15,
            );
            let ic_str = ic_name.to_string();
            let ic_btn = button(
                container(image(handle).width(Length::Fixed(15.0)).height(Length::Fixed(15.0)))
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .center_x(Length::Fill)
                    .center_y(Length::Fill),
            )
            .on_press(Message::ContainerIconSelected(ic_str))
            .padding(0)
            .width(Length::Fixed(28.0))
            .height(Length::Fixed(28.0))
            .style(move |_, status| button::Style {
                background: if selected || matches!(status, button::Status::Hovered) {
                    Some(Background::Color(Color::from_rgb8(0x28, 0x2c, 0x3a)))
                } else {
                    None
                },
                border: Border {
                    color: if selected {
                        Color::from_rgb8(0x93, 0xb8, 0xf8)
                    } else {
                        Color::TRANSPARENT
                    },
                    width: if selected { 1.5 } else { 0.0 },
                    radius: 999.0.into(),
                },
                ..button::Style::default()
            });
            icon_row = icon_row.push(ic_btn);
        }

        let can_done = !self.container_name_input.trim().is_empty();
        let title_txt = if self.container_edit_id.is_some() {
            "Edit Container"
        } else {
            "Add New Container"
        };

        let mut done_btn = button(text("Done").size(12.5).color(if can_done {
            TEXT_PRIMARY
        } else {
            TEXT_MUTED
        }))
        .padding([7, 18])
        .style(move |_, _| button::Style {
            background: Some(Background::Color(if can_done {
                ACCENT
            } else {
                Color::from_rgb8(0x2b, 0x2e, 0x3b)
            })),
            border: Border {
                radius: 8.0.into(),
                ..Border::default()
            },
            ..button::Style::default()
        });
        if can_done {
            done_btn = done_btn.on_press(Message::ConfirmSaveContainer);
        }

        let card = container(
            column![
                container(text(title_txt).size(14.5).color(TEXT_PRIMARY)).center_x(Length::Fill),
                container(Space::new(Length::Fill, Length::Fixed(1.0))).style(|_| {
                    container::Style {
                        background: Some(Background::Color(Color::from_rgb8(0x26, 0x2a, 0x36))),
                        ..container::Style::default()
                    }
                }),
                text("Name").size(12.5).color(TEXT_PRIMARY),
                text_input("Add a name", &self.container_name_input)
                    .on_input(Message::ContainerNameChanged)
                    .on_submit(Message::ConfirmSaveContainer)
                    .padding([8, 12])
                    .size(13)
                    .style(|_, status| text_input::Style {
                        background: Background::Color(Color::from_rgb8(0x13, 0x16, 0x1f)),
                        border: Border {
                            color: if matches!(status, text_input::Status::Focused) {
                                Color::from_rgb8(0x93, 0xb8, 0xf8)
                            } else {
                                Color::from_rgb8(0x2a, 0x2e, 0x3b)
                            },
                            width: 1.4,
                            radius: 999.0.into(),
                        },
                        icon: TEXT_MUTED,
                        placeholder: TEXT_MUTED,
                        value: TEXT_PRIMARY,
                        selection: ACCENT_SOFT,
                    }),
                text("Color").size(12.5).color(TEXT_PRIMARY),
                color_row,
                text("Icon").size(12.5).color(TEXT_PRIMARY),
                icon_row,
                row![
                    Space::with_width(Length::Fill),
                    button(text("Cancel").size(12.5).color(TEXT_PRIMARY))
                        .on_press(Message::CloseContainerModal)
                        .padding([7, 16])
                        .style(|_, status| button::Style {
                            background: Some(Background::Color(if matches!(status, button::Status::Hovered) {
                                Color::from_rgb8(0x28, 0x2c, 0x3a)
                            } else {
                                Color::from_rgb8(0x1e, 0x21, 0x2b)
                            })),
                            border: Border {
                                color: Color::from_rgb8(0x3a, 0x3f, 0x4e),
                                width: 1.0,
                                radius: 8.0.into(),
                            },
                            ..button::Style::default()
                        }),
                    done_btn,
                ]
                .spacing(8),
            ]
            .spacing(12)
            .padding(20),
        )
        .width(Length::Fixed(480.0))
        .style(|_| container::Style {
            background: Some(Background::Color(Color::from_rgb8(0x1a, 0x1c, 0x24))),
            border: Border {
                color: Color::from_rgb8(0x2c, 0x30, 0x3e),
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
            .on_press(Message::CloseContainerModal)
            .into(),
        )
    }

    /// Shortcut Right-Click Context Menu (`Open in New Tab`, `Edit Shortcut`, `Remove`).
    pub(super) fn view_shortcut_menu_overlay(&self) -> Option<Element<'_, Message>> {
        let idx = self.shortcut_menu_idx?;
        let sc = self.config.shortcuts.get(idx)?;
        let url = sc.url.clone();

        let item = |label: &'static str, danger: bool, msg: Message| {
            button(text(label).size(12.5).color(if danger {
                Color::from_rgb8(0xf8, 0x71, 0x71)
            } else {
                TEXT_PRIMARY
            }))
            .on_press(msg)
            .padding([7, 12])
            .width(Length::Fill)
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
            })
        };

        let card = container(
            column![
                text(sc.name.clone()).size(11.5).color(TEXT_MUTED),
                horizontal_rule(1),
                item("Open in New Tab", false, Message::OpenShortcut(url)),
                item("Edit Shortcut", false, Message::EditShortcut(idx)),
                horizontal_rule(1),
                item("Remove", true, Message::RemoveShortcut(idx)),
            ]
            .spacing(3)
            .padding(8)
            .width(Length::Fixed(190.0)),
        )
        .style(|_| container::Style {
            background: Some(Background::Color(BG_MENU)),
            border: Border {
                color: BORDER_SUBTLE,
                width: 1.0,
                radius: 10.0.into(),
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
                        background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.35))),
                        ..container::Style::default()
                    }),
            )
            .on_press(Message::CloseOverlays)
            .into(),
        )
    }

    /// Clean Add / Edit Shortcut popover card dropped right underneath the `+` button (exact v0.9.0 style).
    pub(super) fn view_shortcut_popover_card(&self) -> Element<'_, Message> {
        let title = if self.editing_shortcut_idx.is_some() {
            "Edit Shortcut"
        } else {
            "Add Shortcut"
        };
        let btn_label = if self.editing_shortcut_idx.is_some() {
            "Save"
        } else {
            "Add"
        };

        let input_style = |_: &iced::Theme, status: text_input::Status| text_input::Style {
            background: Background::Color(Color::from_rgb8(0x14, 0x17, 0x20)),
            border: Border {
                color: if matches!(status, text_input::Status::Focused) {
                    ACCENT
                } else {
                    Color::from_rgb8(0x28, 0x2d, 0x3a)
                },
                width: 1.2,
                radius: 9.0.into(),
            },
            icon: TEXT_MUTED,
            placeholder: TEXT_MUTED,
            value: TEXT_PRIMARY,
            selection: ACCENT_SOFT,
        };

        let card = container(
            column![
                text(title).size(13).color(TEXT_MUTED),
                text_input("Name (e.g. ChatGPT)", &self.shortcut_name_input)
                    .on_input(Message::ShortcutNameChanged)
                    .padding([9, 12])
                    .size(13)
                    .style(input_style),
                text_input("URL (e.g. chatgpt.com)", &self.shortcut_url_input)
                    .on_input(Message::ShortcutUrlChanged)
                    .on_submit(Message::ConfirmAddShortcut)
                    .padding([9, 12])
                    .size(13)
                    .style(input_style),
                button(
                    container(
                        text(btn_label)
                            .size(13)
                            .font(iced::Font {
                                weight: iced::font::Weight::Semibold,
                                ..iced::Font::DEFAULT
                            })
                            .color(Color::from_rgb8(0x11, 0x11, 0x14)),
                    )
                    .center_x(Length::Fill),
                )
                .on_press(Message::ConfirmAddShortcut)
                .padding([9, 16])
                .width(Length::Fill)
                .style(|_, status| match status {
                    button::Status::Hovered => button::Style {
                        background: Some(Background::Color(Color::from_rgb8(0xff, 0x8c, 0x2b))),
                        border: Border {
                            color: Color::from_rgb8(0xfd, 0xba, 0x74),
                            width: 1.0,
                            radius: 9.0.into(),
                        },
                        ..button::Style::default()
                    },
                    button::Status::Pressed => button::Style {
                        background: Some(Background::Color(Color::from_rgb8(0xea, 0x58, 0x0c))),
                        border: Border {
                            color: Color::from_rgb8(0xc2, 0x41, 0x0c),
                            width: 1.0,
                            radius: 9.0.into(),
                        },
                        ..button::Style::default()
                    },
                    _ => button::Style {
                        background: Some(Background::Color(ACCENT)),
                        border: Border {
                            radius: 9.0.into(),
                            ..Border::default()
                        },
                        ..button::Style::default()
                    },
                }),
            ]
            .spacing(10)
            .padding(16),
        )
        .width(Length::Fixed(240.0))
        .style(|_| container::Style {
            background: Some(Background::Color(Color::from_rgb8(0x1a, 0x1e, 0x29))),
            border: Border {
                color: Color::from_rgb8(0x2c, 0x31, 0x40),
                width: 1.0,
                radius: 12.0.into(),
            },
            ..container::Style::default()
        });

        let arrow = crate::ui::loading::PopoverArrow::up(
            Color::from_rgb8(0x1a, 0x1e, 0x29),
            Color::from_rgb8(0x2c, 0x31, 0x40),
        );

        column![arrow, card]
            .align_x(Alignment::Center)
            .spacing(0)
            .into()
    }
}
