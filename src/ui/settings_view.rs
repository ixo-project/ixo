use iced::widget::{
    button, checkbox, column, container, image, radio, row, scrollable, text, text_input, toggler,
    Space,
};
use iced::{Alignment, Background, Border, Color, ContentFit, Element, Length};

use crate::config::{SidebarMode, TabLayout};
use crate::storage::effective_downloads_dir;
use crate::ui::app::{
    Message, SettingsCategory, ShoclawApp, BG_CHROME, BG_SURFACE, BORDER_SUBTLE, TEXT_MUTED,
    TEXT_PRIMARY,
};

const CATEGORIES: &[(SettingsCategory, &str)] = &[
    (SettingsCategory::HomeStartup, "Home & Startup"),
    (SettingsCategory::Search, "Search"),
    (SettingsCategory::PrivacySecurity, "Privacy & Security"),
    (SettingsCategory::PasswordsAutofill, "Passwords & Autofill"),
    (SettingsCategory::Appearance, "Appearance"),
    (SettingsCategory::Downloads, "Downloads"),
    (SettingsCategory::TabsBrowsing, "Tabs & Browsing"),
    (SettingsCategory::Shortcuts, "Shortcuts"),
];

const ACCENT_PALETTE: &[(&str, &str)] = &[
    ("Ember", "#f97316"),
    ("Crimson", "#ef4444"),
    ("Cyan", "#06b6d4"),
    ("Emerald", "#10b981"),
    ("Violet", "#8b5cf6"),
];

fn settings_input_style(accent: Color) -> impl Fn(&iced::Theme, text_input::Status) -> text_input::Style {
    move |_, status| text_input::Style {
        background: Background::Color(Color::from_rgb8(0x0f, 0x11, 0x17)),
        border: Border {
            color: if matches!(status, text_input::Status::Focused) {
                accent
            } else {
                Color::from_rgb8(0x28, 0x2d, 0x3b)
            },
            width: 1.0,
            radius: 8.0.into(),
        },
        icon: TEXT_MUTED,
        placeholder: TEXT_MUTED,
        value: TEXT_PRIMARY,
        selection: Color::from_rgba(accent.r, accent.g, accent.b, 0.25),
    }
}

fn subtle_btn_style(radius: f32) -> impl Fn(&iced::Theme, button::Status) -> button::Style {
    move |_, status| button::Style {
        background: Some(Background::Color(match status {
            button::Status::Hovered => Color::from_rgb8(0x2b, 0x30, 0x40),
            button::Status::Pressed => Color::from_rgb8(0x18, 0x1b, 0x24),
            _ => Color::from_rgb8(0x22, 0x26, 0x34),
        })),
        border: Border {
            color: Color::from_rgb8(0x34, 0x39, 0x4b),
            width: 1.0,
            radius: radius.into(),
        },
        ..button::Style::default()
    }
}

impl ShoclawApp {
    pub(super) fn view_settings_page(&self) -> Element<'_, Message> {
        let accent = self.ui_accent();

        let mut nav = column![text("Settings").size(20).color(TEXT_PRIMARY)]
            .spacing(4)
            .padding([24, 16])
            .width(Length::Fixed(218.0));
        nav = nav.push(Space::with_height(10));

