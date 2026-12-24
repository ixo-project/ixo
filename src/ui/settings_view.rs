use iced::widget::{
    button, checkbox, column, container, image, radio, row, scrollable, slider, stack, text,
    text_input, toggler, Space,
};
use iced::{Alignment, Background, Border, Color, ContentFit, Element, Length};

use crate::config::{SidebarMode, TabLayout};
use crate::storage::effective_downloads_dir;
use crate::ui::app::{Message, SettingsCategory, IxoApp};
use crate::ui::theme::UiPalette;

const CATEGORIES: &[(SettingsCategory, &str)] = &[
    (SettingsCategory::HomeStartup, "Home & Startup"),
    (SettingsCategory::Search, "Search"),
    (SettingsCategory::PrivacySecurity, "Privacy & Security"),
    (SettingsCategory::PasswordsAutofill, "Passwords & Autofill"),
    (SettingsCategory::Appearance, "Appearance"),
    (SettingsCategory::Downloads, "Downloads"),
    (SettingsCategory::TabsBrowsing, "Tabs & Browsing"),
    (SettingsCategory::Shortcuts, "Shortcuts"),
    (SettingsCategory::AiAssistant, "AI Assistant"),
];

const ACCENT_PALETTE: &[(&str, &str)] = &[
    ("Ember", "#f97316"),
    ("Crimson", "#ef4444"),
    ("Cyan", "#06b6d4"),
    ("Emerald", "#10b981"),
    ("Violet", "#8b5cf6"),
];

fn settings_input_style(
    p: UiPalette,
    accent: Color,
) -> impl Fn(&iced::Theme, text_input::Status) -> text_input::Style {
    move |_, status| text_input::Style {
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
    }
}

pub(super) fn subtle_btn_style(
    p: UiPalette,
    radius: f32,
) -> impl Fn(&iced::Theme, button::Status) -> button::Style {
    move |_, status| button::Style {
        background: Some(Background::Color(match status {
            button::Status::Hovered => p.card_hover,
            button::Status::Pressed => p.surface,
            _ => p.pill_bg,
        })),
        border: Border {
            color: p.border_strong,
            width: 1.0,
            radius: radius.into(),
        },
        ..button::Style::default()
    }
}

impl IxoApp {
    pub(super) fn view_settings_page(&self) -> Element<'_, Message> {
        let accent = self.ui_accent();
        let p = self.palette();

        let mut nav = column![text("Settings").size(20).color(p.text)]
            .spacing(4)
            .padding([24, 16])
            .width(Length::Fixed(218.0));
        nav = nav.push(Space::new().height(10));

