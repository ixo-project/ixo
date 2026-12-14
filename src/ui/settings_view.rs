use iced::widget::{
    button, column, container, horizontal_rule, row, scrollable, text, text_input, toggler, Space,
};
use iced::{Alignment, Background, Border, Color, Element, Length};

use crate::config::{SidebarMode, TabLayout};
use crate::storage::{effective_downloads_dir, format_bytes, profile_disk_usage_bytes};
use crate::ui::app::{
    Message, SettingsCategory, ShoclawApp, ACCENT, ACCENT_SOFT, BG_CARD, BG_CHROME, BG_SURFACE,
    BORDER_SUBTLE, TEXT_MUTED, TEXT_PRIMARY,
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

impl ShoclawApp {
    pub(super) fn view_settings_page(&self) -> Element<'_, Message> {
        let mut nav = column![text("Settings").size(20).color(TEXT_PRIMARY)]
            .spacing(4)
            .padding([24, 16])
            .width(Length::Fixed(220.0));
        nav = nav.push(Space::with_height(10));

        for &(cat, label) in CATEGORIES {
            let active = self.settings_category == cat;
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
                    Some(Background::Color(ACCENT_SOFT))
                } else if matches!(status, button::Status::Hovered) {
                    Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.04)))
                } else {
                    None
                },
                border: Border {
                    color: if active { ACCENT } else { Color::TRANSPARENT },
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

        let content = match self.settings_category {
            SettingsCategory::HomeStartup => self.view_settings_home(),
            SettingsCategory::Search => self.view_settings_search(),
            SettingsCategory::PrivacySecurity => self.view_settings_privacy(),
            SettingsCategory::PasswordsAutofill => self.view_settings_passwords(),
            SettingsCategory::Appearance => self.view_settings_appearance(),
            SettingsCategory::Downloads => self.view_settings_downloads(),
            SettingsCategory::TabsBrowsing => self.view_settings_tabs(),
            SettingsCategory::Shortcuts => self.view_settings_shortcuts(),
        };

        let right = container(
            scrollable(
                container(content)
                    .padding([28, 36])
                    .max_width(760)
                    .width(Length::Fill),
            )
            .height(Length::Fill),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .style(|_| container::Style {
            background: Some(Background::Color(Color::from_rgb8(0x0e, 0x11, 0x17))),
            ..container::Style::default()
        });

        row![nav_panel, right]
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn setting_toggle<'a>(
        label: &'a str,
        sub: &'a str,
        val: bool,
        on_toggle: impl Fn(bool) -> Message + 'a,
    ) -> Element<'a, Message> {
        container(
            row![
                column![
                    text(label).size(13.5).color(TEXT_PRIMARY),
                    text(sub).size(11.5).color(TEXT_MUTED),
                ]
                .spacing(2)
                .width(Length::Fill),
                toggler(val).on_toggle(on_toggle),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
        )
        .padding([10, 14])
        .width(Length::Fill)
        .style(|_| container::Style {
            background: Some(Background::Color(BG_SURFACE)),
            border: Border {
                radius: 10.0.into(),
                ..Border::default()
            },
            ..container::Style::default()
        })
        .into()
    }

    fn pill_choice<'a>(label: &'a str, active: bool, msg: Message) -> Element<'a, Message> {
        button(text(label).size(12.5).color(if active {
            TEXT_PRIMARY
        } else {
            TEXT_MUTED
        }))
        .on_press(msg)
        .padding([7, 14])
        .style(move |_, status| button::Style {
            background: Some(Background::Color(if active {
                ACCENT_SOFT
            } else if matches!(status, button::Status::Hovered) {
                BG_CARD
            } else {
                BG_SURFACE
            })),
            border: Border {
                color: if active { ACCENT } else { BORDER_SUBTLE },
                width: 1.0,
                radius: 8.0.into(),
            },
            ..button::Style::default()
        })
        .into()
    }

    fn view_settings_home(&self) -> Element<'_, Message> {
        let wp = self.config.startpage.wallpaper.as_str();
        column![
            text("Home & Startup").size(22).color(TEXT_PRIMARY),
            text("Configure startpage appearance, wallpaper, and session startup.")
                .size(12.5)
                .color(TEXT_MUTED),
            Space::with_height(8),
            Self::setting_toggle(
                "Restore previous session",
                "Reopen tabs from your last session in 0-MB sleeping state.",
                self.config.general.restore_session,
                Message::SettingRestoreSession,
            ),
            Self::setting_toggle(
                "Show Bookmarks Toolbar on Startpage",
                "Automatically hides when empty or while browsing websites.",
                self.config.general.show_bookmarks_bar,
                Message::SettingShowBookmarksBar,
            ),
            Self::setting_toggle(
                "Show Shoclaw Logo",
                "Display brand logo and wordmark on the Startpage.",
                self.config.startpage.show_logo,
                Message::SettingShowLogo,
            ),
            Self::setting_toggle(
                "Show Quick Shortcuts",
                "Display pinned quick-launch tiles on the Startpage.",
                self.config.startpage.show_shortcuts,
                Message::SettingShowShortcuts,
            ),
            Space::with_height(6),
            text("Startpage Wallpaper").size(14).color(TEXT_PRIMARY),
            row![
                Self::pill_choice(
                    "Wallpaper 1",
                    wp == "bg1" || wp == "wallpaper1",
                    Message::SettingWallpaper("bg1".to_string())
                ),
                Self::pill_choice(
                    "Wallpaper 2",
                    wp == "bg2" || wp == "wallpaper2" || wp == "default" || wp.is_empty(),
                    Message::SettingWallpaper("bg2".to_string())
                ),
                Self::pill_choice(
                    "Obsidian Dark",
                    wp == "none" || wp == "dark",
                    Message::SettingWallpaper("none".to_string())
                ),
                Self::pill_choice("Custom Image…", false, Message::SettingPickWallpaper),
            ]
            .spacing(8),
        ]
        .spacing(10)
        .into()
    }

    fn view_settings_search(&self) -> Element<'_, Message> {
        let mut engines_col = column![].spacing(6);
        for eng in &self.config.search.engines {
            let active = eng.url_template == self.config.general.search_engine;
            let tmpl = eng.url_template.clone();
            engines_col = engines_col.push(
                button(
                    row![
                        self.engine_visual(&eng.url_template, 18.0),
                        text(eng.name.clone()).size(13.5).color(TEXT_PRIMARY),
                        Space::with_width(Length::Fill),
                        text(eng.keyword.clone()).size(11.5).color(TEXT_MUTED),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                )
                .on_press(Message::SelectSearchEngine(tmpl))
                .padding([9, 14])
                .width(Length::Fill)
                .style(move |_, status| button::Style {
                    background: Some(Background::Color(if active {
                        ACCENT_SOFT
                    } else if matches!(status, button::Status::Hovered) {
                        BG_CARD
                    } else {
                        BG_SURFACE
                    })),
                    border: Border {
                        color: if active { ACCENT } else { Color::TRANSPARENT },
                        width: if active { 1.0 } else { 0.0 },
                        radius: 9.0.into(),
                    },
                    ..button::Style::default()
                }),
            );
        }

        column![
            text("Search").size(22).color(TEXT_PRIMARY),
            text("Choose your default search engine and address bar suggestions.")
                .size(12.5)
                .color(TEXT_MUTED),
            Space::with_height(6),
            text("Default Search Engine").size(14).color(TEXT_PRIMARY),
            engines_col,
            Space::with_height(8),
            text("Address Bar Suggestions").size(14).color(TEXT_PRIMARY),
            Self::setting_toggle(
                "Suggest from Browsing History",
                "Include previously visited pages in URL dropdown.",
                self.config.search.suggest_history,
                Message::SettingSuggestHistory,
            ),
            Self::setting_toggle(
                "Suggest from Bookmarks",
                "Include saved bookmarks in URL dropdown.",
                self.config.search.suggest_bookmarks,
                Message::SettingSuggestBookmarks,
            ),
            Self::setting_toggle(
                "Suggest Open Tabs",
                "Jump directly to already-open tabs from the URL bar.",
                self.config.search.suggest_open_tabs,
                Message::SettingSuggestTabs,
            ),
        ]
        .spacing(10)
        .into()
    }

    fn view_settings_privacy(&self) -> Element<'_, Message> {
        let doh = self.config.privacy.doh_mode.as_str();
        let tp = self.config.privacy.tracking_protection.as_str();
        let disk = format_bytes(profile_disk_usage_bytes());

        column![
            text("Privacy & Security").size(22).color(TEXT_PRIMARY),
            text("Native Rust Adblocker, DNS over HTTPS (DoH), and site data controls.")
                .size(12.5)
                .color(TEXT_MUTED),
            Space::with_height(6),
            Self::setting_toggle(
                "Built-in Ad & Tracker Blocker",
                "Blocks ads, analytics, and popup redirects at the network layer.",
                self.config.privacy.adblock_enabled,
                Message::SettingAdblock,
            ),
            Self::setting_toggle(
                "Send Do Not Track & Global Privacy Control",
                "Include DNT and Sec-GPC privacy headers on outgoing requests.",
                self.config.privacy.send_dnt_gpc,
                Message::SettingDntGpc,
            ),
            Self::setting_toggle(
                "HTTPS-Only Mode",
                "Automatically upgrade plain HTTP addresses to encrypted HTTPS.",
                self.config.privacy.https_only,
                Message::SettingHttpsOnly,
            ),
            Space::with_height(4),
            text("Tracking Protection Level").size(14).color(TEXT_PRIMARY),
            row![
                Self::pill_choice("Off", tp == "off", Message::SettingTracking("off".into())),
                Self::pill_choice(
                    "Standard",
                    tp == "standard",
                    Message::SettingTracking("standard".into())
                ),
                Self::pill_choice(
                    "Strict",
                    tp == "strict",
                    Message::SettingTracking("strict".into())
                ),
            ]
            .spacing(8),
            Space::with_height(4),
            text("DNS over HTTPS (DoH — Live Bypass ISP DNS)").size(14).color(TEXT_PRIMARY),
            row![
                Self::pill_choice("Off", doh == "off", Message::SettingDoh("off".into())),
                Self::pill_choice(
                    "Cloudflare (1.1.1.1)",
                    doh == "cloudflare",
                    Message::SettingDoh("cloudflare".into())
                ),
                Self::pill_choice(
                    "Google (8.8.8.8)",
                    doh == "google",
                    Message::SettingDoh("google".into())
                ),
                Self::pill_choice(
                    "Quad9 (9.9.9.9)",
                    doh == "quad9",
                    Message::SettingDoh("quad9".into())
                ),
            ]
            .spacing(8),
            Space::with_height(8),
            horizontal_rule(1),
            row![
                text(format!("Browser Profile & Cache: {}", disk))
                    .size(12.5)
                    .color(TEXT_MUTED),
                Space::with_width(Length::Fill),
                button(text("Clear Cookies").size(12).color(TEXT_PRIMARY))
                    .on_press(Message::SettingClearCookies)
                    .padding([7, 12])
                    .style(|_, _| button::Style {
                        background: Some(Background::Color(BG_SURFACE)),
                        border: Border {
                            radius: 8.0.into(),
                            ..Border::default()
                        },
                        ..button::Style::default()
                    }),
                button(text("Clear Cache").size(12).color(Color::from_rgb8(0xf8, 0x71, 0x71)))
                    .on_press(Message::SettingClearCache)
                    .padding([7, 12])
                    .style(|_, _| button::Style {
                        background: Some(Background::Color(BG_SURFACE)),
                        border: Border {
                            radius: 8.0.into(),
                            ..Border::default()
                        },
                        ..button::Style::default()
                    }),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        ]
        .spacing(10)
        .into()
    }

    fn view_settings_passwords(&self) -> Element<'_, Message> {
        let has_primary = !self.config.privacy.primary_password_hash.is_empty();
        column![
            text("Passwords & Autofill").size(22).color(TEXT_PRIMARY),
            text("Manage saved credentials, vault lock, and CSV import/export.")
                .size(12.5)
                .color(TEXT_MUTED),
            Space::with_height(6),
            Self::setting_toggle(
                "Ask to save passwords",
                "Show a save prompt when you submit a login form.",
                self.config.privacy.ask_save_passwords,
                Message::SettingAskSavePasswords,
            ),
            Self::setting_toggle(
                "Autofill saved logins",
                "Automatically fill usernames and passwords on matching sites.",
                self.config.privacy.autofill_passwords,
                Message::SettingAutofillPasswords,
            ),
            Space::with_height(6),
            text(if has_primary {
                "Primary Vault Password (Active)"
            } else {
                "Set Primary Vault Password (Optional)"
            })
            .size(14)
            .color(TEXT_PRIMARY),
            row![
                text_input("New primary password...", &self.settings_primary_pw_input)
                    .secure(true)
                    .on_input(Message::SettingPrimaryPwChanged)
                    .padding([8, 10])
                    .width(Length::Fixed(240.0)),
                button(text("Set Vault Password").size(12.5).color(TEXT_PRIMARY))
                    .on_press(Message::SettingSavePrimaryPw)
                    .padding([8, 14])
                    .style(|_, _| button::Style {
                        background: Some(Background::Color(ACCENT)),
                        border: Border {
                            radius: 8.0.into(),
                            ..Border::default()
                        },
                        ..button::Style::default()
                    }),
                button(text("Remove Lock").size(12.5).color(TEXT_MUTED))
                    .on_press(Message::SettingClearPrimaryPw)
                    .padding([8, 12])
                    .style(|_, _| button::Style {
                        background: Some(Background::Color(BG_SURFACE)),
                        border: Border {
                            radius: 8.0.into(),
                            ..Border::default()
                        },
                        ..button::Style::default()
                    }),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            Space::with_height(8),
            row![
                button(text("Open Passwords Drawer").size(12.5).color(TEXT_PRIMARY))
                    .on_press(Message::TogglePasswordsDrawer)
                    .padding([8, 14])
                    .style(|_, _| button::Style {
                        background: Some(Background::Color(BG_SURFACE)),
                        border: Border {
                            radius: 8.0.into(),
                            ..Border::default()
                        },
                        ..button::Style::default()
                    }),
                button(text("Import CSV").size(12.5).color(TEXT_PRIMARY))
                    .on_press(Message::ImportPasswordsCsv)
                    .padding([8, 14])
                    .style(|_, _| button::Style {
                        background: Some(Background::Color(BG_SURFACE)),
                        border: Border {
                            radius: 8.0.into(),
                            ..Border::default()
                        },
                        ..button::Style::default()
                    }),
                button(text("Export CSV").size(12.5).color(TEXT_PRIMARY))
                    .on_press(Message::ExportPasswordsCsv)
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
            .spacing(8),
        ]
        .spacing(10)
        .into()
    }

    fn view_settings_appearance(&self) -> Element<'_, Message> {
        let th = self.config.appearance.theme.as_str();
        let mf = self.config.appearance.min_font_size;
        let is_horiz = self.config.tabs.tab_layout == TabLayout::Horizontal;
        let sb_mode = self.layout.mode;

        column![
            text("Appearance").size(22).color(TEXT_PRIMARY),
            text("Customize theme, tab layout, sidebar dock, and web typography.")
                .size(12.5)
                .color(TEXT_MUTED),
            Space::with_height(6),
            text("Theme").size(14).color(TEXT_PRIMARY),
            row![
                Self::pill_choice("Dark", th == "dark", Message::SettingTheme("dark".into())),
                Self::pill_choice("Light", th == "light", Message::SettingTheme("light".into())),
                Self::pill_choice(
                    "System",
                    th == "system",
                    Message::SettingTheme("system".into())
                ),
            ]
            .spacing(8),
            Space::with_height(4),
            text("Tab Bar Layout").size(14).color(TEXT_PRIMARY),
            row![
                Self::pill_choice(
                    "Vertical (Expanded)",
                    !is_horiz && sb_mode == SidebarMode::Expanded,
                    Message::SettingSidebarLayout(TabLayout::Vertical, SidebarMode::Expanded)
                ),
                Self::pill_choice(
                    "Vertical (Compact)",
                    !is_horiz && sb_mode == SidebarMode::Compact,
                    Message::SettingSidebarLayout(TabLayout::Vertical, SidebarMode::Compact)
                ),
                Self::pill_choice(
                    "Zen (Hidden)",
                    !is_horiz && sb_mode == SidebarMode::Hidden,
                    Message::SettingSidebarLayout(TabLayout::Vertical, SidebarMode::Hidden)
                ),
                Self::pill_choice(
                    "Horizontal Tabs",
                    is_horiz,
                    Message::SettingSidebarLayout(TabLayout::Horizontal, sb_mode)
                ),
            ]
            .spacing(8),
            Space::with_height(4),
            Self::setting_toggle(
                "Dock Sidebar on Right",
                "Move vertical tabs and sliding drawers to the right edge.",
                self.config.sidebar.position_right,
                Message::SettingSidebarRight,
            ),
            Space::with_height(4),
            text("Minimum Web Font Size").size(14).color(TEXT_PRIMARY),
            row![
                Self::pill_choice("10px", mf == 10, Message::SettingMinFontSize(10)),
                Self::pill_choice("12px", mf == 12, Message::SettingMinFontSize(12)),
                Self::pill_choice("14px", mf == 14, Message::SettingMinFontSize(14)),
                Self::pill_choice("16px", mf == 16, Message::SettingMinFontSize(16)),
            ]
            .spacing(8),
        ]
        .spacing(10)
        .into()
    }

    fn view_settings_downloads(&self) -> Element<'_, Message> {
        let dir = effective_downloads_dir().to_string_lossy().to_string();
        column![
            text("Downloads").size(22).color(TEXT_PRIMARY),
            text("Configure default download location and native Save As prompt.")
                .size(12.5)
                .color(TEXT_MUTED),
            Space::with_height(6),
            container(
                row![
                    column![
                        text("Save files to").size(13).color(TEXT_PRIMARY),
                        text(dir).size(12).color(TEXT_MUTED),
                    ]
                    .spacing(2)
                    .width(Length::Fill),
                    button(text("Choose Folder…").size(12.5).color(TEXT_PRIMARY))
                        .on_press(Message::SettingPickDownloadsDir)
                        .padding([7, 14])
                        .style(|_, _| button::Style {
                            background: Some(Background::Color(ACCENT)),
                            border: Border {
                                radius: 8.0.into(),
                                ..Border::default()
                            },
                            ..button::Style::default()
                        }),
                ]
                .spacing(10)
                .align_y(Alignment::Center)
            )
            .padding([12, 14])
            .width(Length::Fill)
            .style(|_| container::Style {
                background: Some(Background::Color(BG_SURFACE)),
                border: Border {
                    radius: 10.0.into(),
                    ..Border::default()
                },
                ..container::Style::default()
            }),
            Self::setting_toggle(
                "Always ask where to save files",
                "Open native OS Save As dialog before starting every download.",
                self.config.downloads.ask_where_to_save,
                Message::SettingAskWhereToSave,
            ),
        ]
        .spacing(10)
        .into()
    }

    fn view_settings_tabs(&self) -> Element<'_, Message> {
        let max_t = self.config.performance.max_active_tabs;
        column![
            text("Tabs & Performance").size(22).color(TEXT_PRIMARY),
            text("Control LRU Tab Hibernation (0-MB sleeping tabs) and tab behavior.")
                .size(12.5)
                .color(TEXT_MUTED),
            Space::with_height(6),
            text("Max Active Tabs in RAM (LRU Auto-Sleep)").size(14).color(TEXT_PRIMARY),
            row![
                Self::pill_choice("2 tabs", max_t == 2, Message::SettingMaxActiveTabs(2)),
                Self::pill_choice("3 tabs", max_t == 3, Message::SettingMaxActiveTabs(3)),
                Self::pill_choice("5 tabs", max_t == 5, Message::SettingMaxActiveTabs(5)),
                Self::pill_choice("8 tabs", max_t == 8, Message::SettingMaxActiveTabs(8)),
                Self::pill_choice("12 tabs", max_t == 12, Message::SettingMaxActiveTabs(12)),
            ]
            .spacing(8),
            Space::with_height(6),
            Self::setting_toggle(
                "Middle-click to close tabs",
                "Close any tab immediately with a middle mouse button click.",
                self.config.tabs.middle_click_close,
                Message::SettingMiddleClickClose,
            ),
            Self::setting_toggle(
                "Show tab hover preview",
                "Display floating preview info when hovering tabs.",
                self.config.tabs.show_tab_hover_preview,
                Message::SettingTabHoverPreview,
            ),
            Space::with_height(12),
            {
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
                                    background: Some(Background::Color(Color::from_rgb8(
                                        0x26, 0x2a, 0x36,
                                    ))),
                                    ..container::Style::default()
                                }
                            }),
                        );
                    }
                    let row_el = row![
                        iced::widget::image(ico)
                            .width(Length::Fixed(16.0))
                            .height(Length::Fixed(16.0)),
                        text(cp.name.clone()).size(13).color(TEXT_PRIMARY),
                        Space::with_width(Length::Fill),
                        button(text("Edit").size(11.5).color(TEXT_PRIMARY))
                            .on_press(Message::OpenEditContainerModal(cid_edit))
                            .padding([4, 10])
                            .style(|_, status| button::Style {
                                background: Some(Background::Color(if matches!(
                                    status,
                                    button::Status::Hovered
                                ) {
                                    ACCENT_SOFT
                                } else {
                                    Color::from_rgb8(0x22, 0x26, 0x33)
                                })),
                                border: Border {
                                    color: BORDER_SUBTLE,
                                    width: 1.0,
                                    radius: 999.0.into(),
                                },
                                ..button::Style::default()
                            }),
                        button(text("Delete").size(11.5).color(Color::from_rgb8(0xf8, 0x71, 0x71)))
                            .on_press(Message::DeleteContainer(cid_del))
                            .padding([4, 10])
                            .style(|_, status| button::Style {
                                background: Some(Background::Color(if matches!(
                                    status,
                                    button::Status::Hovered
                                ) {
                                    Color::from_rgba(0.937, 0.267, 0.267, 0.16)
                                } else {
                                    Color::from_rgb8(0x22, 0x26, 0x33)
                                })),
                                border: Border {
                                    color: BORDER_SUBTLE,
                                    width: 1.0,
                                    radius: 999.0.into(),
                                },
                                ..button::Style::default()
                            }),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center)
                    .padding([10, 12]);
                    cont_list = cont_list.push(row_el);
                }

                let list_box = container(cont_list).style(|_| container::Style {
                    background: Some(Background::Color(Color::from_rgb8(0x16, 0x19, 0x22))),
                    border: Border {
                        color: Color::from_rgb8(0x26, 0x2a, 0x36),
                        width: 1.0,
                        radius: 10.0.into(),
                    },
                    ..container::Style::default()
                });

                container(
                    column![
                        text("Containers").size(16).color(TEXT_PRIMARY),
                        text("Separate contexts by container so you can organize Personal, Work, Banking, and Shopping tabs.")
                            .size(12)
                            .color(TEXT_MUTED),
                        button(text("Add new container").size(12).color(TEXT_PRIMARY))
                            .on_press(Message::OpenAddContainerModal)
                            .padding([6, 14])
                            .style(|_, status| button::Style {
                                background: Some(Background::Color(if matches!(
                                    status,
                                    button::Status::Hovered
                                ) {
                                    ACCENT_SOFT
                                } else {
                                    Color::from_rgb8(0x22, 0x26, 0x33)
                                })),
                                border: Border {
                                    color: BORDER_SUBTLE,
                                    width: 1.0,
                                    radius: 999.0.into(),
                                },
                                ..button::Style::default()
                            }),
                        list_box,
                        iced::widget::checkbox(
                            "Select a container for each new tab",
                            self.config.tabs.select_container_on_new_tab,
                        )
                        .on_toggle(Message::SettingSelectContainerOnNewTab)
                        .size(16),
                        iced::widget::checkbox(
                            "Don't use containers for links opened from external apps",
                            self.config.tabs.exclude_external_links_from_containers,
                        )
                        .on_toggle(Message::SettingExcludeExternalContainers)
                        .size(16),
                    ]
                    .spacing(10)
                    .padding(16),
                )
                .width(Length::Fill)
                .style(|_| container::Style {
                    background: Some(Background::Color(BG_SURFACE)),
                    border: Border {
                        color: BORDER_SUBTLE,
                        width: 1.0,
                        radius: 12.0.into(),
                    },
                    ..container::Style::default()
                })
            },
        ]
        .spacing(10)
        .into()
    }

    fn view_settings_shortcuts(&self) -> Element<'_, Message> {
        let pairs: &[(&str, &str)] = &[
            ("New Tab", "Ctrl + T"),
            ("Close Active Tab", "Ctrl + W"),
            ("Focus Address Bar", "Ctrl + L"),
            ("Toggle Vertical Sidebar", "Ctrl + B"),
            ("Switch Vertical / Horizontal Tabs", "Ctrl + Shift + B"),
            ("Dock Sidebar Left / Right", "Ctrl + Alt + S"),
            ("Toggle Side-by-Side Split View", "Ctrl + Shift + S"),
            ("Bookmark Active Page", "Ctrl + D"),
            ("Bookmarks Drawer", "Ctrl + Shift + O"),
            ("History Drawer / Full History", "Ctrl + H / Ctrl + Shift + H"),
            ("Downloads Library", "Ctrl + J"),
            ("Developer Tools (DevTools)", "F12 / Ctrl + Shift + I"),
            ("Responsive Design Mode", "Ctrl + Shift + M"),
            ("Back / Forward", "Alt + ← / Alt + → / MB4 / MB5"),
            ("Reload Page", "F5 / Ctrl + R"),
        ];

        let mut list = column![].spacing(6);
        for &(action, keys) in pairs {
            list = list.push(
                container(
                    row![
                        text(action).size(13).color(TEXT_PRIMARY),
                        Space::with_width(Length::Fill),
                        container(text(keys).size(11.5).color(ACCENT))
                            .padding([4, 10])
                            .style(|_| container::Style {
                                background: Some(Background::Color(ACCENT_SOFT)),
                                border: Border {
                                    radius: 6.0.into(),
                                    ..Border::default()
                                },
                                ..container::Style::default()
                            }),
                    ]
                    .align_y(Alignment::Center),
                )
                .padding([8, 14])
                .width(Length::Fill)
                .style(|_| container::Style {
                    background: Some(Background::Color(BG_SURFACE)),
                    border: Border {
                        radius: 8.0.into(),
                        ..Border::default()
                    },
                    ..container::Style::default()
                }),
            );
        }

        column![
            text("Keyboard Shortcuts").size(22).color(TEXT_PRIMARY),
            text("Power-user navigation and developer shortcuts built into Shoclaw.")
                .size(12.5)
                .color(TEXT_MUTED),
            Space::with_height(6),
            list,
        ]
        .spacing(10)
        .into()
    }
}