        let is_searching = !self.settings_search.trim().is_empty();
        for &(cat, label) in CATEGORIES {
            let active = !is_searching && self.settings_category == cat;
            let btn = button(text(label).size(13).color(if active {
                TEXT_PRIMARY
            } else {
                TEXT_MUTED
            }))
            .on_press(Message::SelectSettingsCategory(cat))
            .padding([9, 12])
            .width(Length::Fill)
            .style(move |_, status| button::Style {
                background: if active {
                    Some(Background::Color(Color::from_rgb8(0x1f, 0x23, 0x30)))
                } else if matches!(status, button::Status::Hovered) {
                    Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.04)))
                } else {
                    None
                },
                border: Border {
                    color: if active {
                        Color::from_rgb8(0x32, 0x38, 0x4a)
                    } else {
                        Color::TRANSPARENT
                    },
                    width: if active { 1.0 } else { 0.0 },
                    radius: 8.0.into(),
                },
                ..button::Style::default()
            });
            nav = nav.push(btn);
        }

        let nav_panel = container(nav).height(Length::Fill).style(|_| container::Style {
            background: Some(Background::Color(BG_CHROME)),
            ..container::Style::default()
        });

        let search_input = text_input("Find in Settings", &self.settings_search)
            .on_input(Message::SettingsSearchChanged)
            .padding([5, 4])
            .size(13)
            .width(Length::Fill)
            .style(move |_, _| text_input::Style {
                background: Background::Color(Color::TRANSPARENT),
                border: Border::default(),
                icon: TEXT_MUTED,
                placeholder: TEXT_MUTED,
                value: TEXT_PRIMARY,
                selection: Color::from_rgba(accent.r, accent.g, accent.b, 0.25),
            });

        let mut search_row = row![
            image(self.icons.search.clone())
                .width(Length::Fixed(15.0))
                .height(Length::Fixed(15.0)),
            search_input,
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        if !self.settings_search.is_empty() {
            search_row = search_row.push(
                button(text("×").size(14).color(TEXT_MUTED))
                    .on_press(Message::SettingsSearchChanged(String::new()))
                    .padding([1, 6])
                    .style(|_, status| button::Style {
                        background: if matches!(status, button::Status::Hovered) {
                            Some(Background::Color(Color::from_rgb8(0x23, 0x28, 0x36)))
                        } else {
                            None
                        },
                        border: Border {
                            radius: 999.0.into(),
                            ..Border::default()
                        },
                        ..button::Style::default()
                    }),
            );
        }

        let search_bar = container(search_row)
            .padding([4, 14])
            .width(Length::Fixed(400.0))
            .style(move |_| container::Style {
                background: Some(Background::Color(Color::from_rgb8(0x14, 0x17, 0x20))),
                border: Border {
                    color: if is_searching {
                        accent
                    } else {
                        Color::from_rgb8(0x28, 0x2d, 0x3b)
                    },
                    width: 1.0,
                    radius: 999.0.into(),
                },
                ..container::Style::default()
            });

        let mut top_bar = row![search_bar].spacing(14).align_y(Alignment::Center);
        if let Some(ref toast) = self.settings_status_toast {
            top_bar = top_bar.push(
                container(text(toast).size(12).color(accent))
                    .padding([6, 12])
                    .style(move |_| container::Style {
                        background: Some(Background::Color(Color::from_rgba(
                            accent.r, accent.g, accent.b, 0.14,
                        ))),
                        border: Border {
                            color: Color::from_rgba(accent.r, accent.g, accent.b, 0.4),
                            width: 1.0,
                            radius: 999.0.into(),
                        },
                        ..container::Style::default()
                    }),
            );
        }

        let body: Element<'_, Message> = if is_searching {
            self.view_settings_search_results()
        } else {
            match self.settings_category {
                SettingsCategory::HomeStartup => self.view_settings_home(),
                SettingsCategory::Search => self.view_settings_search(),
                SettingsCategory::PrivacySecurity => self.view_settings_privacy(),
                SettingsCategory::PasswordsAutofill => self.view_settings_passwords(),
                SettingsCategory::Appearance => self.view_settings_appearance(),
                SettingsCategory::Downloads => self.view_settings_downloads(),
                SettingsCategory::TabsBrowsing => self.view_settings_tabs(),
                SettingsCategory::Shortcuts => self.view_settings_shortcuts(),
            }
        };

        let sticky_header = container(top_bar)
            .padding(iced::Padding {
                top: 20.0,
                right: 36.0,
                bottom: 14.0,
                left: 36.0,
            })
            .max_width(820)
            .width(Length::Fill);

        let header_divider = container(Space::new(Length::Fill, Length::Fixed(1.0))).style(|_| {
            container::Style {
                background: Some(Background::Color(Color::from_rgb8(0x1b, 0x1f, 0x2a))),
                ..container::Style::default()
            }
        });

        let scrollable_body = scrollable(
            container(body)
                .padding(iced::Padding {
                    top: 18.0,
                    right: 36.0,
                    bottom: 28.0,
                    left: 36.0,
                })
                .max_width(820)
                .width(Length::Fill),
        )
        .height(Length::Fill);

        let right = container(column![sticky_header, header_divider, scrollable_body])
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgb8(0x0d, 0x10, 0x16))),
                ..container::Style::default()
            });

        row![nav_panel, right]
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn settings_card<'a>(
        title: &'a str,
        inner: Element<'a, Message>,
    ) -> Element<'a, Message> {
        let mut col = column![].spacing(12);
        if !title.is_empty() {
            col = col.push(text(title).size(14).color(TEXT_PRIMARY));
        }
        col = col.push(inner);

        container(col.padding(18))
            .width(Length::Fill)
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgb8(0x14, 0x17, 0x20))),
                border: Border {
                    color: Color::from_rgb8(0x24, 0x28, 0x35),
                    width: 1.0,
                    radius: 12.0.into(),
                },
                ..container::Style::default()
            })
            .into()
    }

    fn toggle_row<'a>(
        &self,
        label: &'a str,
        sub: &'a str,
        val: bool,
        on_toggle: impl Fn(bool) -> Message + 'a,
    ) -> Element<'a, Message> {
        let accent = self.ui_accent();
        let label_col: Element<'a, Message> = if sub.is_empty() {
            text(label).size(13).color(TEXT_PRIMARY).into()
        } else {
            column![
                text(label).size(13).color(TEXT_PRIMARY),
                text(sub).size(11.5).color(TEXT_MUTED),
            ]
            .spacing(2)
            .into()
        };

        row![
            container(label_col).width(Length::Fill),
            toggler(val)
                .on_toggle(on_toggle)
                .size(20.0)
                .style(Self::themed_toggler_style(accent)),
        ]
        .spacing(14)
        .align_y(Alignment::Center)
        .into()
    }

    fn pill_btn<'a>(
        &self,
        label: &'a str,
        active: bool,
        msg: Message,
    ) -> Element<'a, Message> {
        let accent = self.ui_accent();
        button(
            text(label)
                .size(12.5)
                .color(if active { Color::BLACK } else { TEXT_PRIMARY }),
        )
        .on_press(msg)
        .padding([7, 14])
        .style(move |_, status| {
            if active {
                Self::themed_accent_btn_style(accent, status, 8.0)
            } else {
                subtle_btn_style(8.0)(&iced::Theme::Dark, status)
            }
        })
        .into()
    }

    fn primary_btn<'a>(&self, label: &'a str, msg: Message) -> Element<'a, Message> {
        let accent = self.ui_accent();
        button(text(label).size(12.5).color(Color::BLACK))
            .on_press(msg)
            .padding([8, 16])
            .style(move |_, status| Self::themed_accent_btn_style(accent, status, 8.0))
            .into()
    }

    fn stepper_row<'a>(
        label: &'a str,
        value: String,
        dec_msg: Message,
        inc_msg: Message,
    ) -> Element<'a, Message> {
        let box_ctl = container(
            row![
                text(value).size(13).color(TEXT_PRIMARY),
                Space::with_width(12),
                button(text("−").size(13).color(TEXT_PRIMARY))
                    .on_press(dec_msg)
                    .padding([3, 9])
                    .style(subtle_btn_style(6.0)),
                button(text("+").size(13).color(TEXT_PRIMARY))
                    .on_press(inc_msg)
                    .padding([3, 9])
                    .style(subtle_btn_style(6.0)),
            ]
            .spacing(4)
            .align_y(Alignment::Center)
            .padding([5, 10]),
        )
        .style(|_| container::Style {
            background: Some(Background::Color(Color::from_rgb8(0x0f, 0x11, 0x17))),
            border: Border {
                color: Color::from_rgb8(0x28, 0x2d, 0x3b),
                width: 1.0,
                radius: 8.0.into(),
            },
            ..container::Style::default()
        });

        row![
            text(label).size(13).color(TEXT_PRIMARY),
            Space::with_width(Length::Fill),
            box_ctl,
        ]
        .align_y(Alignment::Center)
        .into()
    }

    fn view_settings_search_results(&self) -> Element<'_, Message> {
        let q = self.settings_search.trim().to_lowercase();
        let mut results = column![text(format!("Search results for \"{}\"", self.settings_search.trim()))
            .size(18)
            .color(TEXT_PRIMARY)]
        .spacing(12);

        let sections: &[(&str, &str, SettingsCategory)] = &[
            (
                "Home & Startup — Default Browser, Startup, Homepage, Wallpaper, Shortcuts",
                "default browser restore session bookmarks toolbar homepage new tab wallpaper logo search bar shortcuts rows recent activity",
                SettingsCategory::HomeStartup,
            ),
            (
                "Search — Default Engine, URL Template, @keyword Shortcuts, Suggestions",
                "search engine google brave duckduckgo bing perplexity wikipedia keyword template address bar suggestions history bookmarks",
                SettingsCategory::Search,
            ),
            (
                "Privacy & Security — Adblocker Shield, Tracking Protection, Cookies, History, DoH",
                "adblock tracker standard strict dnt gpc https cookies site data cache domain exceptions shield history dns doh cloudflare quad9",
                SettingsCategory::PrivacySecurity,
            ),
            (
                "Passwords & Autofill — Vault, Exceptions, CSV Import/Export, Primary Password",
                "password autofill ask save exception csv import export primary vault lock generate strong password",
                SettingsCategory::PasswordsAutofill,
            ),
            (
                "Appearance — Theme, Accent Color, Density, Default Zoom, Minimum Font Size",
                "theme light dark system website appearance accent color ember crimson cyan emerald violet density zoom font size",
                SettingsCategory::Appearance,
            ),
            (
                "Downloads — Save Folder, Save As Dialog, Clear on Exit, PDF Viewer",
                "downloads directory folder browse ask save clear exit pdf history",
                SettingsCategory::Downloads,
            ),
            (
                "Tabs & Browsing — Layout, Hover Preview, Split View, Hibernation, Containers",
                "horizontal vertical compact zen sidebar hover preview ctrl tab mru middle click mute hibernate memory hardware acceleration smooth scrolling containers",
                SettingsCategory::TabsBrowsing,
            ),
            (
                "Shortcuts — Customizable Keybindings & Full Keyboard Reference",
                "keyboard shortcuts keybindings command palette ctrl+k ctrl+t ctrl+w ctrl+b f12 devtools responsive",
                SettingsCategory::Shortcuts,
            ),
        ];

        let mut any = false;
        for &(title, keywords, cat) in sections {
            if title.to_lowercase().contains(&q) || keywords.contains(&q) {
                any = true;
                let jump = button(
                    row![
                        text(title).size(13.5).color(TEXT_PRIMARY),
                        Space::with_width(Length::Fill),
                        text("Open Section ->").size(12).color(self.ui_accent()),
                    ]
                    .align_y(Alignment::Center),
                )
                .on_press(Message::SelectSettingsCategory(cat))
                .padding([12, 16])
                .width(Length::Fill)
                .style(subtle_btn_style(10.0));
                results = results.push(jump);

                let sec_view = match cat {
                    SettingsCategory::HomeStartup => self.view_settings_home(),
                    SettingsCategory::Search => self.view_settings_search(),
                    SettingsCategory::PrivacySecurity => self.view_settings_privacy(),
                    SettingsCategory::PasswordsAutofill => self.view_settings_passwords(),
                    SettingsCategory::Appearance => self.view_settings_appearance(),
                    SettingsCategory::Downloads => self.view_settings_downloads(),
                    SettingsCategory::TabsBrowsing => self.view_settings_tabs(),
                    SettingsCategory::Shortcuts => self.view_settings_shortcuts(),
                };
                results = results.push(sec_view);
            }
        }

        if !any {
            results = results.push(
                container(text("No matching settings found.").size(13).color(TEXT_MUTED))
                    .padding([16, 4]),
            );
        }

        results.into()
    }

    fn view_settings_home(&self) -> Element<'_, Message> {
        let accent = self.ui_accent();
        let wp = self.config.startpage.wallpaper.as_str();
        let nt = self.config.general.new_tab_url.as_str();
        let nt_mode = if nt == "about:blank" {
            "blank"
        } else if nt == self.config.general.homepage && nt != "shoclaw://start" {
            "homepage"
        } else {
            "shoclaw"
        };

        fn wp_card<'a>(
            accent: Color,
            label: String,
            active: bool,
            thumb: Element<'a, Message>,
            msg: Message,
            delete_path: Option<String>,
        ) -> Element<'a, Message> {
            let thumb_btn = button(
                container(thumb)
                    .width(Length::Fill)
                    .height(Length::Fixed(82.0))
                    .clip(true)
                    .style(|_| container::Style {
                        border: Border {
                            radius: 7.0.into(),
                            ..Border::default()
                        },
                        ..container::Style::default()
                    }),
            )
            .on_press(msg.clone())
            .padding(0)
            .width(Length::Fill)
            .style(|_, _| button::Style::default());

            let footer: Element<'a, Message> = if let Some(del_path) = delete_path {
                row![
                    button(text(label).size(11.5).color(if active {
                        TEXT_PRIMARY
                    } else {
                        TEXT_MUTED
                    }))
                    .on_press(msg)
                    .padding([2, 0])
                    .width(Length::Fill)
                    .style(|_, _| button::Style::default()),
                    button(text("×").size(13).color(Color::from_rgb8(0xf8, 0x71, 0x71)))
                        .on_press(Message::SettingRemoveCustomWallpaper(del_path))
                        .padding([1, 6])
                        .style(|_, status| button::Style {
                            background: if matches!(status, button::Status::Hovered) {
                                Some(Background::Color(Color::from_rgba(0.937, 0.267, 0.267, 0.16)))
                            } else {
                                Some(Background::Color(Color::from_rgb8(0x20, 0x24, 0x31)))
                            },
                            border: Border {
                                color: Color::from_rgb8(0x36, 0x3c, 0x4e),
                                width: 1.0,
                                radius: 5.0.into(),
                            },
                            ..button::Style::default()
                        }),
                ]
                .spacing(6)
                .align_y(Alignment::Center)
                .into()
            } else {
                button(
                    container(
                        text(label).size(11.5).color(if active {
                            TEXT_PRIMARY
                        } else {
                            TEXT_MUTED
                        }),
                    )
                    .center_x(Length::Fill),
                )
                .on_press(msg)
                .padding([2, 0])
                .width(Length::Fill)
                .style(|_, _| button::Style::default())
                .into()
            };

            container(column![thumb_btn, footer].spacing(7))
                .padding(8)
                .width(Length::FillPortion(1))
                .style(move |_| container::Style {
                    background: Some(Background::Color(if active {
                        Color::from_rgba(accent.r, accent.g, accent.b, 0.14)
                    } else {
                        Color::from_rgb8(0x18, 0x1b, 0x25)
                    })),
                    border: Border {
                        color: if active {
                            accent
                        } else {
                            Color::from_rgb8(0x26, 0x2b, 0x38)
                        },
                        width: if active { 1.6 } else { 1.0 },
                        radius: 10.0.into(),
                    },
                    ..container::Style::default()
                })
                .into()
        }

        let mut wp_cards: Vec<Element<'_, Message>> = vec![
            wp_card(
                accent,
                "Shoclaw Ember".to_string(),
                wp == "bg2" || wp == "wallpaper2" || wp == "default" || wp.is_empty(),
                image(self.wp_preview_bg2.clone())
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .content_fit(ContentFit::Cover)
                    .into(),
                Message::SettingWallpaper("bg2".to_string()),
                None,
            ),
            wp_card(
                accent,
                "Shoclaw Crimson".to_string(),
                wp == "bg1" || wp == "wallpaper1",
                image(self.wp_preview_bg1.clone())
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .content_fit(ContentFit::Cover)
                    .into(),
                Message::SettingWallpaper("bg1".to_string()),
                None,
            ),
            wp_card(
                accent,
                "Obsidian / Theme".to_string(),
                wp == "obsidian" || wp == "none" || wp == "dark",
                container(Space::new(Length::Fill, Length::Fill))
                    .style(|_| container::Style {
                        background: Some(Background::Color(Color::from_rgb8(0x0e, 0x11, 0x17))),
                        ..container::Style::default()
                    })
                    .into(),
                Message::SettingWallpaper("obsidian".to_string()),
                None,
            ),
            wp_card(
                accent,
                "Pure Black".to_string(),
                wp == "pure_black",
                container(Space::new(Length::Fill, Length::Fill))
                    .style(|_| container::Style {
                        background: Some(Background::Color(Color::BLACK)),
                        ..container::Style::default()
                    })
                    .into(),
                Message::SettingWallpaper("pure_black".to_string()),
                None,
            ),
        ];

        for cpath in &self.config.startpage.custom_wallpapers {
            let raw_name = std::path::Path::new(cpath)
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("Custom Wallpaper");
            let short_label = if raw_name.chars().count() > 16 {
                format!("{}…", raw_name.chars().take(15).collect::<String>())
            } else {
                raw_name.to_string()
            };
            let thumb: Element<'_, Message> = if let Some(ch) = self.wp_custom_previews.get(cpath) {
                image(ch.clone())
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .content_fit(ContentFit::Cover)
                    .into()
            } else {
                container(text("Missing image").size(10.5).color(TEXT_MUTED))
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .center_x(Length::Fill)
                    .center_y(Length::Fill)
                    .style(|_| container::Style {
                        background: Some(Background::Color(Color::from_rgb8(0x12, 0x15, 0x1e))),
                        ..container::Style::default()
                    })
                    .into()
            };
            wp_cards.push(wp_card(
                accent,
                short_label,
                wp == cpath.as_str(),
                thumb,
                Message::SettingWallpaper(cpath.clone()),
                Some(cpath.clone()),
            ));
        }

        let add_wp_card = wp_card(
            accent,
            "Choose Image…".to_string(),
            false,
            container(
                column![
                    image(self.icons.plus_muted.clone()).width(18).height(18),
                    text("Add Wallpaper").size(10.5).color(TEXT_MUTED),
                ]
                .spacing(5)
                .align_x(Alignment::Center),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgb8(0x12, 0x15, 0x1e))),
                ..container::Style::default()
            })
            .into(),
            Message::SettingPickWallpaper,
            None,
        );
        wp_cards.push(add_wp_card);

        let mut wallpaper_grid = column![].spacing(10);
        let mut iter = wp_cards.into_iter();
        loop {
            let mut r = row![].spacing(10);
            let mut count = 0usize;
            for _ in 0..3 {
                if let Some(card) = iter.next() {
                    r = r.push(card);
                    count += 1;
                }
            }
            if count == 0 {
                break;
            }
            for _ in count..3 {
                r = r.push(Space::with_width(Length::FillPortion(1)));
            }
            wallpaper_grid = wallpaper_grid.push(r);
        }

        let rows_val = self.config.startpage.shortcut_rows;

        column![
            text("Home & Startup").size(22).color(TEXT_PRIMARY),
            Self::settings_card(
                "Default Browser",
                container(
                    row![
                        text(if self.settings_is_default_browser {
                            "Shoclaw is currently your default browser."
                        } else {
                            "Shoclaw is not currently your default browser."
                        })
                        .size(13)
                        .color(TEXT_PRIMARY),
                        Space::with_width(Length::Fill),
                        self.primary_btn("Make Default", Message::SettingMakeDefaultBrowser),
                    ]
                    .align_y(Alignment::Center),
                )
                .padding([10, 14])
                .style(|_| container::Style {
                    background: Some(Background::Color(Color::from_rgb8(0x18, 0x1b, 0x25))),
                    border: Border {
                        color: Color::from_rgb8(0x26, 0x2b, 0x38),
                        width: 1.0,
                        radius: 8.0.into(),
                    },
                    ..container::Style::default()
                })
                .into(),
            ),
            Self::settings_card(
                "Startup",
                column![
                    self.toggle_row(
                        "Open previous windows and tabs",
                        "Restores tabs as 0-MB sleeping entries until clicked",
                        self.config.general.restore_session,
                        Message::SettingRestoreSession,
                    ),
                    self.toggle_row(
                        "Show Bookmarks Toolbar on Start Page",
                        "",
                        self.config.general.show_bookmarks_bar,
                        Message::SettingShowBookmarksBar,
                    ),
                ]
                .spacing(12)
                .into(),
            ),
            Self::settings_card(
                "Homepage & New Tabs",
                column![
                    text("Homepage URL").size(12).color(TEXT_MUTED),
                    row![
                        text_input("shoclaw://start", &self.settings_homepage_input)
                            .on_input(Message::SettingHomepageChanged)
                            .on_submit(Message::SettingSaveHomepage)
                            .padding([8, 12])
                            .size(13)
                            .width(Length::Fill)
                            .style(settings_input_style(accent)),
                        self.primary_btn("Save", Message::SettingSaveHomepage),
                        button(text("Restore Defaults").size(12.5).color(TEXT_PRIMARY))
                            .on_press(Message::SettingResetHomepage)
                            .padding([8, 14])
                            .style(subtle_btn_style(8.0)),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                    text("New tabs open with").size(12).color(TEXT_MUTED),
                    row![
                        self.pill_btn(
                            "Shoclaw Home",
                            nt_mode == "shoclaw",
                            Message::SettingNewTabUrlMode("shoclaw".to_string()),
                        ),
                        self.pill_btn(
                            "Blank Page",
                            nt_mode == "blank",
                            Message::SettingNewTabUrlMode("blank".to_string()),
                        ),
                        self.pill_btn(
                            "Homepage",
                            nt_mode == "homepage",
                            Message::SettingNewTabUrlMode("homepage".to_string()),
                        ),
                    ]
                    .spacing(8),
                ]
                .spacing(10)
                .into(),
            ),
            Self::settings_card(
                "Shoclaw Home Content",
                column![
                    text("Wallpaper Grid").size(12).color(TEXT_MUTED),
                    wallpaper_grid,
                    self.toggle_row(
                        "Shoclaw logo",
                        "",
                        self.config.startpage.show_logo,
                        Message::SettingShowLogo,
                    ),
                    self.toggle_row(
                        "Web search bar",
                        "",
                        self.config.startpage.show_search,
                        Message::SettingShowSearch,
                    ),
                    self.toggle_row(
                        "Shortcuts dock",
                        "",
                        self.config.startpage.show_shortcuts,
                        Message::SettingShowShortcuts,
                    ),
                    row![
                        text("Shortcut rows").size(13).color(TEXT_PRIMARY),
                        Space::with_width(Length::Fill),
                        self.pill_btn("1 Row", rows_val == 1, Message::SettingShortcutRows(1)),
                        self.pill_btn("2 Rows", rows_val == 2, Message::SettingShortcutRows(2)),
                        self.pill_btn("All", rows_val == 0, Message::SettingShortcutRows(0)),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                    self.toggle_row(
                        "Recent activity cards",
                        "Show recent visit, bookmark, and download on Start Page",
                        self.config.startpage.show_recent_activity,
                        Message::SettingShowRecentActivity,
                    ),
                    row![
                        checkbox("Visited pages", self.config.startpage.recent_visited)
                            .on_toggle(Message::SettingRecentVisited)
                            .size(16)
                            .style(Self::themed_checkbox_style(accent)),
                        checkbox("Bookmarks", self.config.startpage.recent_bookmarks)
                            .on_toggle(Message::SettingRecentBookmarks)
                            .size(16)
                            .style(Self::themed_checkbox_style(accent)),
                        checkbox("Most recent download", self.config.startpage.recent_download)
                            .on_toggle(Message::SettingRecentDownload)
                            .size(16)
                            .style(Self::themed_checkbox_style(accent)),
                    ]
                    .spacing(18),
                ]
                .spacing(12)
                .into(),
            ),
        ]
        .spacing(14)
        .into()
    }

    fn view_settings_search(&self) -> Element<'_, Message> {
        let accent = self.ui_accent();

        let mut grid = column![].spacing(8);
        let engines = &self.config.search.engines;
        for chunk in engines.chunks(4) {
            let mut r = row![].spacing(8);
            for eng in chunk {
                let active = eng.url_template == self.config.general.search_engine;
                let tmpl = eng.url_template.clone();
                r = r.push(
                    button(
                        container(
                            row![
                                self.engine_visual(&eng.url_template, 16.0),
                                text(eng.name.clone())
                                    .size(12.5)
                                    .color(if active { Color::BLACK } else { TEXT_PRIMARY }),
                            ]
                            .spacing(7)
                            .align_y(Alignment::Center),
                        )
                        .center_x(Length::Fill),
                    )
                    .on_press(Message::SelectSearchEngine(tmpl))
                    .padding([8, 10])
                    .width(Length::FillPortion(1))
                    .style(move |_, status| {
                        if active {
                            Self::themed_accent_btn_style(accent, status, 8.0)
                        } else {
                            subtle_btn_style(8.0)(&iced::Theme::Dark, status)
                        }
                    }),
                );
            }
            for _ in chunk.len()..4 {
                r = r.push(Space::with_width(Length::FillPortion(1)));
            }
            grid = grid.push(r);
        }

        let mut kw_rows = column![].spacing(6);
        for (idx, eng) in self.config.search.engines.iter().enumerate() {
            let row_item = container(
                row![
                    checkbox("", eng.enabled)
                        .on_toggle(move |_| Message::SettingToggleSearchEngineEnabled(idx))
                        .size(16)
                        .style(Self::themed_checkbox_style(accent)),
                    self.engine_visual(&eng.url_template, 16.0),
                    text(eng.name.clone()).size(13).color(TEXT_PRIMARY),
                    Space::with_width(Length::Fill),
                    container(text(eng.keyword.clone()).size(11.5).color(TEXT_MUTED))
                        .padding([4, 8])
                        .style(|_| container::Style {
                            background: Some(Background::Color(Color::from_rgb8(0x24, 0x28, 0x36))),
                            border: Border {
                                color: Color::from_rgb8(0x32, 0x37, 0x48),
                                width: 1.0,
                                radius: 6.0.into(),
                            },
                            ..container::Style::default()
                        }),
                    button(text("Remove").size(12).color(Color::from_rgb8(0xf8, 0x71, 0x71)))
                        .on_press(Message::SettingRemoveSearchEngine(idx))
                        .padding([4, 8])
                        .style(|_, status| button::Style {
                            background: if matches!(status, button::Status::Hovered) {
                                Some(Background::Color(Color::from_rgba(0.937, 0.267, 0.267, 0.14)))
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
                .spacing(10)
                .align_y(Alignment::Center)
                .padding([8, 12]),
            )
            .width(Length::Fill)
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgb8(0x16, 0x1a, 0x24))),
                border: Border {
                    color: Color::from_rgb8(0x25, 0x2a, 0x38),
                    width: 1.0,
                    radius: 8.0.into(),
                },
                ..container::Style::default()
            });
            kw_rows = kw_rows.push(row_item);
        }

        let add_eng_row = row![
            text_input("Name (GitHub)", &self.settings_new_eng_name)
                .on_input(Message::SettingNewEngNameChanged)
                .padding([8, 10])
                .size(12.5)
                .width(Length::FillPortion(2))
                .style(settings_input_style(accent)),
            text_input("@gh", &self.settings_new_eng_kw)
                .on_input(Message::SettingNewEngKwChanged)
                .padding([8, 10])
                .size(12.5)
                .width(Length::FillPortion(1))
                .style(settings_input_style(accent)),
            text_input("https://github.com/search?q={}", &self.settings_new_eng_url)
                .on_input(Message::SettingNewEngUrlChanged)
                .on_submit(Message::SettingAddSearchEngine)
                .padding([8, 10])
                .size(12.5)
                .width(Length::FillPortion(3))
                .style(settings_input_style(accent)),
            self.primary_btn("+ Add", Message::SettingAddSearchEngine),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        column![
            text("Search").size(22).color(TEXT_PRIMARY),
            Self::settings_card(
                "Default Search Engine",
                column![
                    grid,
                    row![
                        text_input("https://www.google.com/search?q={}", &self.settings_search_tmpl_input)
                            .on_input(Message::SettingSearchTmplChanged)
                            .on_submit(Message::SettingApplySearchTmpl)
                            .padding([8, 12])
                            .size(13)
                            .width(Length::Fill)
                            .style(settings_input_style(accent)),
                        button(text("Apply URL Template").size(12.5).color(TEXT_PRIMARY))
                            .on_press(Message::SettingApplySearchTmpl)
                            .padding([8, 14])
                            .style(subtle_btn_style(8.0)),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                ]
                .spacing(12)
                .into(),
            ),
            Self::settings_card(
                "Search Shortcuts (@keyword)",
                column![
                    text("Type e.g. \"@google rust\" or \"@wiki linux\" in the address bar to search directly.")
                        .size(12)
                        .color(TEXT_MUTED),
                    kw_rows,
                    add_eng_row,
                ]
                .spacing(10)
                .into(),
            ),
            Self::settings_card(
                "Address Bar Suggestions",
                column![
                    text("Choose which local suggestions appear while typing in the URL bar:")
                        .size(12)
                        .color(TEXT_MUTED),
                    checkbox("Browsing history", self.config.search.suggest_history)
                        .on_toggle(Message::SettingSuggestHistory)
                        .size(16)
                        .style(Self::themed_checkbox_style(accent)),
                    checkbox("Bookmarks", self.config.search.suggest_bookmarks)
                        .on_toggle(Message::SettingSuggestBookmarks)
                        .size(16)
                        .style(Self::themed_checkbox_style(accent)),
                    checkbox("Open tabs (switch directly)", self.config.search.suggest_open_tabs)
                        .on_toggle(Message::SettingSuggestTabs)
                        .size(16)
                        .style(Self::themed_checkbox_style(accent)),
                    checkbox("Startpage shortcuts", self.config.search.suggest_shortcuts)
                        .on_toggle(Message::SettingSuggestShortcuts)
                        .size(16)
                        .style(Self::themed_checkbox_style(accent)),
                ]
                .spacing(10)
                .into(),
            ),
        ]
        .spacing(14)
        .into()
    }

    fn view_settings_privacy(&self) -> Element<'_, Message> {
        let accent = self.ui_accent();
        let tp = self.config.privacy.tracking_protection.as_str();
        let doh = self.config.privacy.doh_mode.as_str();
        let hist_mode = self.config.privacy.history_mode.as_str();
        let exceptions = self.site_prefs.shield_disabled_hosts();

        let tp_card = |id: &'static str, title: &'static str, desc: &'static str| {
            let active = tp == id;
            button(
                column![
                    text(title).size(13).color(TEXT_PRIMARY),
                    text(desc).size(11).color(TEXT_MUTED),
                ]
                .spacing(4),
            )
            .on_press(Message::SettingTracking(id.to_string()))
            .padding(12)
            .width(Length::FillPortion(1))
            .style(move |_, status| button::Style {
                background: Some(Background::Color(if active {
                    Color::from_rgba(accent.r, accent.g, accent.b, 0.14)
                } else if matches!(status, button::Status::Hovered) {
                    Color::from_rgb8(0x20, 0x24, 0x31)
                } else {
                    Color::from_rgb8(0x18, 0x1c, 0x26)
                })),
                border: Border {
                    color: if active {
                        accent
                    } else {
                        Color::from_rgb8(0x2a, 0x2f, 0x3e)
                    },
                    width: if active { 1.4 } else { 1.0 },
                    radius: 8.0.into(),
                },
                ..button::Style::default()
            })
        };

        let mut cookies_col = column![
            text(format!(
                "Stored cookies, cache, and site data currently use {} of disk space.",
                self.settings_disk_usage_text
            ))
            .size(12)
            .color(TEXT_MUTED),
            row![
                button(text("Clear Data…").size(12.5).color(TEXT_PRIMARY))
                    .on_press(Message::SettingClearCache)
                    .padding([7, 14])
                    .style(subtle_btn_style(8.0)),
                button(text("Clear Cookies").size(12.5).color(TEXT_PRIMARY))
                    .on_press(Message::SettingClearCookies)
                    .padding([7, 14])
                    .style(subtle_btn_style(8.0)),
            ]
            .spacing(8),
            row![
                text_input("Specific domain (e.g. github.com)", &self.settings_clear_domain_input)
                    .on_input(Message::SettingClearDomainChanged)
                    .on_submit(Message::SettingClearSiteDataDomain)
                    .padding([8, 12])
                    .size(12.5)
                    .width(Length::Fill)
                    .style(settings_input_style(accent)),
                button(text("Clear Site Data").size(12.5).color(TEXT_PRIMARY))
                    .on_press(Message::SettingClearSiteDataDomain)
                    .padding([8, 14])
                    .style(subtle_btn_style(8.0)),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            self.toggle_row(
                "Delete cookies and site data when Shoclaw is closed",
                "",
                self.config.privacy.clear_cookies_on_close,
                Message::SettingClearCookiesOnClose,
            ),
            button(
                text(format!(
                    "{} Manage Shield Exceptions ({})",
                    if self.settings_shield_exceptions_open { "v" } else { ">" },
                    exceptions.len()
                ))
                .size(12.5)
                .color(TEXT_PRIMARY),
            )
            .on_press(Message::SettingToggleShieldExceptions)
            .padding([4, 2])
            .style(|_, _| button::Style {
                background: None,
                ..button::Style::default()
            }),
        ]
        .spacing(10);

        if self.settings_shield_exceptions_open {
            if exceptions.is_empty() {
                cookies_col = cookies_col.push(
                    text("No sites have Shoclaw Shield disabled.")
                        .size(12)
                        .color(TEXT_MUTED),
                );
            } else {
                for host in exceptions {
                    let h_reenable = host.clone();
                    cookies_col = cookies_col.push(
                        row![
                            text(host).size(12.5).color(TEXT_PRIMARY),
                            Space::with_width(Length::Fill),
                            button(text("Re-enable Shield").size(11.5).color(accent))
                                .on_press(Message::SettingReenableShieldHost(h_reenable))
                                .padding([4, 10])
                                .style(subtle_btn_style(6.0)),
                        ]
                        .align_y(Alignment::Center),
                    );
                }
            }
        }

        column![
            text("Privacy & Security").size(22).color(TEXT_PRIMARY),
            Self::settings_card(
                "Enhanced Tracking Protection",
                column![
                    row![
                        tp_card(
                            "standard",
                            "Standard",
                            "Blocks known ad networks & scripts"
                        ),
                        tp_card(
                            "strict",
                            "Strict",
                            "Also blocks 3rd-party telemetry & analytics"
                        ),
                        tp_card(
                            "off",
                            "Off",
                            "Disables Shield across all sites"
                        ),
                    ]
                    .spacing(10),
                    self.toggle_row(
                        "Send DNT & Global Privacy Control (Sec-GPC: 1) headers",
                        "Requests websites not to sell or track your personal data",
                        self.config.privacy.send_dnt_gpc,
                        Message::SettingDntGpc,
                    ),
                    self.toggle_row(
                        "HTTPS-Only Mode",
                        "Automatically upgrades external HTTP links to HTTPS",
                        self.config.privacy.https_only,
                        Message::SettingHttpsOnly,
                    ),
                ]
                .spacing(12)
                .into(),
            ),
            Self::settings_card("Cookies and Site Data", cookies_col.into()),
            Self::settings_card(
                "History",
                column![
                    radio(
                        "Remember browsing history and session tabs",
                        "remember",
                        Some(hist_mode),
                        |m| Message::SettingHistoryMode(m.to_string()),
                    )
                    .size(16)
                    .style(Self::themed_radio_style(accent)),
                    radio(
                        "Never remember history (skip saving history & session)",
                        "never",
                        Some(hist_mode),
                        |m| Message::SettingHistoryMode(m.to_string()),
                    )
                    .size(16)
                    .style(Self::themed_radio_style(accent)),
                ]
                .spacing(10)
                .into(),
            ),
            Self::settings_card(
                "DNS over HTTPS (DoH)",
                column![
                    text("Encrypts DNS lookups inside Chromium (applied live & persisted).")
                        .size(12)
                        .color(TEXT_MUTED),
                    row![
                        self.pill_btn("Off", doh == "off", Message::SettingDoh("off".into())),
                        self.pill_btn(
                            "Cloudflare",
                            doh == "cloudflare",
                            Message::SettingDoh("cloudflare".into()),
                        ),
                        self.pill_btn("Quad9", doh == "quad9", Message::SettingDoh("quad9".into())),
                        self.pill_btn("Google", doh == "google", Message::SettingDoh("google".into())),
                        self.pill_btn("Custom", doh == "custom", Message::SettingDoh("custom".into())),
                    ]
                    .spacing(8),
                    row![
                        text_input("https://dns.example.com/dns-query", &self.settings_doh_custom_input)
                            .on_input(Message::SettingDohCustomChanged)
                            .on_submit(Message::SettingApplyDohCustom)
                            .padding([8, 12])
                            .size(12.5)
                            .width(Length::Fill)
                            .style(settings_input_style(accent)),
                        button(text("Apply").size(12.5).color(TEXT_PRIMARY))
                            .on_press(Message::SettingApplyDohCustom)
                            .padding([8, 14])
                            .style(subtle_btn_style(8.0)),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                ]
                .spacing(10)
                .into(),
            ),
        ]
        .spacing(14)
        .into()
    }

    fn view_settings_passwords(&self) -> Element<'_, Message> {
        let accent = self.ui_accent();
        let has_primary = !self.config.privacy.primary_password_hash.is_empty();
        let pw_count = self.passwords.entries.len();
        let exc_count = self.config.privacy.never_save_origins.len();

        let mut pw_card = column![
            self.toggle_row(
                "Ask to save passwords",
                "Shows save prompt popup from the URL bar after logging in",
                self.config.privacy.ask_save_passwords,
                Message::SettingAskSavePasswords,
            ),
            self.toggle_row(
                "Save and autofill usernames and passwords",
                "Automatically fills login fields when a single saved account matches",
                self.config.privacy.autofill_passwords,
                Message::SettingAutofillPasswords,
            ),
            button(
                text(format!(
                    "{} Manage Password Exceptions ({})",
                    if self.settings_pw_exceptions_open { "v" } else { ">" },
                    exc_count
                ))
                .size(12.5)
                .color(TEXT_PRIMARY),
            )
            .on_press(Message::SettingTogglePwExceptions)
            .padding([4, 2])
            .style(|_, _| button::Style {
                background: None,
                ..button::Style::default()
            }),
        ]
        .spacing(12);

        if self.settings_pw_exceptions_open {
            pw_card = pw_card.push(
                row![
                    text_input("https://example.com", &self.settings_pw_exception_input)
                        .on_input(Message::SettingPwExceptionInputChanged)
                        .on_submit(Message::SettingAddPwException)
                        .padding([8, 12])
                        .size(12.5)
                        .width(Length::Fill)
                        .style(settings_input_style(accent)),
                    button(text("Add Exception").size(12.5).color(TEXT_PRIMARY))
                        .on_press(Message::SettingAddPwException)
                        .padding([8, 14])
                        .style(subtle_btn_style(8.0)),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            );
            for origin in &self.config.privacy.never_save_origins {
                let o_rem = origin.clone();
                pw_card = pw_card.push(
                    row![
                        text(origin.clone()).size(12.5).color(TEXT_PRIMARY),
                        Space::with_width(Length::Fill),
                        button(text("Remove").size(11.5).color(Color::from_rgb8(0xf8, 0x71, 0x71)))
                            .on_press(Message::SettingRemovePwException(o_rem))
                            .padding([4, 8])
                            .style(subtle_btn_style(6.0)),
                    ]
                    .align_y(Alignment::Center),
                );
            }
        }

        pw_card = pw_card.push(
            row![
                button(
                    text(format!("Manage Saved Passwords ({})", pw_count))
                        .size(12.5)
                        .color(Color::BLACK),
                )
                .on_press(Message::TogglePasswordsDrawer)
                .padding([8, 14])
                .style(move |_, status| Self::themed_accent_btn_style(accent, status, 8.0)),
                button(text("Export CSV").size(12.5).color(TEXT_PRIMARY))
                    .on_press(Message::ExportPasswordsCsv)
                    .padding([8, 14])
                    .style(subtle_btn_style(8.0)),
                button(text("Import CSV").size(12.5).color(TEXT_PRIMARY))
                    .on_press(Message::ImportPasswordsCsv)
                    .padding([8, 14])
                    .style(subtle_btn_style(8.0)),
            ]
            .spacing(8),
        );

        let mut prot_col = column![
            row![
                text(if has_primary {
                    "Primary Vault Password is active."
                } else {
                    "No Primary Password set. Protect your saved logins with a vault lock."
                })
                .size(12.5)
                .color(TEXT_MUTED),
                Space::with_width(Length::Fill),
                button(text("Set Primary Password…").size(12.5).color(TEXT_PRIMARY))
                    .on_press(Message::SettingTogglePwLock)
                    .padding([7, 14])
                    .style(subtle_btn_style(8.0)),
            ]
            .align_y(Alignment::Center),
        ]
        .spacing(12);

        if self.settings_pw_lock_open {
            let mut lock_row = row![
                text_input("New primary password...", &self.settings_primary_pw_input)
                    .secure(true)
                    .on_input(Message::SettingPrimaryPwChanged)
                    .on_submit(Message::SettingSavePrimaryPw)
                    .padding([8, 12])
                    .size(12.5)
                    .width(Length::Fill)
                    .style(settings_input_style(accent)),
                self.primary_btn("Save Lock", Message::SettingSavePrimaryPw),
            ]
            .spacing(8)
            .align_y(Alignment::Center);
            if has_primary {
                lock_row = lock_row.push(
                    button(text("Remove Lock").size(12.5).color(Color::from_rgb8(0xf8, 0x71, 0x71)))
                        .on_press(Message::SettingClearPrimaryPw)
                        .padding([8, 12])
                        .style(subtle_btn_style(8.0)),
                );
            }
            prot_col = prot_col.push(lock_row);
        }

        prot_col = prot_col.push(
            row![
                container(
                    text(if self.settings_generated_pw.is_empty() {
                        "Click Generate for a strong 16-char password"
                    } else {
                        self.settings_generated_pw.as_str()
                    })
                    .size(12.5)
                    .color(if self.settings_generated_pw.is_empty() {
                        TEXT_MUTED
                    } else {
                        TEXT_PRIMARY
                    }),
                )
                .padding([9, 12])
                .width(Length::Fill)
                .style(|_| container::Style {
                    background: Some(Background::Color(Color::from_rgb8(0x0f, 0x11, 0x17))),
                    border: Border {
                        color: Color::from_rgb8(0x28, 0x2d, 0x3b),
                        width: 1.0,
                        radius: 8.0.into(),
                    },
                    ..container::Style::default()
                }),
                button(text("Generate & Copy").size(12.5).color(TEXT_PRIMARY))
                    .on_press(Message::SettingGenerateStrongPw)
                    .padding([8, 14])
                    .style(subtle_btn_style(8.0)),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        );

        column![
            text("Passwords & Autofill").size(22).color(TEXT_PRIMARY),
            Self::settings_card("Passwords", pw_card.into()),
            Self::settings_card("Additional Protections", prot_col.into()),
        ]
        .spacing(14)
        .into()
    }

    fn view_settings_appearance(&self) -> Element<'_, Message> {
        let accent = self.ui_accent();
        let scheme = self.config.appearance.website_color_scheme.as_str();
        let cur_accent_hex = self.config.appearance.accent_color.as_str();
        let density = self.config.appearance.density.as_str();
        let zoom_cur = self.config.appearance.default_zoom;
        let mf = self.config.appearance.min_font_size;

        let scheme_card = |id: &'static str, label: &'static str| {
            let active = scheme == id;
            let mini_pane = |is_light: bool| -> Element<'_, Message> {
                let page_bg = if is_light {
                    Color::from_rgb8(0xf4, 0xf6, 0xfa)
                } else {
                    Color::from_rgb8(0x11, 0x15, 0x1e)
                };
                let chrome_bg = if is_light {
                    Color::from_rgb8(0xe2, 0xe6, 0xf0)
                } else {
                    Color::from_rgb8(0x1a, 0x1f, 0x2c)
                };
                let card_bg = if is_light {
                    Color::WHITE
                } else {
                    Color::from_rgb8(0x19, 0x1e, 0x2b)
                };
                let card_border = if is_light {
                    Color::from_rgb8(0xd6, 0xdc, 0xe8)
                } else {
                    Color::from_rgb8(0x28, 0x2f, 0x42)
                };
                let bar_col = if is_light {
                    Color::from_rgb8(0xc7, 0xcf, 0xdf)
                } else {
                    Color::from_rgb8(0x32, 0x39, 0x4e)
                };
                let pill_col = if is_light {
                    Color::WHITE
                } else {
                    Color::from_rgb8(0x10, 0x13, 0x1b)
                };
                container(
                    column![
                        container(
                            row![
                                container(Space::new(Length::Fixed(4.0), Length::Fixed(4.0)))
                                    .style(move |_| container::Style {
                                        background: Some(Background::Color(accent)),
                                        border: Border {
                                            radius: 99.0.into(),
                                            ..Border::default()
                                        },
                                        ..container::Style::default()
                                    }),
                                container(Space::new(Length::Fill, Length::Fixed(5.0))).style(
                                    move |_| container::Style {
                                        background: Some(Background::Color(pill_col)),
                                        border: Border {
                                            radius: 99.0.into(),
                                            ..Border::default()
                                        },
                                        ..container::Style::default()
                                    },
                                ),
                            ]
                            .spacing(5)
                            .align_y(Alignment::Center)
                            .padding([3, 6]),
                        )
                        .width(Length::Fill)
                        .height(Length::Fixed(13.0))
                        .style(move |_| container::Style {
                            background: Some(Background::Color(chrome_bg)),
                            ..container::Style::default()
                        }),
                        container(
                            column![
                                container(
                                    column![
                                        container(Space::new(Length::Fixed(34.0), Length::Fixed(4.0)))
                                            .style(move |_| container::Style {
                                                background: Some(Background::Color(accent)),
                                                border: Border {
                                                    radius: 2.0.into(),
                                                    ..Border::default()
                                                },
                                                ..container::Style::default()
                                            }),
                                        container(Space::new(Length::Fill, Length::Fixed(3.0)))
                                            .style(move |_| container::Style {
                                                background: Some(Background::Color(bar_col)),
                                                border: Border {
                                                    radius: 2.0.into(),
                                                    ..Border::default()
                                                },
                                                ..container::Style::default()
                                            }),
                                    ]
                                    .spacing(4)
                                    .padding(6),
                                )
                                .width(Length::Fill)
                                .style(move |_| container::Style {
                                    background: Some(Background::Color(card_bg)),
                                    border: Border {
                                        color: card_border,
                                        width: 1.0,
                                        radius: 4.0.into(),
                                    },
                                    ..container::Style::default()
                                }),
                                container(Space::new(Length::Fixed(46.0), Length::Fixed(3.0))).style(
                                    move |_| container::Style {
                                        background: Some(Background::Color(bar_col)),
                                        border: Border {
                                            radius: 2.0.into(),
                                            ..Border::default()
                                        },
                                        ..container::Style::default()
                                    },
                                ),
                            ]
                            .spacing(5)
                            .padding(6),
                        )
                        .width(Length::Fill)
                        .height(Length::Fill),
                    ],
                )
                .width(Length::Fill)
                .height(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(page_bg)),
                    ..container::Style::default()
                })
                .into()
            };

            let preview: Element<'_, Message> = if id == "system" {
                row![
                    container(mini_pane(false)).width(Length::FillPortion(1)).height(Length::Fill),
                    container(Space::new(Length::Fixed(1.0), Length::Fill)).style(|_| {
                        container::Style {
                            background: Some(Background::Color(Color::from_rgb8(0x30, 0x36, 0x48))),
                            ..container::Style::default()
                        }
                    }),
                    container(mini_pane(true)).width(Length::FillPortion(1)).height(Length::Fill),
                ]
                .into()
            } else {
                mini_pane(id == "light")
            };

            button(
                column![
                    container(preview)
                        .width(Length::Fixed(112.0))
                        .height(Length::Fixed(64.0))
                        .clip(true)
                        .style(|_| container::Style {
                            border: Border {
                                color: Color::from_rgb8(0x32, 0x38, 0x4a),
                                width: 1.0,
                                radius: 7.0.into(),
                            },
                            ..container::Style::default()
                        }),
                    text(label).size(12).color(if active { TEXT_PRIMARY } else { TEXT_MUTED }),
                ]
                .spacing(8)
                .align_x(Alignment::Center)
                .width(Length::Fill),
            )
            .on_press(Message::SettingWebsiteAppearance(id.to_string()))
            .padding([12, 14])
            .width(Length::Fixed(164.0))
            .style(move |_, status| button::Style {
                background: Some(Background::Color(if active {
                    Color::from_rgba(accent.r, accent.g, accent.b, 0.12)
                } else if matches!(status, button::Status::Hovered) {
                    Color::from_rgb8(0x1f, 0x24, 0x31)
                } else {
                    Color::from_rgb8(0x18, 0x1b, 0x25)
                })),
                border: Border {
                    color: if active {
                        accent
                    } else {
                        Color::from_rgb8(0x26, 0x2b, 0x38)
                    },
                    width: if active { 1.4 } else { 1.0 },
                    radius: 10.0.into(),
                },
                ..button::Style::default()
            })
        };

        let mut accent_row = row![].spacing(8);
        for &(name, hex) in ACCENT_PALETTE {
            let active = cur_accent_hex.eq_ignore_ascii_case(hex);
            let sw = crate::ui::icons::parse_hex_color(hex);
            accent_row = accent_row.push(
                button(
                    row![
                        container(Space::new(Length::Fixed(10.0), Length::Fixed(10.0))).style(
                            move |_| container::Style {
                                background: Some(Background::Color(if active {
                                    Color::BLACK
                                } else {
                                    sw
                                })),
                                border: Border {
                                    radius: 99.0.into(),
                                    ..Border::default()
                                },
                                ..container::Style::default()
                            },
                        ),
                        text(name)
                            .size(12.5)
                            .color(if active { Color::BLACK } else { TEXT_PRIMARY }),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .on_press(Message::SettingAccentColor(hex.to_string()))
                .padding([7, 14])
                .style(move |_, status| {
                    if active {
                        Self::themed_accent_btn_style(accent, status, 8.0)
                    } else {
                        subtle_btn_style(8.0)(&iced::Theme::Dark, status)
                    }
                }),
            );
        }

        let zoom_opts: &[(&str, f64)] = &[
            ("80%", -1.2),
            ("90%", -0.6),
            ("100%", 0.0),
            ("110%", 0.5),
            ("125%", 1.2),
            ("150%", 2.2),
        ];
        let mut zoom_row = row![].spacing(8);
        for &(lbl, zv) in zoom_opts {
            let active = (zoom_cur - zv).abs() < 0.25;
            zoom_row = zoom_row.push(self.pill_btn(lbl, active, Message::SettingDefaultZoom(zv)));
        }

        column![
            text("Appearance").size(22).color(TEXT_PRIMARY),
            Self::settings_card(
                "Website Appearance",
                column![
                    row![
                        scheme_card("system", "System"),
                        scheme_card("light", "Light"),
                        scheme_card("dark", "Dark"),
                    ]
                    .spacing(12),
                    text("Browser Accent Color").size(12).color(TEXT_MUTED),
                    accent_row,
                ]
                .spacing(12)
                .into(),
            ),
            Self::settings_card(
                "Window Density, Zoom & Fonts",
                column![
                    row![
                        self.pill_btn("Compact", density == "compact", Message::SettingDensity("compact".into())),
                        self.pill_btn("Standard", density == "standard", Message::SettingDensity("standard".into())),
                        self.pill_btn("Touch", density == "touch", Message::SettingDensity("touch".into())),
                    ]
                    .spacing(8),
                    text("Default Page Zoom").size(12).color(TEXT_MUTED),
                    zoom_row,
                    Self::stepper_row(
                        "Minimum Web Font Size (px)",
                        format!("{}", mf),
                        Message::SettingMinFontSize(mf - 1),
                        Message::SettingMinFontSize(mf + 1),
                    ),
                ]
                .spacing(12)
                .into(),
            ),
        ]
        .spacing(14)
        .into()
    }

    fn view_settings_downloads(&self) -> Element<'_, Message> {
        let dir = effective_downloads_dir().to_string_lossy().to_string();
        let dir_for_open = dir.clone();

        column![
            text("Downloads").size(22).color(TEXT_PRIMARY),
            Self::settings_card(
                "Save Files To",
                column![
                    row![
                        container(text(dir).size(12.5).color(TEXT_PRIMARY))
                            .padding([9, 12])
                            .width(Length::Fill)
                            .style(|_| container::Style {
                                background: Some(Background::Color(Color::from_rgb8(0x0f, 0x11, 0x17))),
                                border: Border {
                                    color: Color::from_rgb8(0x28, 0x2d, 0x3b),
                                    width: 1.0,
                                    radius: 8.0.into(),
                                },
                                ..container::Style::default()
                            }),
                        button(text("Browse…").size(12.5).color(TEXT_PRIMARY))
                            .on_press(Message::SettingPickDownloadsDir)
                            .padding([8, 14])
                            .style(subtle_btn_style(8.0)),
                        button(text("Open Folder").size(12.5).color(TEXT_PRIMARY))
                            .on_press(Message::RevealDownload(dir_for_open))
                            .padding([8, 14])
                            .style(subtle_btn_style(8.0)),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                    self.toggle_row(
                        "Always ask where to save files before downloading",
                        "",
                        self.config.downloads.ask_where_to_save,
                        Message::SettingAskWhereToSave,
                    ),
                    self.toggle_row(
                        "Clear completed downloads list on exit",
                        "",
                        self.config.downloads.clear_on_exit,
                        Message::SettingClearDownloadsOnExit,
                    ),
                    self.toggle_row(
                        "Open PDF files directly in Shoclaw",
                        "",
                        self.config.downloads.open_pdf_internally,
                        Message::SettingOpenPdfInternally,
                    ),
                    row![self.primary_btn(
                        "View Downloads History (Ctrl+J)",
                        Message::OpenInternalPage("shoclaw://downloads".to_string()),
                    )],
                ]
                .spacing(12)
                .into(),
            ),
        ]
        .spacing(14)
        .into()
    }

    fn view_settings_tabs(&self) -> Element<'_, Message> {
        let accent = self.ui_accent();
        let is_horiz = self.config.tabs.tab_layout == TabLayout::Horizontal;
        let sb_mode = self.layout.mode;
        let max_t = self.config.performance.max_active_tabs;
        let idle_m = self.config.performance.hibernate_after_minutes;

        fn layout_card<'a>(
            accent: Color,
            title: &'static str,
            sub: &'static str,
            active: bool,
            mini_diagram: Element<'a, Message>,
            msg: Message,
        ) -> Element<'a, Message> {
            button(
                column![
                    container(mini_diagram)
                        .width(Length::Fixed(112.0))
                        .height(Length::Fixed(64.0))
                        .clip(true)
                        .style(|_| container::Style {
                            border: Border {
                                color: Color::from_rgb8(0x32, 0x38, 0x4a),
                                width: 1.0,
                                radius: 7.0.into(),
                            },
                            ..container::Style::default()
                        }),
                    text(title).size(12.5).color(TEXT_PRIMARY),
                    text(sub).size(10.5).color(TEXT_MUTED),
                ]
                .spacing(6)
                .align_x(Alignment::Center)
                .width(Length::Fill),
            )
            .on_press(msg)
            .padding([12, 10])
            .width(Length::FillPortion(1))
            .style(move |_, status| button::Style {
                background: Some(Background::Color(if active {
                    Color::from_rgba(accent.r, accent.g, accent.b, 0.12)
                } else if matches!(status, button::Status::Hovered) {
                    Color::from_rgb8(0x1f, 0x24, 0x31)
                } else {
                    Color::from_rgb8(0x18, 0x1b, 0x25)
                })),
                border: Border {
                    color: if active {
                        accent
                    } else {
                        Color::from_rgb8(0x26, 0x2b, 0x38)
                    },
                    width: if active { 1.4 } else { 1.0 },
                    radius: 10.0.into(),
                },
                ..button::Style::default()
            })
            .into()
        }

        let mini_viewport = |accent: Color| -> Element<'_, Message> {
            container(
                column![
                    container(Space::new(Length::Fill, Length::Fixed(14.0))).style(|_| {
                        container::Style {
                            background: Some(Background::Color(Color::from_rgb8(0x18, 0x1c, 0x27))),
                            border: Border {
                                color: Color::from_rgb8(0x27, 0x2d, 0x3e),
                                width: 1.0,
                                radius: 4.0.into(),
                            },
                            ..container::Style::default()
                        }
                    }),
                    container(Space::new(Length::Fixed(28.0), Length::Fixed(3.0))).style(
                        move |_| container::Style {
                            background: Some(Background::Color(accent)),
                            border: Border {
                                radius: 2.0.into(),
                                ..Border::default()
                            },
                            ..container::Style::default()
                        },
                    ),
                    container(Space::new(Length::Fill, Length::Fixed(3.0))).style(|_| {
                        container::Style {
                            background: Some(Background::Color(Color::from_rgb8(0x2b, 0x32, 0x44))),
                            border: Border {
                                radius: 2.0.into(),
                                ..Border::default()
                            },
                            ..container::Style::default()
                        }
                    }),
                ]
                .spacing(5)
                .padding(7),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgb8(0x10, 0x13, 0x1c))),
                ..container::Style::default()
            })
            .into()
        };

        let horiz_diag = column![
            container(
                row![
                    container(Space::new(Length::Fixed(24.0), Length::Fixed(7.0))).style(
                        move |_| container::Style {
                            background: Some(Background::Color(Color::from_rgba(
                                accent.r, accent.g, accent.b, 0.28
                            ))),
                            border: Border {
                                color: accent,
                                width: 1.0,
                                radius: 3.0.into(),
                            },
                            ..container::Style::default()
                        },
                    ),
                    container(Space::new(Length::Fixed(20.0), Length::Fixed(7.0))).style(|_| {
                        container::Style {
                            background: Some(Background::Color(Color::from_rgb8(0x23, 0x28, 0x38))),
                            border: Border {
                                radius: 3.0.into(),
                                ..Border::default()
                            },
                            ..container::Style::default()
                        }
                    }),
                    container(Space::new(Length::Fixed(20.0), Length::Fixed(7.0))).style(|_| {
                        container::Style {
                            background: Some(Background::Color(Color::from_rgb8(0x23, 0x28, 0x38))),
                            border: Border {
                                radius: 3.0.into(),
                                ..Border::default()
                            },
                            ..container::Style::default()
                        }
                    }),
                ]
                .spacing(4)
                .align_y(Alignment::Center)
                .padding([0, 5]),
            )
            .width(Length::Fill)
            .height(Length::Fixed(13.0))
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgb8(0x16, 0x1a, 0x24))),
                ..container::Style::default()
            }),
            container(
                container(Space::new(Length::Fixed(48.0), Length::Fixed(5.0)))
                    .style(|_| container::Style {
                        background: Some(Background::Color(Color::from_rgb8(0x0f, 0x12, 0x1a))),
                        border: Border {
                            radius: 99.0.into(),
                            ..Border::default()
                        },
                        ..container::Style::default()
                    }),
            )
            .width(Length::Fill)
            .height(Length::Fixed(10.0))
            .center_x(Length::Fill)
            .center_y(Length::Fixed(10.0))
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgb8(0x13, 0x17, 0x21))),
                ..container::Style::default()
            }),
            mini_viewport(accent),
        ]
        .into();

        let vert_diag = row![
            container(
                column![
                    container(Space::new(Length::Fill, Length::Fixed(6.0))).style(move |_| {
                        container::Style {
                            background: Some(Background::Color(Color::from_rgba(
                                accent.r, accent.g, accent.b, 0.28
                            ))),
                            border: Border {
                                color: accent,
                                width: 1.0,
                                radius: 3.0.into(),
                            },
                            ..container::Style::default()
                        }
                    }),
                    container(Space::new(Length::Fill, Length::Fixed(6.0))).style(|_| {
                        container::Style {
                            background: Some(Background::Color(Color::from_rgb8(0x23, 0x28, 0x38))),
                            border: Border {
                                radius: 3.0.into(),
                                ..Border::default()
                            },
                            ..container::Style::default()
                        }
                    }),
                    container(Space::new(Length::Fill, Length::Fixed(6.0))).style(|_| {
                        container::Style {
                            background: Some(Background::Color(Color::from_rgb8(0x23, 0x28, 0x38))),
                            border: Border {
                                radius: 3.0.into(),
                                ..Border::default()
                            },
                            ..container::Style::default()
                        }
                    }),
                ]
                .spacing(4)
                .padding([6, 4]),
            )
            .width(Length::Fixed(28.0))
            .height(Length::Fill)
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgb8(0x16, 0x1a, 0x24))),
                ..container::Style::default()
            }),
            column![
                container(
                    container(Space::new(Length::Fixed(38.0), Length::Fixed(5.0))).style(|_| {
                        container::Style {
                            background: Some(Background::Color(Color::from_rgb8(0x0f, 0x12, 0x1a))),
                            border: Border {
                                radius: 99.0.into(),
                                ..Border::default()
                            },
                            ..container::Style::default()
                        }
                    }),
                )
                .width(Length::Fill)
                .height(Length::Fixed(11.0))
                .center_x(Length::Fill)
                .center_y(Length::Fixed(11.0))
                .style(|_| container::Style {
                    background: Some(Background::Color(Color::from_rgb8(0x13, 0x17, 0x21))),
                    ..container::Style::default()
                }),
                mini_viewport(accent),
            ],
        ]
        .into();

        let compact_diag = row![
            container(
                column![
                    container(Space::new(Length::Fixed(7.0), Length::Fixed(7.0))).style(move |_| {
                        container::Style {
                            background: Some(Background::Color(Color::from_rgba(
                                accent.r, accent.g, accent.b, 0.28
                            ))),
                            border: Border {
                                color: accent,
                                width: 1.0,
                                radius: 3.0.into(),
                            },
                            ..container::Style::default()
                        }
                    }),
                    container(Space::new(Length::Fixed(7.0), Length::Fixed(7.0))).style(|_| {
                        container::Style {
                            background: Some(Background::Color(Color::from_rgb8(0x23, 0x28, 0x38))),
                            border: Border {
                                radius: 3.0.into(),
                                ..Border::default()
                            },
                            ..container::Style::default()
                        }
                    }),
                    container(Space::new(Length::Fixed(7.0), Length::Fixed(7.0))).style(|_| {
                        container::Style {
                            background: Some(Background::Color(Color::from_rgb8(0x23, 0x28, 0x38))),
                            border: Border {
                                radius: 3.0.into(),
                                ..Border::default()
                            },
                            ..container::Style::default()
                        }
                    }),
                ]
                .spacing(4)
                .align_x(Alignment::Center)
                .padding([6, 3]),
            )
            .width(Length::Fixed(14.0))
            .height(Length::Fill)
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgb8(0x16, 0x1a, 0x24))),
                ..container::Style::default()
            }),
            column![
                container(
                    container(Space::new(Length::Fixed(42.0), Length::Fixed(5.0))).style(|_| {
                        container::Style {
                            background: Some(Background::Color(Color::from_rgb8(0x0f, 0x12, 0x1a))),
                            border: Border {
                                radius: 99.0.into(),
                                ..Border::default()
                            },
                            ..container::Style::default()
                        }
                    }),
                )
                .width(Length::Fill)
                .height(Length::Fixed(11.0))
                .center_x(Length::Fill)
                .center_y(Length::Fixed(11.0))
                .style(|_| container::Style {
                    background: Some(Background::Color(Color::from_rgb8(0x13, 0x17, 0x21))),
                    ..container::Style::default()
                }),
                mini_viewport(accent),
            ],
        ]
        .into();

        let zen_diag = column![
            container(Space::new(Length::Fill, Length::Fixed(3.0))).style(move |_| {
                container::Style {
                    background: Some(Background::Color(accent)),
                    ..container::Style::default()
                }
            }),
            mini_viewport(accent),
        ]
        .into();

        let mut cont_list = column![].spacing(0);
        for (idx, cp) in self.config.tabs.containers.iter().enumerate() {
            let cid_edit = cp.id.clone();
            let cid_del = cp.id.clone();
            let ico = crate::ui::icons::icon_handle_colored(
                crate::ui::icons::container_icon_svg(&cp.icon),
                &cp.color_hex,
                16,
            );
            if idx > 0 {
                cont_list = cont_list.push(
                    container(Space::new(Length::Fill, Length::Fixed(1.0))).style(|_| {
                        container::Style {
                            background: Some(Background::Color(Color::from_rgb8(0x26, 0x2a, 0x36))),
                            ..container::Style::default()
                        }
                    }),
                );
            }
            let row_el = row![
                image(ico).width(Length::Fixed(16.0)).height(Length::Fixed(16.0)),
                text(cp.name.clone()).size(13).color(TEXT_PRIMARY),
                Space::with_width(Length::Fill),
                button(text("Edit").size(11.5).color(TEXT_PRIMARY))
                    .on_press(Message::OpenEditContainerModal(cid_edit))
                    .padding([4, 10])
                    .style(subtle_btn_style(999.0)),
                button(text("Delete").size(11.5).color(Color::from_rgb8(0xf8, 0x71, 0x71)))
                    .on_press(Message::DeleteContainer(cid_del))
                    .padding([4, 10])
                    .style(subtle_btn_style(999.0)),
            ]
            .spacing(10)
            .align_y(Alignment::Center)
            .padding([10, 12]);
            cont_list = cont_list.push(row_el);
        }

        column![
            text("Tabs & Browsing").size(22).color(TEXT_PRIMARY),
            Self::settings_card(
                "Browser Layout",
                row![
                    layout_card(
                        accent,
                        "Horizontal tabs",
                        "Tabs at the top",
                        is_horiz,
                        horiz_diag,
                        Message::SettingSidebarLayout(
                            TabLayout::Horizontal,
                            if sb_mode == SidebarMode::Hidden {
                                SidebarMode::Compact
                            } else {
                                sb_mode
                            },
                        ),
                    ),
                    layout_card(
                        accent,
                        "Vertical tabs",
                        "Expanded sidebar",
                        !is_horiz && sb_mode == SidebarMode::Expanded,
                        vert_diag,
                        Message::SettingSidebarLayout(TabLayout::Vertical, SidebarMode::Expanded),
                    ),
                    layout_card(
                        accent,
                        "Compact rail",
                        "Icon sidebar",
                        !is_horiz && sb_mode == SidebarMode::Compact,
                        compact_diag,
                        Message::SettingSidebarLayout(TabLayout::Vertical, SidebarMode::Compact),
                    ),
                    layout_card(
                        accent,
                        "Hidden (Zen)",
                        "Full viewport",
                        !is_horiz && sb_mode == SidebarMode::Hidden,
                        zen_diag,
                        Message::SettingSidebarLayout(TabLayout::Vertical, SidebarMode::Hidden),
                    ),
                ]
                .spacing(10)
                .into(),
            ),
            Self::settings_card(
                "Tabs & Interaction",
                column![
                    self.toggle_row(
                        "Show an image preview when you hover on a tab",
                        "Reuses existing tab paint buffer (~0.1 MB/tab, 0 MB for sleeping tabs)",
                        self.config.tabs.show_tab_hover_preview,
                        Message::SettingTabHoverPreview,
                    ),
                    self.toggle_row(
                        "Switch to newly opened links & tabs immediately",
                        "",
                        self.config.tabs.switch_to_new_tab,
                        Message::SettingSwitchToNewTab,
                    ),
                    self.toggle_row(
                        "Open new tabs next to active tab",
                        "",
                        self.config.tabs.open_next_to_active,
                        Message::SettingOpenNextToActive,
                    ),
                    self.toggle_row(
                        "Ctrl+Tab cycles through tabs in recently used order",
                        "",
                        self.config.tabs.ctrl_tab_mru,
                        Message::SettingCtrlTabMru,
                    ),
                    self.toggle_row(
                        "Middle-click closes tab",
                        "",
                        self.config.tabs.middle_click_close,
                        Message::SettingMiddleClickClose,
                    ),
                    self.toggle_row(
                        "Ask before closing multiple tabs",
                        "",
                        self.config.tabs.confirm_close_multiple,
                        Message::SettingConfirmCloseMultiple,
                    ),
                    self.toggle_row(
                        "Ask before quitting with Ctrl+Q",
                        "",
                        self.config.tabs.confirm_quit,
                        Message::SettingConfirmQuit,
                    ),
                    self.toggle_row(
                        "Mute background tabs automatically",
                        "",
                        self.config.tabs.mute_inactive_tabs,
                        Message::SettingMuteInactiveTabs,
                    ),
                ]
                .spacing(12)
                .into(),
            ),
            Self::settings_card(
                "Memory & Performance",
                column![
                    Self::stepper_row(
                        "Max Active Tabs in RAM",
                        format!("{}", max_t),
                        Message::SettingMaxActiveTabs(max_t.saturating_sub(1).max(1)),
                        Message::SettingMaxActiveTabs(max_t + 1),
                    ),
                    Self::stepper_row(
                        "Auto-hibernate idle tabs after (minutes, 0 = off)",
                        format!("{}", idle_m),
                        Message::SettingHibernateAfterMinutes(idle_m.saturating_sub(1)),
                        Message::SettingHibernateAfterMinutes(idle_m + 1),
                    ),
                    self.toggle_row(
                        "Keep audio-playing tabs awake",
                        "",
                        self.config.performance.keep_audio_awake,
                        Message::SettingKeepAudioAwake,
                    ),
                    self.toggle_row(
                        "Keep pinned tabs awake",
                        "",
                        self.config.performance.keep_pinned_awake,
                        Message::SettingKeepPinnedAwake,
                    ),
                    self.toggle_row(
                        "Use hardware acceleration when available (applied on restart)",
                        "",
                        self.config.performance.hardware_acceleration,
                        Message::SettingHardwareAcceleration,
                    ),
                    self.toggle_row(
                        "Use smooth scrolling (applied on restart)",
                        "",
                        self.config.performance.smooth_scrolling,
                        Message::SettingSmoothScrolling,
                    ),
                    row![
                        button(text("Hibernate Inactive Tabs Now").size(12.5).color(TEXT_PRIMARY))
                            .on_press(Message::SettingHibernateInactiveNow)
                            .padding([8, 14])
                            .style(subtle_btn_style(8.0)),
                    ],
                ]
                .spacing(12)
                .into(),
            ),
            Self::settings_card(
                "Containers",
                column![
                    text("Separate contexts by container so you can organize Personal, Work, Banking, and Shopping tabs.")
                        .size(12)
                        .color(TEXT_MUTED),
                    row![button(text("Add new container").size(12.5).color(TEXT_PRIMARY))
                        .on_press(Message::OpenAddContainerModal)
                        .padding([7, 14])
                        .style(subtle_btn_style(999.0))],
                    container(cont_list).style(|_| container::Style {
                        background: Some(Background::Color(BG_SURFACE)),
                        border: Border {
                            color: BORDER_SUBTLE,
                            width: 1.0,
                            radius: 10.0.into(),
                        },
                        ..container::Style::default()
                    }),
                    checkbox(
                        "Select a container for each new tab",
                        self.config.tabs.select_container_on_new_tab,
                    )
                    .on_toggle(Message::SettingSelectContainerOnNewTab)
                    .size(16)
                    .style(Self::themed_checkbox_style(accent)),
                    checkbox(
                        "Don't use containers for links opened from external apps",
                        self.config.tabs.exclude_external_links_from_containers,
                    )
                    .on_toggle(Message::SettingExcludeExternalContainers)
                    .size(16)
                    .style(Self::themed_checkbox_style(accent)),
                ]
                .spacing(10)
                .into(),
            ),
        ]
        .spacing(14)
        .into()
    }

    fn view_settings_shortcuts(&self) -> Element<'_, Message> {
        let accent = self.ui_accent();

        let kb_row = |label: &'static str, val: &str, on_change: fn(String) -> Message| {
            row![
                text(label).size(13).color(TEXT_PRIMARY).width(Length::FillPortion(2)),
                text_input("", val)
                    .on_input(on_change)
                    .on_submit(Message::SettingSaveKeybindings)
                    .padding([8, 12])
                    .size(12.5)
                    .width(Length::FillPortion(1))
                    .style(settings_input_style(accent)),
                button(text("Save").size(12.5).color(TEXT_PRIMARY))
                    .on_press(Message::SettingSaveKeybindings)
                    .padding([8, 14])
                    .style(subtle_btn_style(8.0)),
            ]
            .spacing(10)
            .align_y(Alignment::Center)
        };

        let pairs: &[(&str, &str)] = &[
            ("Command Palette", self.config.keybindings.command_palette.as_str()),
            ("New Tab", self.config.keybindings.new_tab.as_str()),
            ("Close Tab", self.config.keybindings.close_tab.as_str()),
            ("Reopen Closed Tab", "Ctrl + Shift + T"),
            ("Toggle Sidebar", self.config.keybindings.toggle_sidebar.as_str()),
            ("Switch Vertical / Horizontal Tabs", "Ctrl + Shift + B"),
            ("Toggle Side-by-Side Split View", "Ctrl + Shift + S"),
            ("Find in Page", "Ctrl + F"),
            ("Zoom In / Out / Reset", "Ctrl + + / - / 0"),
            ("Bookmark Page", "Ctrl + D"),
            ("Bookmarks Drawer", "Ctrl + Shift + O"),
            ("History Drawer / Full History", "Ctrl + H / Ctrl + Shift + H"),
            ("Downloads Library", "Ctrl + J"),
            ("Developer Tools", "F12 / Ctrl + Shift + I"),
            ("Responsive Design Mode", "Ctrl + Shift + M"),
            ("Open Settings", "Ctrl + ,"),
            ("Back / Forward", "Alt + <- / Alt + -> / MB4 / MB5"),
        ];

        let mut ref_col = column![].spacing(10);
        for &(action, keys) in pairs {
            ref_col = ref_col.push(
                row![
                    text(action).size(13).color(TEXT_PRIMARY),
                    Space::with_width(Length::Fill),
                    container(text(keys).size(11.5).color(TEXT_MUTED))
                        .padding([4, 10])
                        .style(|_| container::Style {
                            background: Some(Background::Color(Color::from_rgb8(0x1f, 0x24, 0x30))),
                            border: Border {
                                color: Color::from_rgb8(0x2e, 0x34, 0x45),
                                width: 1.0,
                                radius: 6.0.into(),
                            },
                            ..container::Style::default()
                        }),
                ]
                .align_y(Alignment::Center),
            );
        }

        column![
            text("Shortcuts").size(22).color(TEXT_PRIMARY),
            Self::settings_card(
                "Customizable Keybindings",
                column![
                    kb_row("Command Palette", &self.settings_kb_palette, Message::SettingKbPaletteChanged),
                    kb_row("New Tab", &self.settings_kb_new_tab, Message::SettingKbNewTabChanged),
                    kb_row("Close Tab", &self.settings_kb_close_tab, Message::SettingKbCloseTabChanged),
                    kb_row("Toggle Sidebar", &self.settings_kb_sidebar, Message::SettingKbSidebarChanged),
                ]
                .spacing(10)
                .into(),
            ),
            Self::settings_card("All Keyboard Shortcuts", ref_col.into()),
        ]
        .spacing(14)
        .into()
    }
}