        let is_searching = !self.settings_search.trim().is_empty();
        for &(cat, label) in CATEGORIES {
            let active = !is_searching && self.settings_category == cat;
            let btn = button(text(label).size(13).color(if active {
                p.text
            } else {
                p.text_muted
            }))
            .on_press(Message::SelectSettingsCategory(cat))
            .padding([9, 12])
            .width(Length::Fill)
            .style(move |_, status| button::Style {
                background: if active {
                    Some(Background::Color(p.card))
                } else if matches!(status, button::Status::Hovered) {
                    Some(Background::Color(p.hover_overlay))
                } else {
                    None
                },
                border: Border {
                    color: if active {
                        p.border_strong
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

        let nav_panel = container(nav)
            .height(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(p.chrome)),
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
                icon: p.text_muted,
                placeholder: p.text_muted,
                value: p.text,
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
                button(text("×").size(14).color(p.text_muted))
                    .on_press(Message::SettingsSearchChanged(String::new()))
                    .padding([1, 6])
                    .style(move |_, status| button::Style {
                        background: if matches!(status, button::Status::Hovered) {
                            Some(Background::Color(p.surface_hover))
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
                background: Some(Background::Color(p.surface)),
                border: Border {
                    color: if is_searching { accent } else { p.border },
                    width: 1.0,
                    radius: 999.0.into(),
                },
                ..container::Style::default()
            });

        let mut top_bar = row![search_bar].spacing(14).align_y(Alignment::Center);
        if let Some(ref toast) = self.settings_status_toast {
            let toast_lower = toast.to_ascii_lowercase();
            let is_err = toast_lower.starts_with("update error:")
                || toast_lower.starts_with("error")
                || toast_lower.starts_with("failed")
                || toast_lower.starts_with("could not")
                || toast_lower.starts_with("cannot")
                || toast_lower.starts_with("unable")
                || toast_lower.starts_with("invalid")
                || toast_lower.contains("failed:");
            let tone = if is_err {
                if p.is_light {
                    Color::from_rgb8(0xdc, 0x26, 0x26)
                } else {
                    Color::from_rgb8(0xf8, 0x71, 0x71)
                }
            } else {
                accent
            };
            let radius = if toast.len() > 60 { 12.0 } else { 999.0 };
            top_bar = top_bar.push(
                container(text(toast).size(12).color(tone))
                    .padding([6, 12])
                    .style(move |_| container::Style {
                        background: Some(Background::Color(Color::from_rgba(
                            tone.r, tone.g, tone.b, 0.14,
                        ))),
                        border: Border {
                            color: Color::from_rgba(tone.r, tone.g, tone.b, 0.45),
                            width: 1.0,
                            radius: radius.into(),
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
                SettingsCategory::AiAssistant => self.view_settings_ai(),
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

        let header_divider =
            container(Space::new().width(Length::Fill).height(Length::Fixed(1.0))).style(move |_| {
                container::Style {
                    background: Some(Background::Color(p.divider)),
                    ..container::Style::default()
                }
            });

        let sticky_header_inner = container(column![sticky_header, header_divider])
            .width(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(p.page_bg)),
                ..container::Style::default()
            });

        let sticky_header_overlay =
            row![sticky_header_inner, Space::new().width(Length::Fixed(12.0))]
                .width(Length::Fill);

        let scrollable_body = crate::ui::viewport::boost_scrollable(
            scrollable(
                container(body)
                    .padding(iced::Padding {
                        top: 88.0,
                        right: 36.0,
                        bottom: 28.0,
                        left: 36.0,
                    })
                    .max_width(820)
                    .width(Length::Fill),
            )
            .direction(Self::slim_scrollbar_dir())
            .style(Self::slim_scrollbar_style(p.is_light))
            .width(Length::Fill)
            .height(Length::Fill),
        );

        let right = container(stack![scrollable_body, sticky_header_overlay])
            .width(Length::Fill)
            .height(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(p.page_bg)),
                ..container::Style::default()
            });

        row![nav_panel, right]
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn settings_card<'a>(
        &self,
        title: &'a str,
        inner: Element<'a, Message>,
    ) -> Element<'a, Message> {
        let p = self.palette();
        let mut col = column![].spacing(12);
        if !title.is_empty() {
            col = col.push(text(title).size(14).color(p.text));
        }
        col = col.push(inner);

        container(col.padding(18))
            .width(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(p.surface)),
                border: Border {
                    color: p.border,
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
        let p = self.palette();
        let label_col: Element<'a, Message> = if sub.is_empty() {
            text(label).size(13).color(p.text).into()
        } else {
            column![
                text(label).size(13).color(p.text),
                text(sub).size(11.5).color(p.text_muted),
            ]
            .spacing(2)
            .into()
        };

        row![
            container(label_col).width(Length::Fill),
            toggler(val)
                .on_toggle(on_toggle)
                .size(20.0)
                .style(Self::themed_toggler_style(accent, p.is_light)),
        ]
        .spacing(14)
        .align_y(Alignment::Center)
        .into()
    }

    fn pill_btn<'a>(
        &self,
        label: impl Into<String>,
        active: bool,
        msg: Message,
    ) -> Element<'a, Message> {
        let accent = self.ui_accent();
        let p = self.palette();
        button(
            text(label.into())
                .size(12.5)
                .color(if active { Color::BLACK } else { p.text }),
        )
        .on_press(msg)
        .padding([7, 14])
        .style(move |t, status| {
            if active {
                Self::themed_accent_btn_style(accent, status, 8.0)
            } else {
                subtle_btn_style(p, 8.0)(t, status)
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
        &self,
        label: &'a str,
        value: String,
        dec_msg: Message,
        inc_msg: Message,
    ) -> Element<'a, Message> {
        let p = self.palette();
        let box_ctl = container(
            row![
                text(value).size(13).color(p.text),
                Space::new().width(12),
                button(text("−").size(13).color(p.text))
                    .on_press(dec_msg)
                    .padding([3, 9])
                    .style(subtle_btn_style(p, 6.0)),
                button(text("+").size(13).color(p.text))
                    .on_press(inc_msg)
                    .padding([3, 9])
                    .style(subtle_btn_style(p, 6.0)),
            ]
            .spacing(4)
            .align_y(Alignment::Center)
            .padding([5, 10]),
        )
        .style(move |_| container::Style {
            background: Some(Background::Color(p.input_bg)),
            border: Border {
                color: p.border,
                width: 1.0,
                radius: 8.0.into(),
            },
            ..container::Style::default()
        });

        row![
            text(label).size(13).color(p.text),
            Space::new().width(Length::Fill),
            box_ctl,
        ]
        .align_y(Alignment::Center)
        .into()
    }

    fn view_settings_search_results(&self) -> Element<'_, Message> {
        let p = self.palette();
        let q = self.settings_search.trim().to_lowercase();
        let mut results = column![text(format!("Search results for \"{}\"", self.settings_search.trim()))
            .size(18)
            .color(p.text)]
        .spacing(12);

        let sections: &[(&str, &str, SettingsCategory)] = &[
            (
                "Home & Startup — Updates, Default Browser, Import Bookmarks, Startup, Homepage, Wallpaper",
                "update updates auto updater version release upgrade check restart default browser import bookmarks migrate chrome chromium brave edge vivaldi firefox zen librewolf html restore session bookmarks toolbar homepage new tab wallpaper logo search bar shortcuts rows recent activity",
                SettingsCategory::HomeStartup,
            ),
            (
                "Search — Default Engine, URL Template, @keyword Shortcuts, Suggestions",
                "search engine google brave duckduckgo bing perplexity wikipedia keyword template address bar suggestions history bookmarks",
                SettingsCategory::Search,
            ),
            (
                "Privacy & Security — Adblocker Shield, Tracking Protection, Cookies, History, DoH, DRM",
                "adblock tracker standard strict dnt gpc https cookies site data cache domain exceptions shield history dns doh cloudflare quad9 drm widevine cdm protected media",
                SettingsCategory::PrivacySecurity,
            ),
            (
                "Passwords & Autofill — Vault, Exceptions, CSV Import/Export, Primary Password",
                "password autofill ask save exception csv import export primary vault lock generate strong password",
                SettingsCategory::PasswordsAutofill,
            ),
            (
                "Appearance — Theme, Accent Color, Density, Default Zoom, Minimum Font Size, Sidebar Tools",
                "theme light dark system website appearance accent color ember crimson cyan emerald violet density zoom font size sidebar tools ai assistant reminders",
                SettingsCategory::Appearance,
            ),
            (
                "Downloads — Save Folder, Save As Dialog, Clear on Exit, PDF Viewer",
                "downloads directory folder browse ask save clear exit pdf history",
                SettingsCategory::Downloads,
            ),
            (
                "Tabs & Browsing — Layout, Hover Preview, Split View, Hibernation, Containers",
                "horizontal vertical compact zen sidebar hover preview ctrl tab mru middle click mute hibernate memory eco performance low ram shared renderer site isolation process processes hardware acceleration smooth scrolling scroll speed trackpad sensitivity containers",
                SettingsCategory::TabsBrowsing,
            ),
            (
                "Shortcuts — Customizable Keybindings & Full Keyboard Reference",
                "keyboard shortcuts keybindings command palette ctrl+k ctrl+t ctrl+w ctrl+b f12 devtools responsive",
                SettingsCategory::Shortcuts,
            ),
            (
                "AI Assistant — BYOK Provider, Local Ollama, Vault API Key & Reminders Push",
                "ai assistant gemini ollama groq openrouter openai deepseek api key vault summarize tldr skills ntfy reminders",
                SettingsCategory::AiAssistant,
            ),
        ];

        let mut any = false;
        for &(title, keywords, cat) in sections {
            if title.to_lowercase().contains(&q) || keywords.contains(&q) {
                any = true;
                let jump = button(
                    row![
                        text(title).size(13.5).color(p.text),
                        Space::new().width(Length::Fill),
                        text("Open Section ->").size(12).color(self.ui_accent()),
                    ]
                    .align_y(Alignment::Center),
                )
                .on_press(Message::SelectSettingsCategory(cat))
                .padding([12, 16])
                .width(Length::Fill)
                .style(subtle_btn_style(p, 10.0));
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
                    SettingsCategory::AiAssistant => self.view_settings_ai(),
                };
                results = results.push(sec_view);
            }
        }

        if !any {
            results = results.push(
                container(text("No matching settings found.").size(13).color(p.text_muted))
                    .padding([16, 4]),
            );
        }

        results.into()
    }

    fn view_settings_home(&self) -> Element<'_, Message> {
        let accent = self.ui_accent();
        let p = self.palette();
        let wp = self.config.startpage.wallpaper.as_str();
        let nt = self.config.general.new_tab_url.as_str();
        let nt_mode = if nt == "about:blank" {
            "blank"
        } else if nt == self.config.general.homepage && nt != "ixo://start" {
            "homepage"
        } else {
            "ixo"
        };

        fn wp_card<'a>(
            p: UiPalette,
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
                        p.text
                    } else {
                        p.text_muted
                    }))
                    .on_press(msg)
                    .padding([2, 0])
                    .width(Length::Fill)
                    .style(|_, _| button::Style::default()),
                    button(text("×").size(13).color(Color::from_rgb8(0xf8, 0x71, 0x71)))
                        .on_press(Message::SettingRemoveCustomWallpaper(del_path))
                        .padding([1, 6])
                        .style(move |_, status| button::Style {
                            background: if matches!(status, button::Status::Hovered) {
                                Some(Background::Color(Color::from_rgba(0.937, 0.267, 0.267, 0.16)))
                            } else {
                                Some(Background::Color(p.pill_bg))
                            },
                            border: Border {
                                color: p.border_strong,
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
                            p.text
                        } else {
                            p.text_muted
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
                        p.card
                    })),
                    border: Border {
                        color: if active { accent } else { p.border },
                        width: if active { 1.6 } else { 1.0 },
                        radius: 10.0.into(),
                    },
                    ..container::Style::default()
                })
                .into()
        }

        let mut wp_cards: Vec<Element<'_, Message>> = vec![
            wp_card(
                p,
                accent,
                "Ixo Ember".to_string(),
                wp == "bg2" || wp == "wallpaper2" || wp == "default" || wp.is_empty(),
                if let Some(ref h) = self.wp_preview_bg2 {
                    image(h.clone())
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .content_fit(ContentFit::Cover)
                        .into()
                } else {
                    Space::new().width(Length::Fill).height(Length::Fill).into()
                },
                Message::SettingWallpaper("bg2".to_string()),
                None,
            ),
            wp_card(
                p,
                accent,
                "Ixo Crimson".to_string(),
                wp == "bg1" || wp == "wallpaper1",
                if let Some(ref h) = self.wp_preview_bg1 {
                    image(h.clone())
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .content_fit(ContentFit::Cover)
                        .into()
                } else {
                    Space::new().width(Length::Fill).height(Length::Fill).into()
                },
                Message::SettingWallpaper("bg1".to_string()),
                None,
            ),
            wp_card(
                p,
                accent,
                "Obsidian / Theme".to_string(),
                wp == "obsidian" || wp == "none" || wp == "dark",
                container(Space::new().width(Length::Fill).height(Length::Fill))
                    .style(move |_| container::Style {
                        background: Some(Background::Color(p.page_bg)),
                        ..container::Style::default()
                    })
                    .into(),
                Message::SettingWallpaper("obsidian".to_string()),
                None,
            ),
            wp_card(
                p,
                accent,
                "Pure Black".to_string(),
                wp == "pure_black",
                container(Space::new().width(Length::Fill).height(Length::Fill))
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
                container(text("Missing image").size(10.5).color(p.text_muted))
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .center_x(Length::Fill)
                    .center_y(Length::Fill)
                    .style(move |_| container::Style {
                        background: Some(Background::Color(p.input_bg)),
                        ..container::Style::default()
                    })
                    .into()
            };
            wp_cards.push(wp_card(
                p,
                accent,
                short_label,
                wp == cpath.as_str(),
                thumb,
                Message::SettingWallpaper(cpath.clone()),
                Some(cpath.clone()),
            ));
        }

        let add_wp_card = wp_card(
            p,
            accent,
            "Choose Image…".to_string(),
            false,
            container(
                column![
                    image(self.icons.plus_muted.clone()).width(18).height(18),
                    text("Add Wallpaper").size(10.5).color(p.text_muted),
                ]
                .spacing(5)
                .align_x(Alignment::Center),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(p.input_bg)),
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
                r = r.push(Space::new().width(Length::FillPortion(1)));
            }
            wallpaper_grid = wallpaper_grid.push(r);
        }

        let rows_val = self.config.startpage.shortcut_rows;

        let update_card = self.view_settings_updates_card(p, accent);
        let import_card = self.view_settings_import_card(p, accent);

        let default_browser_row: Element<'_, Message> = if self.settings_is_default_browser {
            row![
                image(Self::mascot_owl_handle())
                    .width(Length::Fixed(38.0))
                    .height(Length::Fixed(38.0))
                    .content_fit(ContentFit::Contain),
                text("Ixo is your default browser. Good choice.")
                    .size(13.5)
                    .color(p.text),
            ]
            .spacing(14)
            .align_y(Alignment::Center)
            .into()
        } else {
            row![
                text("Ixo is not currently your default browser.")
                    .size(13)
                    .color(p.text),
                Space::new().width(Length::Fill),
                self.primary_btn("Make Default", Message::SettingMakeDefaultBrowser),
            ]
            .align_y(Alignment::Center)
            .into()
        };

        column![
            text("Home & Startup").size(22).color(p.text),
            update_card,
            self.settings_card(
                "Default Browser",
                container(default_browser_row)
                    .width(Length::Fill)
                    .padding([10, 14])
                    .style(move |_| container::Style {
                        background: Some(Background::Color(p.card)),
                        border: Border {
                            color: p.border,
                            width: 1.0,
                            radius: 8.0.into(),
                        },
                        ..container::Style::default()
                    })
                    .into(),
            ),
            import_card,
            self.settings_card(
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
            self.settings_card(
                "Homepage & New Tabs",
                column![
                    text("Homepage URL").size(12).color(p.text_muted),
                    row![
                        text_input("ixo://start", &self.settings_homepage_input)
                            .on_input(Message::SettingHomepageChanged)
                            .on_submit(Message::SettingSaveHomepage)
                            .padding([8, 12])
                            .size(13)
                            .width(Length::Fill)
                            .style(settings_input_style(p, accent)),
                        self.primary_btn("Save", Message::SettingSaveHomepage),
                        button(text("Restore Defaults").size(12.5).color(p.text))
                            .on_press(Message::SettingResetHomepage)
                            .padding([8, 14])
                            .style(subtle_btn_style(p, 8.0)),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                    text("New tabs open with").size(12).color(p.text_muted),
                    row![
                        self.pill_btn(
                            "Ixo Home",
                            nt_mode == "ixo",
                            Message::SettingNewTabUrlMode("ixo".to_string()),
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
            self.settings_card(
                "Ixo Home Content",
                column![
                    text("Wallpaper Grid").size(12).color(p.text_muted),
                    wallpaper_grid,
                    self.toggle_row(
                        "Ixo logo",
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
                        text("Shortcut rows").size(13).color(p.text),
                        Space::new().width(Length::Fill),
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
                        checkbox(self.config.startpage.recent_visited).label("Visited pages")
                            .on_toggle(Message::SettingRecentVisited)
                            .size(16)
                            .style(Self::themed_checkbox_style(accent, p.is_light)),
                        checkbox(self.config.startpage.recent_bookmarks).label("Bookmarks")
                            .on_toggle(Message::SettingRecentBookmarks)
                            .size(16)
                            .style(Self::themed_checkbox_style(accent, p.is_light)),
                        checkbox(self.config.startpage.recent_download).label("Most recent download")
                            .on_toggle(Message::SettingRecentDownload)
                            .size(16)
                            .style(Self::themed_checkbox_style(accent, p.is_light)),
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

    fn view_settings_import_card(&self, p: UiPalette, accent: Color) -> Element<'_, Message> {
        let mut body = column![
            text("Bring your bookmarks from another browser or an HTML export file. Duplicates are skipped automatically.")
                .size(12.5)
                .color(p.text_muted),
        ]
        .spacing(10);

        if self.detected_browsers.is_empty() {
            body = body.push(
                text("No other browser profiles detected automatically.")
                    .size(12.5)
                    .color(p.text_muted),
            );
        } else {
            let mut grid = column![].spacing(8);
            for chunk in self.detected_browsers.chunks(2) {
                let mut r = row![].spacing(8);
                for (offset, browser) in chunk.iter().enumerate() {
                    // Find index in self.detected_browsers
                    let idx = self
                        .detected_browsers
                        .iter()
                        .position(|b| b.bookmarks_path == browser.bookmarks_path)
                        .unwrap_or(offset);
                    let kind_tag = match browser.kind {
                        crate::browser::import::BrowserKind::Chromium => "Chromium",
                        crate::browser::import::BrowserKind::Firefox => "Firefox",
                    };
                    let btn = button(
                        row![
                            column![
                                text(format!("Import from {}", browser.display_name))
                                    .size(12.5)
                                    .color(p.text),
                                text(kind_tag).size(11).color(p.text_muted),
                            ]
                            .spacing(2),
                            Space::new().width(Length::Fill),
                            text("Import").size(12).color(accent),
                        ]
                        .align_y(Alignment::Center),
                    )
                    .on_press(Message::ImportBookmarksFromBrowser(idx))
                    .padding([9, 12])
                    .width(Length::FillPortion(1))
                    .style(subtle_btn_style(p, 8.0));
                    r = r.push(btn);
                }
                if chunk.len() == 1 {
                    r = r.push(Space::new().width(Length::FillPortion(1)));
                }
                grid = grid.push(r);
            }
            body = body.push(grid);
        }

        let actions = row![
            button(text("Import HTML File...").size(12.5).color(p.text))
                .on_press(Message::ImportBookmarksHtml)
                .padding([8, 14])
                .style(subtle_btn_style(p, 8.0)),
            button(text("Rescan Browsers").size(12.5).color(p.text_muted))
                .on_press(Message::RefreshDetectedBrowsers)
                .padding([8, 12])
                .style(subtle_btn_style(p, 8.0)),
        ]
        .spacing(8)
        .align_y(Alignment::Center);
        body = body.push(actions);

        if let Some((is_err, ref msg)) = self.import_result_banner {
            let banner_color = if is_err {
                Color::from_rgb8(0xef, 0x44, 0x44)
            } else {
                Color::from_rgb8(0x22, 0xc5, 0x5e)
            };
            let banner = container(text(msg.as_str()).size(12.5).color(banner_color))
                .width(Length::Fill)
                .padding([9, 12])
                .style(move |_| container::Style {
                    background: Some(Background::Color(Color {
                        a: 0.12,
                        ..banner_color
                    })),
                    border: Border {
                        color: Color {
                            a: 0.35,
                            ..banner_color
                        },
                        width: 1.0,
                        radius: 8.0.into(),
                    },
                    ..container::Style::default()
                });
            body = body.push(banner);
        }

        self.settings_card("Import Bookmarks", body.into())
    }

    fn view_settings_updates_card(&self, p: UiPalette, accent: Color) -> Element<'_, Message> {
        use crate::browser::updater::{UpdateStatus, CURRENT_VERSION};

        let (status_title, status_sub, status_color, primary_action, show_notes) =
            match &self.update_status {
                UpdateStatus::Idle => (
                    format!("Ixo Browser v{CURRENT_VERSION}"),
                    "Checks official GitHub Releases with mandatory SHA-256 verification."
                        .to_string(),
                    p.text_muted,
                    Some(("Check for Updates".to_string(), Message::UpdaterCheckNow, false)),
                    false,
                ),
                UpdateStatus::Checking => (
                    format!("Ixo Browser v{CURRENT_VERSION}"),
                    "Checking GitHub Releases for updates...".to_string(),
                    accent,
                    None,
                    false,
                ),
                UpdateStatus::UpToDate { checked_at } => (
                    format!("Ixo v{CURRENT_VERSION} is up to date"),
                    format!("Last checked at {checked_at} via official GitHub Releases."),
                    Color::from_rgb8(0x22, 0xc5, 0x5e),
                    Some(("Check Again".to_string(), Message::UpdaterCheckNow, false)),
                    false,
                ),
                UpdateStatus::Available(info) => match info.install_kind.manual_update_hint() {
                    // A package manager owns this install: say how to update, offer no download.
                    Some(hint) => (
                        format!("Update available: Ixo v{}", info.version),
                        format!("{hint}."),
                        accent,
                        None,
                        true,
                    ),
                    None => (
                        format!("Update available: Ixo v{}", info.version),
                        match &info.delta {
                            Some(d) => format!(
                                "Small update ({}): only Ixo's own files change — SHA-256 verified before install.",
                                crate::storage::format_bytes(d.pack.size)
                            ),
                            None => format!(
                                "{} ({}) — SHA-256 verified before install.",
                                info.asset.name,
                                crate::storage::format_bytes(info.asset.size)
                            ),
                        },
                        accent,
                        Some((
                            format!("Download v{}", info.version),
                            Message::UpdaterDownloadNow,
                            true,
                        )),
                        true,
                    ),
                },
                UpdateStatus::Downloading {
                    info,
                    downloaded,
                    total,
                } => {
                    let progress = if *total > 0 {
                        let pct = ((*downloaded as f64 / *total as f64) * 100.0).min(100.0);
                        format!(
                            "Downloading v{} — {:.0}% ({} / {})",
                            info.version,
                            pct,
                            crate::storage::format_bytes(*downloaded),
                            crate::storage::format_bytes(*total)
                        )
                    } else {
                        format!(
                            "Downloading v{} — {}",
                            info.version,
                            crate::storage::format_bytes(*downloaded)
                        )
                    };
                    (
                        format!("Updating to Ixo v{}...", info.version),
                        progress,
                        accent,
                        None,
                        true,
                    )
                }
                UpdateStatus::Verifying { version } => (
                    format!("Verifying Ixo v{version}..."),
                    "Checking cryptographic SHA-256 checksum before staging.".to_string(),
                    accent,
                    None,
                    false,
                ),
                UpdateStatus::Ready(pending) => (
                    format!("Ixo v{} is ready to install", pending.version),
                    format!(
                        "Verified via SHA-256 ({}). Click Restart to apply and keep all your tabs & data.",
                        pending.install_kind.label()
                    ),
                    accent,
                    Some((
                        format!("Restart to Update (v{})", pending.version),
                        Message::UpdaterApplyNow,
                        true,
                    )),
                    true,
                ),
                UpdateStatus::Applying { version } => (
                    format!("Applying Ixo v{version}..."),
                    "Closing browser cleanly to install update and relaunch.".to_string(),
                    accent,
                    None,
                    false,
                ),
                UpdateStatus::Error(err) => (
                    format!("Ixo Browser v{CURRENT_VERSION} — Update Check Failed"),
                    err.clone(),
                    Color::from_rgb8(0xf8, 0x71, 0x71),
                    Some(("Retry".to_string(), Message::UpdaterCheckNow, false)),
                    false,
                ),
            };

        let mut actions_row = row![
            button(text("What's New").size(12).color(p.text_muted))
                .on_press(Message::OpenInternalPage("ixo://whats-new".to_string()))
                .padding([7, 12])
                .style(subtle_btn_style(p, 8.0)),
        ]
        .spacing(8)
        .align_y(Alignment::Center);
        if show_notes {
            actions_row = actions_row.push(
                button(text("Release Notes").size(12).color(p.text_muted))
                    .on_press(Message::UpdaterOpenReleaseNotes)
                    .padding([7, 12])
                    .style(subtle_btn_style(p, 8.0)),
            );
        }
        if let Some((lbl, msg, is_primary)) = primary_action {
            if is_primary {
                actions_row = actions_row.push(
                    button(text(lbl).size(12.5).color(Color::BLACK))
                        .on_press(msg)
                        .padding([8, 16])
                        .style(move |_, status| Self::themed_accent_btn_style(accent, status, 8.0)),
                );
            } else {
                actions_row = actions_row.push(
                    button(text(lbl).size(12.5).color(p.text))
                        .on_press(msg)
                        .padding([7, 14])
                        .style(subtle_btn_style(p, 8.0)),
                );
            }
        }

        let mascot_badge = image(Self::mascot_owl_handle())
            .width(Length::Fixed(40.0))
            .height(Length::Fixed(40.0))
            .content_fit(ContentFit::Contain);

        let status_banner = container(
            row![
                mascot_badge,
                column![
                    text(status_title).size(13.5).color(p.text),
                    text(status_sub).size(11.5).color(status_color),
                ]
                .spacing(3)
                .width(Length::Fill),
                actions_row,
            ]
            .spacing(12)
            .align_y(Alignment::Center),
        )
        .padding([12, 14])
        .style(move |_| container::Style {
            background: Some(Background::Color(p.card)),
            border: Border {
                color: p.border,
                width: 1.0,
                radius: 8.0.into(),
            },
            ..container::Style::default()
        });

        self.settings_card(
            "Ixo Updates",
            column![
                status_banner,
                self.toggle_row(
                    "Automatically check for updates",
                    "Checks GitHub Releases at startup and silently every 15 minutes (0 MB idle RAM)",
                    self.config.general.auto_check_updates,
                    Message::SettingAutoCheckUpdates,
                ),
                self.toggle_row(
                    "Download updates automatically in the background",
                    "Streams & SHA-256 verifies new versions silently so you only click Restart to Update",
                    self.config.general.auto_download_updates,
                    Message::SettingAutoDownloadUpdates,
                ),
            ]
            .spacing(12)
            .into(),
        )
    }

    fn view_settings_search(&self) -> Element<'_, Message> {
        let accent = self.ui_accent();
        let p = self.palette();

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
                                    .color(if active { Color::BLACK } else { p.text }),
                            ]
                            .spacing(7)
                            .align_y(Alignment::Center),
                        )
                        .center_x(Length::Fill),
                    )
                    .on_press(Message::SelectSearchEngine(tmpl))
                    .padding([8, 10])
                    .width(Length::FillPortion(1))
                    .style(move |t, status| {
                        if active {
                            Self::themed_accent_btn_style(accent, status, 8.0)
                        } else {
                            subtle_btn_style(p, 8.0)(t, status)
                        }
                    }),
                );
            }
            for _ in chunk.len()..4 {
                r = r.push(Space::new().width(Length::FillPortion(1)));
            }
            grid = grid.push(r);
        }

        let mut kw_rows = column![].spacing(6);
        for (idx, eng) in self.config.search.engines.iter().enumerate() {
            let row_item = container(
                row![
                    checkbox(eng.enabled)
                        .on_toggle(move |_| Message::SettingToggleSearchEngineEnabled(idx))
                        .size(16)
                        .style(Self::themed_checkbox_style(accent, p.is_light)),
                    self.engine_visual(&eng.url_template, 16.0),
                    text(eng.name.clone()).size(13).color(p.text),
                    Space::new().width(Length::Fill),
                    container(text(eng.keyword.clone()).size(11.5).color(p.text_muted))
                        .padding([4, 8])
                        .style(move |_| container::Style {
                            background: Some(Background::Color(p.pill_bg)),
                            border: Border {
                                color: p.border_strong,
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
            .style(move |_| container::Style {
                background: Some(Background::Color(p.card)),
                border: Border {
                    color: p.border,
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
                .style(settings_input_style(p, accent)),
            text_input("@gh", &self.settings_new_eng_kw)
                .on_input(Message::SettingNewEngKwChanged)
                .padding([8, 10])
                .size(12.5)
                .width(Length::FillPortion(1))
                .style(settings_input_style(p, accent)),
            text_input("https://github.com/search?q={}", &self.settings_new_eng_url)
                .on_input(Message::SettingNewEngUrlChanged)
                .on_submit(Message::SettingAddSearchEngine)
                .padding([8, 10])
                .size(12.5)
                .width(Length::FillPortion(3))
                .style(settings_input_style(p, accent)),
            self.primary_btn("+ Add", Message::SettingAddSearchEngine),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        column![
            text("Search").size(22).color(p.text),
            self.settings_card(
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
                            .style(settings_input_style(p, accent)),
                        button(text("Apply URL Template").size(12.5).color(p.text))
                            .on_press(Message::SettingApplySearchTmpl)
                            .padding([8, 14])
                            .style(subtle_btn_style(p, 8.0)),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                ]
                .spacing(12)
                .into(),
            ),
            self.settings_card(
                "Search Shortcuts (@keyword)",
                column![
                    text("Type e.g. \"@google rust\" or \"@wiki linux\" in the address bar to search directly.")
                        .size(12)
                        .color(p.text_muted),
                    kw_rows,
                    add_eng_row,
                ]
                .spacing(10)
                .into(),
            ),
            self.settings_card(
                "Address Bar Suggestions",
                column![
                    text("Choose which local suggestions appear while typing in the URL bar:")
                        .size(12)
                        .color(p.text_muted),
                    checkbox(self.config.search.suggest_history).label("Browsing history")
                        .on_toggle(Message::SettingSuggestHistory)
                        .size(16)
                        .style(Self::themed_checkbox_style(accent, p.is_light)),
                    checkbox(self.config.search.suggest_bookmarks).label("Bookmarks")
                        .on_toggle(Message::SettingSuggestBookmarks)
                        .size(16)
                        .style(Self::themed_checkbox_style(accent, p.is_light)),
                    checkbox(self.config.search.suggest_open_tabs).label("Open tabs (switch directly)")
                        .on_toggle(Message::SettingSuggestTabs)
                        .size(16)
                        .style(Self::themed_checkbox_style(accent, p.is_light)),
                    checkbox(self.config.search.suggest_shortcuts).label("Startpage shortcuts")
                        .on_toggle(Message::SettingSuggestShortcuts)
                        .size(16)
                        .style(Self::themed_checkbox_style(accent, p.is_light)),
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
        let p = self.palette();
        let tp = self.config.privacy.tracking_protection.as_str();
        let doh = self.config.privacy.doh_mode.as_str();
        let hist_mode = self.config.privacy.history_mode.as_str();
        let exceptions = self.site_prefs.shield_disabled_hosts();

        let tp_card = |id: &'static str, title: &'static str, desc: &'static str| {
            let active = tp == id;
            button(
                column![
                    text(title).size(13).color(p.text),
                    text(desc).size(11).color(p.text_muted),
                ]
                .spacing(4),
            )
            .on_press(Message::SettingTracking(id.to_string()))
            .padding(12)
            .width(Length::FillPortion(1))
            .height(Length::Fixed(76.0))
            .style(move |_, status| button::Style {
                background: Some(Background::Color(if active {
                    Color::from_rgba(accent.r, accent.g, accent.b, 0.14)
                } else if matches!(status, button::Status::Hovered) {
                    p.card_hover
                } else {
                    p.card
                })),
                border: Border {
                    color: if active { accent } else { p.border },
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
            .color(p.text_muted),
            row![
                button(text("Clear Data…").size(12.5).color(p.text))
                    .on_press(Message::SettingClearCache)
                    .padding([7, 14])
                    .style(subtle_btn_style(p, 8.0)),
                button(text("Clear Cookies").size(12.5).color(p.text))
                    .on_press(Message::SettingClearCookies)
                    .padding([7, 14])
                    .style(subtle_btn_style(p, 8.0)),
            ]
            .spacing(8),
            row![
                text_input("Specific domain (e.g. github.com)", &self.settings_clear_domain_input)
                    .on_input(Message::SettingClearDomainChanged)
                    .on_submit(Message::SettingClearSiteDataDomain)
                    .padding([8, 12])
                    .size(12.5)
                    .width(Length::Fill)
                    .style(settings_input_style(p, accent)),
                button(text("Clear Site Data").size(12.5).color(p.text))
                    .on_press(Message::SettingClearSiteDataDomain)
                    .padding([8, 14])
                    .style(subtle_btn_style(p, 8.0)),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            self.toggle_row(
                "Delete cookies and site data when Ixo is closed",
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
                .color(p.text),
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
                    text("No sites have Ixo Shield disabled.")
                        .size(12)
                        .color(p.text_muted),
                );
            } else {
                for host in exceptions {
                    let h_reenable = host.clone();
                    cookies_col = cookies_col.push(
                        row![
                            text(host).size(12.5).color(p.text),
                            Space::new().width(Length::Fill),
                            button(text("Re-enable Shield").size(11.5).color(accent))
                                .on_press(Message::SettingReenableShieldHost(h_reenable))
                                .padding([4, 10])
                                .style(subtle_btn_style(p, 6.0)),
                        ]
                        .align_y(Alignment::Center),
                    );
                }
            }
        }

        column![
            text("Privacy & Security").size(22).color(p.text),
            self.settings_card(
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
                        "Warn me about dangerous sites",
                        "Checks pages against public phishing and malware lists on this device; nothing is sent anywhere",
                        self.config.privacy.threat_protection,
                        Message::SettingThreatProtection,
                    ),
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
            self.settings_card("Cookies and Site Data", cookies_col.into()),
            self.settings_card(
                "History",
                column![
                    radio(
                        "Remember browsing history and session tabs",
                        "remember",
                        Some(hist_mode),
                        |m| Message::SettingHistoryMode(m.to_string()),
                    )
                    .size(16)
                    .style(Self::themed_radio_style(accent, p.is_light)),
                    radio(
                        "Never remember history (skip saving history & session)",
                        "never",
                        Some(hist_mode),
                        |m| Message::SettingHistoryMode(m.to_string()),
                    )
                    .size(16)
                    .style(Self::themed_radio_style(accent, p.is_light)),
                ]
                .spacing(10)
                .into(),
            ),
            self.settings_card(
                "DNS over HTTPS (DoH)",
                column![
                    text("Encrypts DNS lookups inside Chromium (applied live & persisted).")
                        .size(12)
                        .color(p.text_muted),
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
                            .style(settings_input_style(p, accent)),
                        button(text("Apply").size(12.5).color(p.text))
                            .on_press(Message::SettingApplyDohCustom)
                            .padding([8, 14])
                            .style(subtle_btn_style(p, 8.0)),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                ]
                .spacing(10)
                .into(),
            ),
            self.settings_card(
                "Download Protection",
                column![
                    self.toggle_row(
                        "Check downloaded files for malware",
                        "Warns you when a finished download is dangerous, such as a virus sent over WhatsApp",
                        self.config.privacy.scan_downloads,
                        Message::SettingScanDownloads,
                    ),
                    text("Every finished download is checked on this computer: for programs disguised as photos or documents (like foto.jpg.apk), and with the antivirus already installed (Microsoft Defender on Windows, ClamAV on Linux if you have it, Gatekeeper on macOS). Nothing is sent anywhere. Optional: add your own VirusTotal API key to also ask its ~70 antivirus engines; then only the file's fingerprint (SHA-256) is sent, never the file. Free keys from virustotal.com allow 4 checks a minute and 500 a day.")
                        .size(12)
                        .color(p.text_muted),
                    row![
                        text_input("Paste your VirusTotal API key", &self.settings_vt_key_input)
                            .on_input(Message::SettingVtKeyChanged)
                            .on_submit(Message::SettingSaveVtKey)
                            .secure(true)
                            .padding([8, 12])
                            .size(12.5)
                            .width(Length::Fill)
                            .style(settings_input_style(p, accent)),
                        button(text("Save").size(12.5).color(p.text))
                            .on_press(Message::SettingSaveVtKey)
                            .padding([8, 14])
                            .style(subtle_btn_style(p, 8.0)),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                ]
                .spacing(10)
                .into(),
            ),
            self.settings_card(
                "Protected Media (DRM / Widevine)",
                self.view_settings_drm_card(p, accent),
            ),
        ]
        .spacing(14)
        .into()
    }

    fn view_settings_drm_card(&self, p: UiPalette, accent: Color) -> Element<'_, Message> {
        use crate::engine::widevine::WidevineStatus;

        if matches!(
            self.settings_widevine_status,
            WidevineStatus::UnsupportedPlatform
        ) {
            return column![
                text("Standard H.264, AAC, and HEVC video playback is built in.")
                    .size(12.5)
                    .color(p.text),
                text(self.settings_widevine_status.summary_text())
                    .size(12)
                    .color(p.text_muted),
            ]
            .spacing(6)
            .into();
        }

        let status_color = match &self.settings_widevine_status {
            WidevineStatus::Ready {
                loaded_in_session: true,
                ..
            } => accent,
            _ => p.text_muted,
        };

        let mut col = column![
            self.toggle_row(
                "Play DRM-protected content (Widevine CDM)",
                "Loads Chromium's Widevine CDM on Linux for encrypted streaming media",
                self.config.privacy.enable_drm,
                Message::SettingEnableDrm,
            ),
            text(if self.settings_widevine_busy {
                "Setting up Widevine CDM…".to_string()
            } else {
                format!("Status: {}", self.settings_widevine_status.summary_text())
            })
            .size(12)
            .color(status_color),
        ]
        .spacing(10);

        if !self.settings_widevine_busy {
            let actions = match &self.settings_widevine_status {
                WidevineStatus::Ready { .. } => row![
                    button(text("Update Widevine CDM").size(12.5).color(p.text))
                        .on_press(Message::SettingInstallWidevine(true))
                        .padding([7, 14])
                        .style(subtle_btn_style(p, 8.0)),
                ]
                .spacing(8),
                WidevineStatus::NotInstalled => row![
                    button(text("Install Widevine CDM").size(12.5).color(Color::WHITE))
                        .on_press(Message::SettingInstallWidevine(false))
                        .padding([7, 14])
                        .style(move |_, status| button::Style {
                            background: Some(Background::Color(if matches!(
                                status,
                                button::Status::Hovered
                            ) {
                                Color::from_rgba(accent.r, accent.g, accent.b, 0.88)
                            } else {
                                accent
                            })),
                            border: Border {
                                color: Color::TRANSPARENT,
                                width: 0.0,
                                radius: 8.0.into(),
                            },
                            ..button::Style::default()
                        }),
                ]
                .spacing(8),
                WidevineStatus::Disabled | WidevineStatus::UnsupportedPlatform => row![],
            };
            col = col.push(actions);
        }

        col.into()
    }

    fn view_settings_passwords(&self) -> Element<'_, Message> {
        let accent = self.ui_accent();
        let p = self.palette();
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
                .color(p.text),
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
                        .style(settings_input_style(p, accent)),
                    button(text("Add Exception").size(12.5).color(p.text))
                        .on_press(Message::SettingAddPwException)
                        .padding([8, 14])
                        .style(subtle_btn_style(p, 8.0)),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            );
            for origin in &self.config.privacy.never_save_origins {
                let o_rem = origin.clone();
                pw_card = pw_card.push(
                    row![
                        text(origin.clone()).size(12.5).color(p.text),
                        Space::new().width(Length::Fill),
                        button(text("Remove").size(11.5).color(Color::from_rgb8(0xf8, 0x71, 0x71)))
                            .on_press(Message::SettingRemovePwException(o_rem))
                            .padding([4, 8])
                            .style(subtle_btn_style(p, 6.0)),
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
                button(text("Export CSV").size(12.5).color(p.text))
                    .on_press(Message::ExportPasswordsCsv)
                    .padding([8, 14])
                    .style(subtle_btn_style(p, 8.0)),
                button(text("Import CSV").size(12.5).color(p.text))
                    .on_press(Message::ImportPasswordsCsv)
                    .padding([8, 14])
                    .style(subtle_btn_style(p, 8.0)),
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
                .color(p.text_muted),
                Space::new().width(Length::Fill),
                button(text("Set Primary Password…").size(12.5).color(p.text))
                    .on_press(Message::SettingTogglePwLock)
                    .padding([7, 14])
                    .style(subtle_btn_style(p, 8.0)),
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
                    .style(settings_input_style(p, accent)),
                self.primary_btn("Save Lock", Message::SettingSavePrimaryPw),
            ]
            .spacing(8)
            .align_y(Alignment::Center);
            if has_primary {
                lock_row = lock_row.push(
                    button(text("Remove Lock").size(12.5).color(Color::from_rgb8(0xf8, 0x71, 0x71)))
                        .on_press(Message::SettingClearPrimaryPw)
                        .padding([8, 12])
                        .style(subtle_btn_style(p, 8.0)),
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
                        p.text_muted
                    } else {
                        p.text
                    }),
                )
                .padding([9, 12])
                .width(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(p.input_bg)),
                    border: Border {
                        color: p.border,
                        width: 1.0,
                        radius: 8.0.into(),
                    },
                    ..container::Style::default()
                }),
                button(text("Generate & Copy").size(12.5).color(p.text))
                    .on_press(Message::SettingGenerateStrongPw)
                    .padding([8, 14])
                    .style(subtle_btn_style(p, 8.0)),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        );

        column![
            text("Passwords & Autofill").size(22).color(p.text),
            self.settings_card("Passwords", pw_card.into()),
            self.settings_card("Additional Protections", prot_col.into()),
        ]
        .spacing(14)
        .into()
    }

    fn view_settings_appearance(&self) -> Element<'_, Message> {
        let accent = self.ui_accent();
        let p = self.palette();
        let scheme = self.config.appearance.website_color_scheme.as_str();
        let cur_accent_hex = self
            .tabs
            .active_workspace()
            .map(|w| w.color_hex.as_str())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(self.config.appearance.accent_color.as_str());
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
                                container(Space::new().width(Length::Fixed(4.0)).height(Length::Fixed(4.0)))
                                    .style(move |_| container::Style {
                                        background: Some(Background::Color(accent)),
                                        border: Border {
                                            radius: 99.0.into(),
                                            ..Border::default()
                                        },
                                        ..container::Style::default()
                                    }),
                                container(Space::new().width(Length::Fill).height(Length::Fixed(5.0))).style(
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
                                        container(Space::new().width(Length::Fixed(34.0)).height(Length::Fixed(4.0)))
                                            .style(move |_| container::Style {
                                                background: Some(Background::Color(accent)),
                                                border: Border {
                                                    radius: 2.0.into(),
                                                    ..Border::default()
                                                },
                                                ..container::Style::default()
                                            }),
                                        container(Space::new().width(Length::Fill).height(Length::Fixed(3.0)))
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
                                container(Space::new().width(Length::Fixed(46.0)).height(Length::Fixed(3.0))).style(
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
                    container(Space::new().width(Length::Fixed(1.0)).height(Length::Fill)).style(move |_| {
                        container::Style {
                            background: Some(Background::Color(p.border_strong)),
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
                        .style(move |_| container::Style {
                            border: Border {
                                color: p.border_strong,
                                width: 1.0,
                                radius: 7.0.into(),
                            },
                            ..container::Style::default()
                        }),
                    text(label).size(12).color(if active { p.text } else { p.text_muted }),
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
                    p.card_hover
                } else {
                    p.card
                })),
                border: Border {
                    color: if active { accent } else { p.border },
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
                        container(Space::new().width(Length::Fixed(10.0)).height(Length::Fixed(10.0))).style(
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
                            .color(if active { Color::BLACK } else { p.text }),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .on_press(Message::SettingAccentColor(hex.to_string()))
                .padding([7, 14])
                .style(move |t, status| {
                    if active {
                        Self::themed_accent_btn_style(accent, status, 8.0)
                    } else {
                        subtle_btn_style(p, 8.0)(t, status)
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
            text("Appearance").size(22).color(p.text),
            self.settings_card(
                "Website Appearance",
                column![
                    row![
                        scheme_card("system", "System"),
                        scheme_card("light", "Light"),
                        scheme_card("dark", "Dark"),
                    ]
                    .spacing(12),
                    text("Browser Accent Color").size(12).color(p.text_muted),
                    accent_row,
                ]
                .spacing(12)
                .into(),
            ),
            self.settings_card(
                "Window Density, Zoom & Fonts",
                column![
                    row![
                        self.pill_btn("Compact", density == "compact", Message::SettingDensity("compact".into())),
                        self.pill_btn("Standard", density == "standard", Message::SettingDensity("standard".into())),
                        self.pill_btn("Touch", density == "touch", Message::SettingDensity("touch".into())),
                    ]
                    .spacing(8),
                    text("Default Page Zoom").size(12).color(p.text_muted),
                    zoom_row,
                    self.stepper_row(
                        "Minimum Web Font Size (px)",
                        format!("{}", mf),
                        Message::SettingMinFontSize(mf - 1),
                        Message::SettingMinFontSize(mf + 1),
                    ),
                ]
                .spacing(12)
                .into(),
            ),
            self.settings_card(
                "Sidebar & Topbar Tools",
                column![
                    self.toggle_row(
                        "Compact Tools popup in sidebar",
                        "Group Bookmarks, History, Passwords, Downloads, and Scratchpad into one Tools button to keep the sidebar clean",
                        self.config.sidebar.compact_tools_menu,
                        Message::SettingSidebarCompactTools,
                    ),
                    self.toggle_row(
                        "Move AI, Reminders & Scratchpad to topbar",
                        "Place frequently used utility icons in the topbar right area instead of the sidebar footer",
                        self.config.sidebar.utilities_in_topbar,
                        Message::SettingSidebarUtilitiesInTopbar,
                    ),
                    self.toggle_row(
                        "Show AI Assistant",
                        "Show the Sparkles AI assistant button",
                        self.config.sidebar.show_ai,
                        Message::SettingShowAi,
                    ),
                    self.toggle_row(
                        "Show Reminders",
                        "Show the Bell reminders button",
                        self.config.sidebar.show_reminders,
                        Message::SettingShowReminders,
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
        let p = self.palette();
        let dir = effective_downloads_dir().to_string_lossy().to_string();
        let dir_for_open = dir.clone();

        column![
            text("Downloads").size(22).color(p.text),
            self.settings_card(
                "Save Files To",
                column![
                    row![
                        container(text(dir).size(12.5).color(p.text))
                            .padding([9, 12])
                            .width(Length::Fill)
                            .style(move |_| container::Style {
                                background: Some(Background::Color(p.input_bg)),
                                border: Border {
                                    color: p.border,
                                    width: 1.0,
                                    radius: 8.0.into(),
                                },
                                ..container::Style::default()
                            }),
                        button(text("Browse…").size(12.5).color(p.text))
                            .on_press(Message::SettingPickDownloadsDir)
                            .padding([8, 14])
                            .style(subtle_btn_style(p, 8.0)),
                        button(text("Open Folder").size(12.5).color(p.text))
                            .on_press(Message::RevealDownload(dir_for_open))
                            .padding([8, 14])
                            .style(subtle_btn_style(p, 8.0)),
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
                        "Open PDF files directly in Ixo",
                        "",
                        self.config.downloads.open_pdf_internally,
                        Message::SettingOpenPdfInternally,
                    ),
                    self.toggle_row(
                        "Parallel Multi-Segment Downloads",
                        "Splits large downloads (>= 2 MB) across parallel HTTP Range connections with Pause/Resume.",
                        self.config.downloads.turbo_download,
                        Message::SettingTurboDownload,
                    ),
                    row![
                        text("Parallel connections per file")
                            .size(13)
                            .color(p.text_muted)
                            .width(Length::Fill),
                        self.pill_btn(
                            "4x",
                            self.config.downloads.turbo_segments == 4,
                            Message::SettingTurboSegments(4),
                        ),
                        self.pill_btn(
                            "8x",
                            self.config.downloads.turbo_segments == 8,
                            Message::SettingTurboSegments(8),
                        ),
                        self.pill_btn(
                            "16x",
                            self.config.downloads.turbo_segments == 16,
                            Message::SettingTurboSegments(16),
                        ),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                    row![self.primary_btn(
                        "View Downloads History (Ctrl+J)",
                        Message::OpenInternalPage("ixo://downloads".to_string()),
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
        let p = self.palette();
        let is_horiz = self.config.tabs.tab_layout == TabLayout::Horizontal;
        let sb_mode = self.layout.mode;
        let max_t = self.config.performance.max_active_tabs;
        let idle_m = self.config.performance.hibernate_after_minutes;

        fn layout_card<'a>(
            p: UiPalette,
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
                        .style(move |_| container::Style {
                            border: Border {
                                color: p.border_strong,
                                width: 1.0,
                                radius: 7.0.into(),
                            },
                            ..container::Style::default()
                        }),
                    text(title).size(12.5).color(p.text),
                    text(sub).size(10.5).color(p.text_muted),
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
                    p.card_hover
                } else {
                    p.card
                })),
                border: Border {
                    color: if active { accent } else { p.border },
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
                    container(Space::new().width(Length::Fill).height(Length::Fixed(14.0))).style(move |_| {
                        container::Style {
                            background: Some(Background::Color(p.surface)),
                            border: Border {
                                color: p.border,
                                width: 1.0,
                                radius: 4.0.into(),
                            },
                            ..container::Style::default()
                        }
                    }),
                    container(Space::new().width(Length::Fixed(28.0)).height(Length::Fixed(3.0))).style(
                        move |_| container::Style {
                            background: Some(Background::Color(accent)),
                            border: Border {
                                radius: 2.0.into(),
                                ..Border::default()
                            },
                            ..container::Style::default()
                        },
                    ),
                    container(Space::new().width(Length::Fill).height(Length::Fixed(3.0))).style(move |_| {
                        container::Style {
                            background: Some(Background::Color(p.border_strong)),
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
            .style(move |_| container::Style {
                background: Some(Background::Color(p.page_bg)),
                ..container::Style::default()
            })
            .into()
        };

        let horiz_diag = column![
            container(
                row![
                    container(Space::new().width(Length::Fixed(24.0)).height(Length::Fixed(7.0))).style(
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
                    container(Space::new().width(Length::Fixed(20.0)).height(Length::Fixed(7.0))).style(move |_| {
                        container::Style {
                            background: Some(Background::Color(p.pill_bg)),
                            border: Border {
                                radius: 3.0.into(),
                                ..Border::default()
                            },
                            ..container::Style::default()
                        }
                    }),
                    container(Space::new().width(Length::Fixed(20.0)).height(Length::Fixed(7.0))).style(move |_| {
                        container::Style {
                            background: Some(Background::Color(p.pill_bg)),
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
            .style(move |_| container::Style {
                background: Some(Background::Color(p.chrome)),
                ..container::Style::default()
            }),
            container(
                container(Space::new().width(Length::Fixed(48.0)).height(Length::Fixed(5.0)))
                    .style(move |_| container::Style {
                        background: Some(Background::Color(p.input_bg)),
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
            .style(move |_| container::Style {
                background: Some(Background::Color(p.slate)),
                ..container::Style::default()
            }),
            mini_viewport(accent),
        ]
        .into();

        let vert_diag = row![
            container(
                column![
                    container(Space::new().width(Length::Fill).height(Length::Fixed(6.0))).style(move |_| {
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
                    container(Space::new().width(Length::Fill).height(Length::Fixed(6.0))).style(move |_| {
                        container::Style {
                            background: Some(Background::Color(p.pill_bg)),
                            border: Border {
                                radius: 3.0.into(),
                                ..Border::default()
                            },
                            ..container::Style::default()
                        }
                    }),
                    container(Space::new().width(Length::Fill).height(Length::Fixed(6.0))).style(move |_| {
                        container::Style {
                            background: Some(Background::Color(p.pill_bg)),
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
            .style(move |_| container::Style {
                background: Some(Background::Color(p.chrome)),
                ..container::Style::default()
            }),
            column![
                container(
                    container(Space::new().width(Length::Fixed(38.0)).height(Length::Fixed(5.0))).style(move |_| {
                        container::Style {
                            background: Some(Background::Color(p.input_bg)),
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
                .style(move |_| container::Style {
                    background: Some(Background::Color(p.slate)),
                    ..container::Style::default()
                }),
                mini_viewport(accent),
            ],
        ]
        .into();

        let compact_diag = row![
            container(
                column![
                    container(Space::new().width(Length::Fixed(7.0)).height(Length::Fixed(7.0))).style(move |_| {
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
                    container(Space::new().width(Length::Fixed(7.0)).height(Length::Fixed(7.0))).style(move |_| {
                        container::Style {
                            background: Some(Background::Color(p.pill_bg)),
                            border: Border {
                                radius: 3.0.into(),
                                ..Border::default()
                            },
                            ..container::Style::default()
                        }
                    }),
                    container(Space::new().width(Length::Fixed(7.0)).height(Length::Fixed(7.0))).style(move |_| {
                        container::Style {
                            background: Some(Background::Color(p.pill_bg)),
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
            .style(move |_| container::Style {
                background: Some(Background::Color(p.chrome)),
                ..container::Style::default()
            }),
            column![
                container(
                    container(Space::new().width(Length::Fixed(42.0)).height(Length::Fixed(5.0))).style(move |_| {
                        container::Style {
                            background: Some(Background::Color(p.input_bg)),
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
                .style(move |_| container::Style {
                    background: Some(Background::Color(p.slate)),
                    ..container::Style::default()
                }),
                mini_viewport(accent),
            ],
        ]
        .into();

        let zen_diag = column![
            container(Space::new().width(Length::Fill).height(Length::Fixed(3.0))).style(move |_| {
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
                    container(Space::new().width(Length::Fill).height(Length::Fixed(1.0))).style(move |_| {
                        container::Style {
                            background: Some(Background::Color(p.divider)),
                            ..container::Style::default()
                        }
                    }),
                );
            }
            let row_el = row![
                image(ico).width(Length::Fixed(16.0)).height(Length::Fixed(16.0)),
                text(cp.name.clone()).size(13).color(p.text),
                Space::new().width(Length::Fill),
                button(text("Edit").size(11.5).color(p.text))
                    .on_press(Message::OpenEditContainerModal(cid_edit))
                    .padding([4, 10])
                    .style(subtle_btn_style(p, 999.0)),
                button(text("Delete").size(11.5).color(Color::from_rgb8(0xf8, 0x71, 0x71)))
                    .on_press(Message::DeleteContainer(cid_del))
                    .padding([4, 10])
                    .style(subtle_btn_style(p, 999.0)),
            ]
            .spacing(10)
            .align_y(Alignment::Center)
            .padding([10, 12]);
            cont_list = cont_list.push(row_el);
        }

        column![
            text("Tabs & Browsing").size(22).color(p.text),
            self.settings_card(
                "Browser Layout",
                row![
                    layout_card(
                        p,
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
                        p,
                        accent,
                        "Vertical tabs",
                        "Expanded sidebar",
                        !is_horiz && sb_mode == SidebarMode::Expanded,
                        vert_diag,
                        Message::SettingSidebarLayout(TabLayout::Vertical, SidebarMode::Expanded),
                    ),
                    layout_card(
                        p,
                        accent,
                        "Compact rail",
                        "Icon sidebar",
                        !is_horiz && sb_mode == SidebarMode::Compact,
                        compact_diag,
                        Message::SettingSidebarLayout(TabLayout::Vertical, SidebarMode::Compact),
                    ),
                    layout_card(
                        p,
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
            self.settings_card(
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
            self.settings_card(
                "Memory & Performance",
                column![
                    row![
                        column![
                            text("Performance Mode").size(13).color(p.text),
                            text(if self.on_battery && self.config.performance.auto_eco_on_battery && !self.config.performance.eco_mode {
                                "Auto Eco active on battery (60Hz cap, low RAM)"
                            } else if self.config.performance.eco_mode {
                                "60Hz cap, max 2 active tabs, no hover thumbnails"
                            } else {
                                "Matches monitor refresh rate for silky scrolling & video"
                            })
                            .size(11.5)
                            .color(p.text_muted),
                        ]
                        .spacing(2),
                        Space::new().width(Length::Fill),
                        self.pill_btn(
                            format!("Normal ({}Hz)", crate::engine::detect_display_refresh_rate()),
                            !self.effective_eco_mode(),
                            Message::SettingEcoMode(false),
                        ),
                        self.pill_btn(
                            "Eco Mode",
                            self.effective_eco_mode(),
                            Message::SettingEcoMode(true),
                        ),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                    self.toggle_row(
                        "Auto Eco Mode on battery",
                        "Automatically switch to Eco Mode when unplugged",
                        self.config.performance.auto_eco_on_battery,
                        Message::SettingAutoEcoOnBattery,
                    ),
                    self.stepper_row(
                        "Max Active Tabs in RAM",
                        format!("{}", max_t),
                        Message::SettingMaxActiveTabs(max_t.saturating_sub(1).max(1)),
                        Message::SettingMaxActiveTabs(max_t + 1),
                    ),
                    self.stepper_row(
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
                    container(
                        row![
                            column![
                                text(if crate::engine::is_zero_copy_gpu_enabled() {
                                    "Zero-Copy GPU Rendering — Active"
                                } else {
                                    "Compatibility Rendering — Active"
                                })
                                .size(13)
                                .color(p.text),
                                text(if self.config.performance.zero_copy_gpu != crate::engine::is_zero_copy_gpu_enabled() {
                                    "Restart Ixo to apply the new GPU rendering mode."
                                } else if self.config.performance.zero_copy_gpu {
                                    "Experiencing black screens, flickering, or GPU glitches? Click the button to switch back to standard compatibility rendering (CPU upload / OpenGL on Windows)."
                                } else {
                                    "Standard compatibility rendering is active. Click the button to re-enable Zero-Copy GPU rendering (Vulkan DMA-BUF on Linux / DX12 on Windows)."
                                })
                                .size(11.5)
                                .color(if self.config.performance.zero_copy_gpu != crate::engine::is_zero_copy_gpu_enabled() {
                                    accent
                                } else {
                                    p.text_muted
                                }),
                            ]
                            .spacing(3)
                            .width(Length::Fill),
                            self.pill_btn(
                                if self.config.performance.zero_copy_gpu {
                                    "Switch to Compatibility Mode".to_string()
                                } else {
                                    "Enable Zero-Copy GPU".to_string()
                                },
                                !self.config.performance.zero_copy_gpu,
                                Message::SettingZeroCopyGpu(!self.config.performance.zero_copy_gpu),
                            ),
                        ]
                        .spacing(12)
                        .align_y(Alignment::Center),
                    )
                    .padding([10, 12])
                    .style(move |_| container::Style {
                        background: Some(Background::Color(p.surface)),
                        border: Border {
                            color: p.border,
                            width: 1.0,
                            radius: 8.0.into(),
                        },
                        ..container::Style::default()
                    }),
                    {
                        let low_ram_on = self.config.performance.low_ram_shared_renderer;
                        let low_ram_restart =
                            low_ram_on != crate::engine::low_ram_shared_renderer_active_at_boot();
                        let amber_text = if p.is_light {
                            Color::from_rgb8(0xb4, 0x53, 0x09)
                        } else {
                            Color::from_rgb8(0xfb, 0xbf, 0x24)
                        };
                        let amber_icon_hex = if p.is_light { "#b45309" } else { "#fbbf24" };
                        let amber_bg = if p.is_light {
                            Color::from_rgba(0.96, 0.62, 0.04, 0.10)
                        } else {
                            Color::from_rgba(0.96, 0.62, 0.04, 0.13)
                        };
                        let amber_border = Color::from_rgba(0.96, 0.62, 0.04, 0.42);

                        let mut title_row = row![
                            text("Low-RAM Shared Renderer Processes")
                                .size(13)
                                .color(p.text),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center);

                        if low_ram_restart {
                            title_row = title_row.push(
                                container(
                                    text("Restart Ixo to apply")
                                        .size(10.5)
                                        .color(amber_text),
                                )
                                .padding([2, 8])
                                .style(move |_| container::Style {
                                    background: Some(Background::Color(amber_bg)),
                                    border: Border {
                                        color: amber_border,
                                        width: 1.0,
                                        radius: 999.0.into(),
                                    },
                                    ..container::Style::default()
                                }),
                            );
                        }

                        let warning_note = container(
                            column![
                                row![
                                    image(crate::ui::icons::icon_handle_colored(
                                        crate::ui::icons::ICON_WARNING,
                                        amber_icon_hex,
                                        14,
                                    ))
                                    .width(Length::Fixed(14.0))
                                    .height(Length::Fixed(14.0)),
                                    text("Security, Stability & Restart Note")
                                        .size(11.5)
                                        .color(amber_text),
                                ]
                                .spacing(6)
                                .align_y(Alignment::Center),
                                text("Saves ~150–250 MB RAM across multiple open tabs by sharing 1–2 Chromium renderer processes, but disables Chromium Site Isolation — reducing cross-site security isolation against exploits (Spectre) and meaning a crash or freeze in one tab can crash or reload other tabs sharing the same renderer. Requires restarting Ixo to take effect.")
                                    .size(11.5)
                                    .color(p.text_muted),
                            ]
                            .spacing(4),
                        )
                        .padding([9, 11])
                        .width(Length::Fill)
                        .style(move |_| container::Style {
                            background: Some(Background::Color(amber_bg)),
                            border: Border {
                                color: amber_border,
                                width: 1.0,
                                radius: 8.0.into(),
                            },
                            ..container::Style::default()
                        });

                        container(
                            column![
                                row![
                                    column![
                                        title_row,
                                        text("Opt-in shared renderer mode for low-memory systems (default: off).")
                                            .size(11.5)
                                            .color(p.text_muted),
                                    ]
                                    .spacing(3)
                                    .width(Length::Fill),
                                    toggler(low_ram_on)
                                        .on_toggle(Message::SettingLowRamSharedRenderer)
                                        .size(20.0)
                                        .style(Self::themed_toggler_style(accent, p.is_light)),
                                ]
                                .spacing(14)
                                .align_y(Alignment::Center),
                                warning_note,
                            ]
                            .spacing(10),
                        )
                        .padding([11, 12])
                        .width(Length::Fill)
                        .style(move |_| container::Style {
                            background: Some(Background::Color(p.surface)),
                            border: Border {
                                color: if low_ram_on || low_ram_restart {
                                    amber_border
                                } else {
                                    p.border
                                },
                                width: 1.0,
                                radius: 8.0.into(),
                            },
                            ..container::Style::default()
                        })
                    },
                    self.toggle_row(
                        "Use smooth scrolling (applied on restart)",
                        "",
                        self.config.performance.smooth_scrolling,
                        Message::SettingSmoothScrolling,
                    ),
                    {
                        let speed = crate::config::clamp_scroll_speed(
                            self.config.performance.scroll_speed,
                        );
                        let speed_tenths = (speed * 10.0).round().clamp(5.0, 20.0) as u8;
                        let is_modified = speed_tenths != 10;
                        let reset_slot: Element<'_, Message> = if is_modified {
                            container(
                                button(text("Reset").size(11.5).color(p.text_muted))
                                    .on_press(Message::SettingScrollSpeed(
                                        crate::config::SCROLL_SPEED_DEFAULT,
                                    ))
                                    .padding([3, 8])
                                    .style(subtle_btn_style(p, 6.0)),
                            )
                            .width(Length::Fixed(54.0))
                            .align_x(Alignment::End)
                            .into()
                        } else {
                            Space::new().width(Length::Fixed(54.0)).into()
                        };
                        let ctl = row![
                            slider(5u8..=20u8, speed_tenths, |v| {
                                Message::SettingScrollSpeed(v as f32 / 10.0)
                            })
                            .step(1u8)
                            .width(160)
                            .style(move |_, status| slider::Style {
                                rail: slider::Rail {
                                    backgrounds: (
                                        Background::Color(accent),
                                        Background::Color(p.border_strong),
                                    ),
                                    width: 4.0,
                                    border: Border {
                                        radius: 2.0.into(),
                                        ..Border::default()
                                    },
                                },
                                handle: slider::Handle {
                                    shape: slider::HandleShape::Circle { radius: 7.0 },
                                    background: Background::Color(match status {
                                        slider::Status::Hovered | slider::Status::Dragged => accent,
                                        _ => p.text,
                                    }),
                                    border_width: 1.5,
                                    border_color: p.surface,
                                },
                            }),
                            text(format!("{:.1}×", speed_tenths as f32 / 10.0))
                                .size(13)
                                .color(p.text)
                                .width(Length::Fixed(36.0)),
                            reset_slot,
                        ]
                        .spacing(10)
                        .align_y(Alignment::Center);

                        row![
                            column![
                                text("Scroll & Trackpad Speed").size(13).color(p.text),
                                text("Adjusts mouse wheel and trackpad scroll sensitivity (0.5× – 2.0×).")
                                    .size(11.5)
                                    .color(p.text_muted),
                            ]
                            .spacing(2),
                            Space::new().width(Length::Fill),
                            ctl,
                        ]
                        .spacing(12)
                        .align_y(Alignment::Center)
                    },
                    {
                        let mut nh_col = column![
                            text("Never Hibernate Sites").size(13).color(p.text),
                            text("Keep messaging or live apps (e.g. web.whatsapp.com, discord.com) always awake even when unpinned.")
                                .size(11.5)
                                .color(p.text_muted),
                            row![
                                text_input(
                                    "web.whatsapp.com, discord.com…",
                                    &self.settings_never_hibernate_input,
                                )
                                .on_input(Message::SettingNeverHibernateInputChanged)
                                .on_submit(Message::SettingAddNeverHibernateHost)
                                .padding([7, 12])
                                .size(12.5)
                                .width(Length::Fill)
                                .style(settings_input_style(p, accent)),
                                button(text("Add").size(12.5).color(Color::BLACK))
                                    .on_press(Message::SettingAddNeverHibernateHost)
                                    .padding([7, 14])
                                    .style(move |_, status| {
                                        Self::themed_accent_btn_style(accent, status, 8.0)
                                    }),
                            ]
                            .spacing(8)
                            .align_y(Alignment::Center),
                        ]
                        .spacing(8);

                        if !self.config.performance.never_hibernate_hosts.is_empty() {
                            let mut chips = column![].spacing(6);
                            for host in &self.config.performance.never_hibernate_hosts {
                                let h_rem = host.clone();
                                chips = chips.push(
                                    container(
                                        row![
                                            text(host.clone()).size(12).color(p.text),
                                            Space::new().width(Length::Fill),
                                            button(text("Remove").size(11.5).color(p.text_muted))
                                                .on_press(Message::SettingRemoveNeverHibernateHost(h_rem))
                                                .padding([3, 8])
                                                .style(subtle_btn_style(p, 6.0)),
                                        ]
                                        .align_y(Alignment::Center),
                                    )
                                    .padding([6, 10])
                                    .width(Length::Fill)
                                    .style(move |_| container::Style {
                                        background: Some(Background::Color(p.card)),
                                        border: Border {
                                            color: p.border,
                                            width: 1.0,
                                            radius: 8.0.into(),
                                        },
                                        ..container::Style::default()
                                    }),
                                );
                            }
                            nh_col = nh_col.push(chips);
                        }
                        nh_col
                    },
                    row![
                        button(text("Hibernate Inactive Tabs Now").size(12.5).color(p.text))
                            .on_press(Message::SettingHibernateInactiveNow)
                            .padding([8, 14])
                            .style(subtle_btn_style(p, 8.0)),
                    ],
                ]
                .spacing(12)
                .into(),
            ),
            self.settings_card(
                "Containers",
                column![
                    text("Separate contexts by container so you can organize Personal, Work, Banking, and Shopping tabs.")
                        .size(12)
                        .color(p.text_muted),
                    row![button(text("Add new container").size(12.5).color(p.text))
                        .on_press(Message::OpenAddContainerModal)
                        .padding([7, 14])
                        .style(subtle_btn_style(p, 999.0))],
                    container(cont_list).style(move |_| container::Style {
                        background: Some(Background::Color(p.card)),
                        border: Border {
                            color: p.border,
                            width: 1.0,
                            radius: 10.0.into(),
                        },
                        ..container::Style::default()
                    }),
                    checkbox(self.config.tabs.select_container_on_new_tab)
                        .label("Select a container for each new tab")
                    .on_toggle(Message::SettingSelectContainerOnNewTab)
                    .size(16)
                    .style(Self::themed_checkbox_style(accent, p.is_light)),
                    checkbox(self.config.tabs.exclude_external_links_from_containers)
                        .label("Don't use containers for links opened from external apps")
                    .on_toggle(Message::SettingExcludeExternalContainers)
                    .size(16)
                    .style(Self::themed_checkbox_style(accent, p.is_light)),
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
        let p = self.palette();

        let kb_row = |label: &'static str, val: &str, on_change: fn(String) -> Message| {
            row![
                text(label).size(13).color(p.text).width(Length::FillPortion(2)),
                text_input("", val)
                    .on_input(on_change)
                    .on_submit(Message::SettingSaveKeybindings)
                    .padding([8, 12])
                    .size(12.5)
                    .width(Length::FillPortion(1))
                    .style(settings_input_style(p, accent)),
                button(text("Save").size(12.5).color(p.text))
                    .on_press(Message::SettingSaveKeybindings)
                    .padding([8, 14])
                    .style(subtle_btn_style(p, 8.0)),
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
                    text(action).size(13).color(p.text),
                    Space::new().width(Length::Fill),
                    container(text(keys).size(11.5).color(p.text_muted))
                        .padding([4, 10])
                        .style(move |_| container::Style {
                            background: Some(Background::Color(p.pill_bg)),
                            border: Border {
                                color: p.border_strong,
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
            text("Shortcuts").size(22).color(p.text),
            self.settings_card(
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
            self.settings_card("All Keyboard Shortcuts", ref_col.into()),
        ]
        .spacing(14)
        .into()
    }

    fn view_settings_ai(&self) -> Element<'_, Message> {
        let p = self.palette();
        let accent = self.ui_accent();
        let preset = crate::browser::ai::preset_for(&self.config.ai.provider);

        let mut provider_row_1 = row![].spacing(6);
        let mut provider_row_2 = row![].spacing(6);
        for (idx, pr) in crate::browser::ai::PROVIDER_PRESETS.iter().enumerate() {
            let active = self.config.ai.provider.eq_ignore_ascii_case(pr.id);
            let id = pr.id.to_string();
            let btn = button(text(pr.label).size(12).color(if active {
                Color::WHITE
            } else {
                p.text
            }))
            .on_press(Message::SettingAiProvider(id))
            .padding([6, 11])
            .style(move |_, st| button::Style {
                background: Some(Background::Color(if active {
                    accent
                } else if matches!(st, button::Status::Hovered) {
                    p.card_hover
                } else {
                    p.card
                })),
                border: Border {
                    color: if active { accent } else { p.border },
                    width: 1.0,
                    radius: 8.0.into(),
                },
                ..button::Style::default()
            });
            if idx < 4 {
                provider_row_1 = provider_row_1.push(btn);
            } else {
                provider_row_2 = provider_row_2.push(btn);
            }
        }

        let key_status = if self.ai_key_saved {
            "API key stored (AES-256-GCM encrypted in vault)"
        } else if !preset.requires_api_key {
            "No API key required for this provider"
        } else {
            "No API key saved yet"
        };

        let key_row = row![
            text_input("Paste API key…", &self.ai_api_key_input)
                .secure(true)
                .on_input(Message::SettingAiApiKeyChanged)
                .on_submit(Message::SettingAiSaveApiKey)
                .padding([8, 10])
                .size(12.5)
                .width(Length::Fill)
                .style(settings_input_style(p, accent)),
            button(text("Save Key").size(12.5).color(Color::WHITE))
                .on_press(Message::SettingAiSaveApiKey)
                .padding([8, 14])
                .style(move |_, st| button::Style {
                    background: Some(Background::Color(if matches!(st, button::Status::Hovered) {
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
            button(text("Clear").size(12.5).color(p.text_muted))
                .on_press(Message::SettingAiClearApiKey)
                .padding([8, 12])
                .style(subtle_btn_style(p, 8.0)),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        let mut guide_steps = column![].spacing(6);
        for (i, step) in preset.setup_steps.iter().enumerate() {
            let num_badge = container(text(format!("{}", i + 1)).size(10.5).color(accent))
                .width(Length::Fixed(18.0))
                .height(Length::Fixed(18.0))
                .align_x(Alignment::Center)
                .align_y(Alignment::Center)
                .style(move |_| container::Style {
                    background: Some(Background::Color(Color::from_rgba(
                        accent.r, accent.g, accent.b, 0.14,
                    ))),
                    border: Border {
                        color: Color::from_rgba(accent.r, accent.g, accent.b, 0.32),
                        width: 1.0,
                        radius: 99.0.into(),
                    },
                    ..container::Style::default()
                });
            guide_steps = guide_steps.push(
                row![num_badge, text(*step).size(12).color(p.text)]
                    .spacing(8)
                    .align_y(Alignment::Center),
            );
        }

        let mut guide_content = column![
            row![
                text(format!("Quick Setup Guide — {}", preset.label))
                    .size(12.5)
                    .color(p.text),
                Space::new().width(Length::Fill),
                text(if preset.requires_api_key {
                    "API Key"
                } else {
                    "No Key Needed"
                })
                .size(10.5)
                .color(accent),
            ]
            .align_y(Alignment::Center),
            guide_steps,
        ]
        .spacing(8);

        if !preset.setup_url.is_empty() {
            let setup_url = preset.setup_url.to_string();
            let cta = if preset.setup_cta.is_empty() {
                "Open Provider Setup ↗"
            } else {
                preset.setup_cta
            };
            guide_content = guide_content.push(
                button(text(cta).size(12).color(Color::WHITE))
                    .on_press(Message::AiOpenSetupUrl(setup_url))
                    .padding([7, 13])
                    .style(move |_, st| button::Style {
                        background: Some(Background::Color(
                            if matches!(st, button::Status::Hovered) {
                                Color::from_rgba(accent.r, accent.g, accent.b, 0.85)
                            } else {
                                accent
                            },
                        )),
                        border: Border {
                            radius: 8.0.into(),
                            ..Border::default()
                        },
                        ..button::Style::default()
                    }),
            );
        }

        let setup_guide_box = container(guide_content)
            .padding([12, 14])
            .width(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(p.card)),
                border: Border {
                    color: Color::from_rgba(accent.r, accent.g, accent.b, 0.28),
                    width: 1.0,
                    radius: 10.0.into(),
                },
                ..container::Style::default()
            });

        let model_ph = if preset.default_model.is_empty() {
            "Model name (e.g. llama3.2)"
        } else {
            preset.default_model
        };
        let endpoint_ph = if preset.endpoint.is_empty() {
            "https://…/v1/chat/completions"
        } else {
            preset.endpoint
        };

        column![
            text("AI Assistant").size(22).color(p.text),
            text("Optional, zero-bloat BYOK / Local Ollama assistant (0 MB idle RAM when closed).")
                .size(12.5)
                .color(p.text_muted),
            self.settings_card(
                "Provider & Access",
                column![
                    self.toggle_row(
                        "Enable Ixo AI Side Panel",
                        "Strictly opt-in. Page text is only read when you send a prompt.",
                        self.config.ai.enabled,
                        Message::SettingAiEnabled,
                    ),
                    column![
                        text("Provider").size(12.5).color(p.text),
                        provider_row_1,
                        provider_row_2,
                        text(preset.hint).size(11.5).color(p.text_muted),
                    ]
                    .spacing(6),
                    setup_guide_box,
                    column![
                        text("API Key (Encrypted Vault)").size(12.5).color(p.text),
                        key_row,
                        text(key_status).size(11.5).color(p.text_muted),
                    ]
                    .spacing(6),
                ]
                .spacing(14)
                .into(),
            ),
            self.settings_card(
                "Model & Context",
                column![
                    column![
                        text("Model override (leave blank for preset default)")
                            .size(12.5)
                            .color(p.text),
                        text_input(model_ph, &self.ai_model_input)
                            .on_input(Message::SettingAiModelChanged)
                            .padding([8, 10])
                            .size(12.5)
                            .width(Length::Fill)
                            .style(settings_input_style(p, accent)),
                    ]
                    .spacing(5),
                    column![
                        text("Endpoint URL override (OpenAI-compatible /chat/completions)")
                            .size(12.5)
                            .color(p.text),
                        text_input(endpoint_ph, &self.ai_endpoint_input)
                            .on_input(Message::SettingAiEndpointChanged)
                            .padding([8, 10])
                            .size(12.5)
                            .width(Length::Fill)
                            .style(settings_input_style(p, accent)),
                    ]
                    .spacing(5),
                    self.toggle_row(
                        "Include active page context by default",
                        "Reads visible text and selection on demand when you ask a question.",
                        self.config.ai.include_page_context,
                        Message::SettingAiIncludePage,
                    ),
                ]
                .spacing(12)
                .into(),
            ),
            self.settings_card(
                "Phone Reminders Push (ntfy.sh — Optional)",
                column![
                    text("Enter a secret ntfy.sh topic name to automatically schedule phone notifications when you create reminders in Ixo (0-server, free Android/iOS app).")
                        .size(11.5)
                        .color(p.text_muted),
                    text_input("e.g. ixo-my-secret-topic-9482", &self.ai_ntfy_input)
                        .on_input(Message::SettingAiNtfyTopicChanged)
                        .padding([8, 10])
                        .size(12.5)
                        .width(Length::Fill)
                        .style(settings_input_style(p, accent)),
                ]
                .spacing(8)
                .into(),
            ),
            self.settings_card(
                "Google Calendar Auto-Sync (Optional)",
                {
                    let has_bundled = crate::browser::gcal::has_bundled_client();
                    let desc = if has_bundled {
                        "Auto-sync new Ixo reminders directly to your Google Calendar (phone + desktop). Sign in once — no setup required."
                    } else {
                        "Auto-sync new Ixo reminders directly to your Google Calendar (phone + desktop). Paste your Desktop app OAuth credentials below and sign in once."
                    };
                    let mut gcal_col = column![
                        text(desc)
                            .size(11.5)
                            .color(p.text_muted),
                    ]
                    .spacing(8);

                    if self.gcal_connected {
                        gcal_col = gcal_col.push(
                            row![
                                text("Connected to Google Calendar ✓")
                                    .size(12.5)
                                    .color(Color::from_rgb(0.32, 0.82, 0.54)),
                                Space::new().width(Length::Fill),
                                button(text("Disconnect").size(12).color(p.text_muted))
                                    .on_press(Message::SettingGcalDisconnect)
                                    .padding([6, 12])
                                    .style(move |_, st| button::Style {
                                        background: Some(Background::Color(
                                            if matches!(st, button::Status::Hovered) {
                                                p.card_hover
                                            } else {
                                                p.card
                                            },
                                        )),
                                        border: Border {
                                            color: p.border,
                                            width: 1.0,
                                            radius: 8.0.into(),
                                        },
                                        ..button::Style::default()
                                    }),
                            ]
                            .align_y(Alignment::Center),
                        );
                    } else {
                        if !has_bundled {
                            gcal_col = gcal_col
                                .push(
                                    text_input(
                                        "Google OAuth Client ID (xxxx.apps.googleusercontent.com)",
                                        &self.gcal_client_id_input,
                                    )
                                    .on_input(Message::SettingGcalClientIdChanged)
                                    .padding([8, 10])
                                    .size(12.5)
                                    .width(Length::Fill)
                                    .style(settings_input_style(p, accent)),
                                )
                                .push(
                                    text_input(
                                        "Google OAuth Client Secret (GOCSPX-...)",
                                        &self.gcal_client_secret_input,
                                    )
                                    .secure(true)
                                    .on_input(Message::SettingGcalClientSecretChanged)
                                    .on_submit(Message::SettingGcalConnect)
                                    .padding([8, 10])
                                    .size(12.5)
                                    .width(Length::Fill)
                                    .style(settings_input_style(p, accent)),
                                );
                        }
                        gcal_col = gcal_col.push(
                            button(text("Connect Google Calendar").size(12.5).color(Color::WHITE))
                                .on_press(Message::SettingGcalConnect)
                                .padding([8, 14])
                                .style(move |_, st| button::Style {
                                    background: Some(Background::Color(
                                        if matches!(st, button::Status::Hovered) {
                                            Color::from_rgba(accent.r, accent.g, accent.b, 0.85)
                                        } else {
                                            accent
                                        },
                                    )),
                                    border: Border {
                                        radius: 8.0.into(),
                                        ..Border::default()
                                    },
                                    ..button::Style::default()
                                }),
                        );
                    }

                    if let Some(ref st) = self.gcal_status {
                        gcal_col = gcal_col.push(text(st.clone()).size(11.5).color(p.text_muted));
                    }

                    gcal_col.into()
                },
            ),
        ]
        .spacing(14)
        .into()
    }
}
