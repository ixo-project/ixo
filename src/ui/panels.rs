use std::path::Path;

use iced::widget::{
    button, checkbox, column, container, image, mouse_area, row, rule, scrollable, text,
    text_editor, text_input, Space,
};
use iced::{Alignment, Background, Border, Color, Element, Length};

use crate::storage::{format_bytes, DownloadEntry, DownloadStatus};
use crate::ui::app::{
    ActiveDrawer, ChromeContextMenu, Message, IxoApp, ACCENT_SOFT,
};
use crate::ui::loading::PopoverArrow;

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
        DownloadStatus::Paused => {
            if dl.total_bytes > 0 {
                let pct = ((dl.received_bytes as f64 / dl.total_bytes as f64) * 100.0).min(100.0);
                format!(
                    "Paused · {} / {} ({:.0}%)",
                    format_bytes(dl.received_bytes),
                    format_bytes(dl.total_bytes),
                    pct
                )
            } else {
                "Paused".to_string()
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

impl IxoApp {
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
            ActiveDrawer::Scratchpad => self.view_scratchpad_drawer_inner(),
            ActiveDrawer::Ai => self.view_ai_drawer_inner(),
            ActiveDrawer::Reminders => self.view_reminders_drawer_inner(),
            ActiveDrawer::WebPanel(idx) => self.view_web_panel_drawer_inner(idx),
            ActiveDrawer::AddWebPanel => self.view_add_web_panel_drawer_inner(),
            ActiveDrawer::None => Space::new().width(Length::Fill).height(Length::Fill).into(),
        };

        let p = self.palette();
        Some(
            container(inner)
                .width(Length::Fixed(self.drawer_width))
                .height(Length::Fill)
                .clip(true)
                .style(move |_| container::Style {
                    background: Some(Background::Color(p.chrome)),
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

    fn view_ai_drawer_inner(&self) -> Element<'_, Message> {
        let p = self.palette();
        let accent = self.ui_accent();
        let preset = crate::browser::ai::preset_for(&self.config.ai.provider);
        let model_name = crate::browser::ai::resolved_model(&self.config.ai);
        let ready = self.config.ai.enabled && (!preset.requires_api_key || self.ai_key_saved);

        let subtitle = if model_name.trim().is_empty() {
            preset.label.to_string()
        } else {
            format!("{} · {}", preset.label, model_name)
        };

        let mut header_row = row![
            image(self.icons.ai.clone())
                .width(Length::Fixed(16.0))
                .height(Length::Fixed(16.0)),
            column![
                text("Ixo AI").size(14.5).color(p.text),
                text(subtitle).size(11).color(p.text_muted),
            ]
            .spacing(1),
            Space::new().width(Length::Fill),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        if ready && !self.ai_messages.is_empty() {
            header_row = header_row.push(
                button(text("Clear").size(11.5).color(p.text_muted))
                    .on_press(Message::AiClearChat)
                    .padding([4, 8])
                    .style(move |_, st| button::Style {
                        background: Some(Background::Color(
                            if matches!(st, button::Status::Hovered) {
                                p.card_hover
                            } else {
                                Color::TRANSPARENT
                            },
                        )),
                        border: Border {
                            radius: 6.0.into(),
                            ..Border::default()
                        },
                        ..button::Style::default()
                    }),
            );
        }

        header_row = header_row
            .push(
                button(text("Setup").size(11.5).color(accent))
                    .on_press(Message::AiOpenSettings)
                    .padding([4, 8])
                    .style(move |_, st| button::Style {
                        background: Some(Background::Color(
                            if matches!(st, button::Status::Hovered) {
                                Color::from_rgba(accent.r, accent.g, accent.b, 0.14)
                            } else {
                                Color::TRANSPARENT
                            },
                        )),
                        border: Border {
                            radius: 6.0.into(),
                            ..Border::default()
                        },
                        ..button::Style::default()
                    }),
            )
            .push(Self::svg_btn(
                self.icons.close_tab.clone(),
                13.0,
                Message::ToggleAiDrawer,
                true,
            ));

        if !ready {
            let setup_body = column![
                Space::new().height(12),
                text("Bring your own AI — 0 MB idle RAM")
                    .size(14.5)
                    .color(p.text),
                text("Connect Google Gemini (free tier), Groq, OpenRouter, OpenAI, DeepSeek, or local Ollama. API keys stay encrypted in your AES-256-GCM vault; nothing is sent until you ask.")
                    .size(12)
                    .color(p.text_muted),
                Space::new().height(6),
                button(
                    container(text("Configure in Settings").size(12.5).color(Color::WHITE))
                        .width(Length::Fill)
                        .align_x(Alignment::Center),
                )
                .on_press(Message::AiOpenSettings)
                .padding([9, 14])
                .width(Length::Fill)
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
                button(
                    container(text("Use Local Ollama").size(12.5).color(p.text))
                        .width(Length::Fill)
                        .align_x(Alignment::Center),
                )
                .on_press(Message::AiQuickEnableOllama)
                .padding([9, 14])
                .width(Length::Fill)
                .style(move |_, st| button::Style {
                    background: Some(Background::Color(if matches!(st, button::Status::Hovered) {
                        p.card_hover
                    } else {
                        p.card
                    })),
                    border: Border {
                        color: p.border,
                        width: 1.0,
                        radius: 8.0.into(),
                    },
                    ..button::Style::default()
                }),
                Space::new().height(4),
                container(
                    column![
                        text("New to AI keys? Google Gemini has a free tier (no credit card).")
                            .size(11.5)
                            .color(p.text_muted),
                        button(text("Open Google AI Studio ↗").size(11.5).color(accent))
                            .on_press(Message::AiOpenSetupUrl(
                                "https://aistudio.google.com/apikey".to_string(),
                            ))
                            .padding([4, 0])
                            .style(|_, _| button::Style::default()),
                    ]
                    .spacing(4),
                )
                .padding([10, 12])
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
            ]
            .spacing(8);

            return container(
                column![header_row, rule::horizontal(1), setup_body]
                    .spacing(12)
                    .height(Length::Fill),
            )
            .padding(14)
            .width(Length::Fill)
            .height(Length::Fill)
            .into();
        }

        // Quick Skills strip (/tldr, /explain, /email, /translate)
        let mut skill_row = row![].spacing(6).align_y(Alignment::Center);
        for sk in crate::browser::ai::builtin_skills() {
            let cmd = sk.command.clone();
            skill_row = skill_row.push(
                button(text(sk.label).size(11.5).color(p.text))
                    .on_press(Message::AiRunSkill(cmd))
                    .padding([4, 9])
                    .style(move |_, st| button::Style {
                        background: Some(Background::Color(if matches!(st, button::Status::Hovered) {
                            Color::from_rgba(accent.r, accent.g, accent.b, 0.16)
                        } else {
                            p.card
                        })),
                        border: Border {
                            color: p.border,
                            width: 1.0,
                            radius: 99.0.into(),
                        },
                        ..button::Style::default()
                    }),
            );
        }

        // Page context toggle + optional multi-tab pills (up to 2 extra live web tabs)
        let include_row = row![
            checkbox(self.config.ai.include_page_context)
                .label("Include active page")
                .on_toggle(Message::AiToggleIncludePage)
                .size(14)
                .text_size(11.5)
                .style(Self::themed_checkbox_style(accent, p.is_light)),
            Space::new().width(Length::Fill),
            text(if self.ai_extra_tab_ids.is_empty() {
                "1 tab".to_string()
            } else {
                format!("{} tabs", 1 + self.ai_extra_tab_ids.len())
            })
            .size(11)
            .color(p.text_muted),
        ]
        .align_y(Alignment::Center);

        let mut context_col = column![include_row].spacing(6);
        if self.config.ai.include_page_context {
            let active_id = self.tabs.active_tab_id;
            let other_live: Vec<(u64, String)> = self
                .tabs
                .tabs
                .iter()
                .filter(|t| {
                    Some(t.id) != active_id && t.webview.is_some() && !crate::ui::app::is_internal_page(&t.url)
                })
                .take(4)
                .map(|t| {
                    let short: String = t.title.chars().take(18).collect();
                    (t.id, short)
                })
                .collect();
            if !other_live.is_empty() {
                let mut tabs_row = row![text("+ Compare:").size(10.5).color(p.text_muted)]
                    .spacing(4)
                    .align_y(Alignment::Center);
                for (tid, label) in other_live {
                    let selected = self.ai_extra_tab_ids.contains(&tid);
                    tabs_row = tabs_row.push(
                        button(text(label).size(10.5).color(if selected {
                            Color::WHITE
                        } else {
                            p.text_muted
                        }))
                        .on_press(Message::AiToggleExtraTab(tid))
                        .padding([2, 7])
                        .style(move |_, _| button::Style {
                            background: Some(Background::Color(if selected {
                                accent
                            } else {
                                p.card
                            })),
                            border: Border {
                                color: if selected { accent } else { p.border },
                                width: 1.0,
                                radius: 99.0.into(),
                            },
                            ..button::Style::default()
                        }),
                    );
                }
                context_col = context_col.push(tabs_row.wrap());
            }
        }

        // Chat transcript
        let mut msg_col = column![].spacing(10).width(Length::Fill);
        if self.ai_messages.is_empty() && !self.ai_loading {
            msg_col = msg_col.push(
                container(
                    text("Ask anything about the current page, or click Summarize / Explain / Draft Reply / Translate above.")
                        .size(12)
                        .color(p.text_muted),
                )
                .padding([12, 4]),
            );
        }
        for msg in &self.ai_messages {
            let is_user = msg.role == "user";
            let bubble = container(
                column![
                    text(if is_user { "You" } else { "Ixo AI" })
                        .size(10.5)
                        .color(if is_user { accent } else { p.text_muted }),
                    text(msg.content.clone()).size(12.5).color(p.text),
                ]
                .spacing(4),
            )
            .padding([9, 11])
            .width(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(if is_user {
                    Color::from_rgba(accent.r, accent.g, accent.b, 0.11)
                } else {
                    p.card
                })),
                border: Border {
                    color: if is_user {
                        Color::from_rgba(accent.r, accent.g, accent.b, 0.25)
                    } else {
                        p.border
                    },
                    width: 1.0,
                    radius: 10.0.into(),
                },
                ..container::Style::default()
            });
            msg_col = msg_col.push(bubble);
        }
        if self.ai_loading {
            msg_col = msg_col.push(
                container(text("Thinking…").size(12).color(p.text_muted)).padding([6, 4]),
            );
        }
        if let Some(ref err) = self.ai_error {
            msg_col = msg_col.push(
                container(text(err.clone()).size(12).color(Color::from_rgb(0.95, 0.45, 0.45)))
                    .padding([8, 10])
                    .width(Length::Fill)
                    .style(move |_| container::Style {
                        background: Some(Background::Color(Color::from_rgba(0.95, 0.28, 0.28, 0.10))),
                        border: Border {
                            color: Color::from_rgba(0.95, 0.28, 0.28, 0.35),
                            width: 1.0,
                            radius: 8.0.into(),
                        },
                        ..container::Style::default()
                    }),
            );
        }

        let chat_scroll = crate::ui::viewport::boost_scrollable(
            scrollable(msg_col).height(Length::Fill).width(Length::Fill),
        );

        let input_row = row![
            text_input("Ask about this page or type /tldr…", &self.ai_input)
                .on_input(Message::AiInputChanged)
                .on_submit(Message::AiSendPrompt)
                .padding([8, 10])
                .size(12.5)
                .width(Length::Fill)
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
            button(text(if self.ai_loading { "…" } else { "Send" }).size(12.5).color(Color::WHITE))
                .on_press(Message::AiSendPrompt)
                .padding([8, 12])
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
        ]
        .spacing(6)
        .align_y(Alignment::Center);

        let mut main_col = column![header_row, rule::horizontal(1)]
            .spacing(10)
            .height(Length::Fill);

        if !self.missed_reminders.is_empty() {
            let count = self.missed_reminders.len();
            main_col = main_col.push(
                container(
                    row![
                        text(format!("Missed {count} reminder(s)"))
                            .size(11.5)
                            .color(accent),
                        Space::new().width(Length::Fill),
                        button(text("View").size(11).color(accent))
                            .on_press(Message::OpenRemindersDrawer)
                            .padding([2, 7])
                            .style(move |_, _| button::Style {
                                background: Some(Background::Color(Color::from_rgba(
                                    accent.r, accent.g, accent.b, 0.14,
                                ))),
                                border: Border {
                                    radius: 6.0.into(),
                                    ..Border::default()
                                },
                                ..button::Style::default()
                            }),
                        button(text("×").size(11.5).color(p.text_muted))
                            .on_press(Message::ReminderDismissMissed)
                            .padding([2, 6])
                            .style(|_, _| button::Style::default()),
                    ]
                    .spacing(4)
                    .align_y(Alignment::Center),
                )
                .padding([6, 10])
                .width(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(Color::from_rgba(
                        accent.r, accent.g, accent.b, 0.08,
                    ))),
                    border: Border {
                        color: Color::from_rgba(accent.r, accent.g, accent.b, 0.25),
                        width: 1.0,
                        radius: 8.0.into(),
                    },
                    ..container::Style::default()
                }),
            );
        }

        main_col = main_col
            .push(skill_row.wrap())
            .push(context_col)
            .push(chat_scroll)
            .push(input_row);

        container(main_col)
            .padding(14)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn view_reminders_drawer_inner(&self) -> Element<'_, Message> {
        let p = self.palette();
        let accent = self.ui_accent();
        let now_local = chrono::Local::now();
        let pending = self.reminders.pending_count();
        let subtitle = if pending == 0 {
            "All caught up".to_string()
        } else if pending == 1 {
            "1 pending".to_string()
        } else {
            format!("{pending} pending")
        };

        let header = row![
            image(self.icons.reminders.clone())
                .width(Length::Fixed(16.0))
                .height(Length::Fixed(16.0)),
            column![
                text("Reminders").size(14.5).color(p.text),
                text(subtitle).size(11).color(p.text_muted),
            ]
            .spacing(1),
            Space::new().width(Length::Fill),
            Self::svg_btn(
                self.icons.close_tab.clone(),
                13.0,
                Message::ToggleRemindersDrawer,
                true,
            ),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        let mut root = column![header, rule::horizontal(1)]
            .spacing(10)
            .height(Length::Fill)
            .width(Length::Fill);

        // Missed reminders banner (from startup when Ixo was closed)
        if !self.missed_reminders.is_empty() {
            let mut missed_list = column![
                row![
                    text(format!("Missed while Ixo was closed ({})", self.missed_reminders.len()))
                        .size(11.5)
                        .color(accent),
                    Space::new().width(Length::Fill),
                    button(text("Dismiss").size(11).color(p.text_muted))
                        .on_press(Message::ReminderDismissMissed)
                        .padding([2, 6])
                        .style(|_, _| button::Style::default()),
                ]
                .align_y(Alignment::Center)
            ]
            .spacing(4);
            for m in &self.missed_reminders {
                missed_list = missed_list.push(
                    text(format!(
                        "• {} ({})",
                        m.title,
                        crate::storage::reminders::format_due_label(m.due_at, now_local)
                    ))
                    .size(11.5)
                    .color(p.text),
                );
            }
            root = root.push(
                container(missed_list)
                    .padding([8, 10])
                    .width(Length::Fill)
                    .style(move |_| container::Style {
                        background: Some(Background::Color(Color::from_rgba(
                            accent.r, accent.g, accent.b, 0.10,
                        ))),
                        border: Border {
                            color: Color::from_rgba(accent.r, accent.g, accent.b, 0.30),
                            width: 1.0,
                            radius: 8.0.into(),
                        },
                        ..container::Style::default()
                    }),
            );
        }

        // Repeat selector pills
        let mut repeat_row = row![text("Repeat:").size(11).color(p.text_muted)]
            .spacing(5)
            .align_y(Alignment::Center);
        for (val, label) in [("none", "Once"), ("daily", "Daily"), ("weekly", "Weekly")] {
            let active = self.reminder_repeat == val;
            let val_s = val.to_string();
            repeat_row = repeat_row.push(
                button(
                    text(label)
                        .size(11)
                        .color(if active { Color::WHITE } else { p.text_muted }),
                )
                .on_press(Message::ReminderRepeatChanged(val_s))
                .padding([3, 8])
                .style(move |_, _| button::Style {
                    background: Some(Background::Color(if active { accent } else { p.card })),
                    border: Border {
                        color: if active { accent } else { p.border },
                        width: 1.0,
                        radius: 99.0.into(),
                    },
                    ..button::Style::default()
                }),
            );
        }

        let ntfy_active = !crate::storage::reminders::sanitize_ntfy_topic(&self.config.ai.ntfy_topic)
            .is_empty();
        let sync_hint = match (self.gcal_connected, ntfy_active) {
            (true, true) => "Google Calendar + ntfy.sh auto-sync active",
            (true, false) => "Google Calendar auto-sync active",
            (false, true) => "Phone push: ntfy.sh active · Connect GCal in Settings",
            (false, false) => "Local SQLite · Set GCal or ntfy.sh in AI Settings for phone sync",
        };

        let input_style = move |_: &iced::Theme, status: text_input::Status| text_input::Style {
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
        };

        let add_form = container(
            column![
                text_input("Remind me to…", &self.reminder_title_input)
                    .on_input(Message::ReminderTitleChanged)
                    .on_submit(Message::ReminderAdd)
                    .padding([7, 9])
                    .size(12.5)
                    .style(input_style),
                row![
                    text_input("15m, 18:30, or YYYY-MM-DD HH:MM", &self.reminder_when_input)
                        .on_input(Message::ReminderWhenChanged)
                        .on_submit(Message::ReminderAdd)
                        .padding([7, 9])
                        .size(12)
                        .width(Length::Fill)
                        .style(input_style),
                    button(text("Add").size(12).color(Color::WHITE))
                        .on_press(Message::ReminderAdd)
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
                ]
                .spacing(6)
                .align_y(Alignment::Center),
                repeat_row,
                checkbox(self.reminder_attach_tab)
                    .label("Attach current tab link")
                    .on_toggle(Message::ReminderToggleAttachTab)
                    .size(14)
                    .text_size(11.5)
                    .style(Self::themed_checkbox_style(accent, p.is_light)),
                if self.gcal_connected {
                    text(sync_hint)
                        .size(10.5)
                        .color(Color::from_rgb(0.32, 0.82, 0.54))
                        .into()
                } else {
                    Element::from(
                        button(
                            row![
                                text("Phone sync not set · Connect Google Calendar")
                                    .size(10.5)
                                    .color(accent),
                                Space::new().width(Length::Fill),
                                text("→").size(11).color(accent),
                            ]
                            .align_y(Alignment::Center),
                        )
                        .on_press(Message::AiOpenSettings)
                        .padding([5, 8])
                        .width(Length::Fill)
                        .style(move |_, st| button::Style {
                            background: Some(Background::Color(
                                if matches!(st, button::Status::Hovered) {
                                    Color::from_rgba(accent.r, accent.g, accent.b, 0.16)
                                } else {
                                    Color::from_rgba(accent.r, accent.g, accent.b, 0.08)
                                },
                            )),
                            border: Border {
                                color: Color::from_rgba(accent.r, accent.g, accent.b, 0.28),
                                width: 1.0,
                                radius: 7.0.into(),
                            },
                            ..button::Style::default()
                        }),
                    )
                },
            ]
            .spacing(7),
        )
        .padding(10)
        .width(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(p.card)),
            border: Border {
                color: p.border,
                width: 1.0,
                radius: 10.0.into(),
            },
            ..container::Style::default()
        });

        root = root.push(add_form);

        if let Some(ref st) = self.reminder_status {
            root = root.push(text(st.clone()).size(11.5).color(accent));
        }

        // Reminders list
        let mut list_col = column![].spacing(8).width(Length::Fill);
        if self.reminders.entries.is_empty() {
            list_col = list_col.push(
                container(
                    text("No reminders yet. Add one above — fires as a native desktop notification with zero background server.")
                        .size(12)
                        .color(p.text_muted),
                )
                .padding([10, 4]),
            );
        }

        for entry in &self.reminders.entries {
            let due_str = crate::storage::reminders::format_due_label(entry.due_at, now_local);
            let meta = if entry.repeat != "none" {
                format!("{due_str} · {}", entry.repeat)
            } else {
                due_str
            };
            let id = entry.id;
            let done = entry.done;

            let mut action_row = row![].spacing(6).align_y(Alignment::Center);
            if !entry.tab_url.is_empty() {
                let url = entry.tab_url.clone();
                let host_label = crate::filter::extract_host_lower(&url)
                    .map(|h| {
                        let short: String = h.chars().take(18).collect();
                        format!("Open {short} ↗")
                    })
                    .unwrap_or_else(|| "Open attached link ↗".to_string());
                action_row = action_row.push(
                    button(text(host_label).size(10.5).color(accent))
                        .on_press(Message::ReminderOpenUrl(url))
                        .padding([3, 7])
                        .style(move |_, st| button::Style {
                            background: Some(Background::Color(
                                if matches!(st, button::Status::Hovered) {
                                    Color::from_rgba(accent.r, accent.g, accent.b, 0.16)
                                } else {
                                    Color::from_rgba(accent.r, accent.g, accent.b, 0.08)
                                },
                            )),
                            border: Border {
                                radius: 6.0.into(),
                                ..Border::default()
                            },
                            ..button::Style::default()
                        }),
                );
            }
            if !self.gcal_connected {
                action_row = action_row.push(
                    button(text("Add to Google Calendar").size(10.5).color(p.text_muted))
                        .on_press(Message::ReminderOpenGcal(id))
                        .padding([3, 7])
                        .style(move |_, st| button::Style {
                            background: Some(Background::Color(
                                if matches!(st, button::Status::Hovered) {
                                    p.card_hover
                                } else {
                                    Color::TRANSPARENT
                                },
                            )),
                            border: Border {
                                color: p.border,
                                width: 1.0,
                                radius: 6.0.into(),
                            },
                            ..button::Style::default()
                        }),
                );
            }
            action_row = action_row.push(
                button(text("Export (.ics)").size(10.5).color(p.text_muted))
                    .on_press(Message::ReminderExportIcs(id))
                    .padding([3, 7])
                    .style(move |_, st| button::Style {
                        background: Some(Background::Color(
                            if matches!(st, button::Status::Hovered) {
                                p.card_hover
                            } else {
                                Color::TRANSPARENT
                            },
                        )),
                        border: Border {
                            color: p.border,
                            width: 1.0,
                            radius: 6.0.into(),
                        },
                        ..button::Style::default()
                    }),
            );

            let top_row = row![
                checkbox(done)
                    .on_toggle(move |_| Message::ReminderToggleDone(id))
                    .size(15)
                    .style(Self::themed_checkbox_style(accent, p.is_light)),
                column![
                    text(entry.title.clone())
                        .size(12.5)
                        .color(if done { p.text_muted } else { p.text }),
                    text(meta).size(10.5).color(p.text_muted),
                ]
                .spacing(2)
                .width(Length::Fill),
                button(text("×").size(12).color(p.text_muted))
                    .on_press(Message::ReminderDelete(id))
                    .padding([2, 6])
                    .style(move |_, st| button::Style {
                        background: Some(Background::Color(
                            if matches!(st, button::Status::Hovered) {
                                p.card_hover
                            } else {
                                Color::TRANSPARENT
                            },
                        )),
                        border: Border {
                            radius: 5.0.into(),
                            ..Border::default()
                        },
                        ..button::Style::default()
                    }),
            ]
            .spacing(8)
            .align_y(Alignment::Center);

            let card = container(
                column![top_row, action_row.wrap()].spacing(6),
            )
            .padding([8, 10])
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

            list_col = list_col.push(card);
        }

        let scroll = crate::ui::viewport::boost_scrollable(
            scrollable(list_col).height(Length::Fill).width(Length::Fill),
        );
        root = root.push(scroll);

        container(root)
            .padding(14)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn view_customize_drawer_inner(&self) -> Element<'_, Message> {
        let is_vert = self.config.tabs.tab_layout == crate::config::TabLayout::Vertical;
        let is_hidden = self.layout.mode == crate::config::SidebarMode::Hidden;

        let p = self.palette();
        let accent = self.ui_accent();
        let tool_row = |ico: image::Handle, label: &'static str, val: bool, msg: fn(bool) -> Message| {
            row![
                checkbox(val)
                    .on_toggle(msg)
                    .size(16)
                    .style(Self::themed_checkbox_style(accent, p.is_light)),
                image(ico).width(Length::Fixed(16.0)).height(Length::Fixed(16.0)),
                text(label).size(13).color(p.text),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
        };

        column![
            row![
                text("Customize sidebar").size(14).color(p.text),
                Space::new().width(Length::Fill),
                Self::svg_btn(self.icons.close.clone(), 12.0, Message::CloseDrawer, true),
            ]
            .align_y(Alignment::Center),
            Space::new().height(4),
            text("Settings").size(12.5).color(p.text_muted),
            checkbox(is_vert).label("Vertical tabs")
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
                .style(Self::themed_checkbox_style(accent, p.is_light)),
            container(
                column![
                    checkbox(self.config.sidebar.expand_on_hover).label("Expand sidebar on hover")
                        .on_toggle(Message::SettingSidebarHoverExpand)
                        .size(16)
                        .text_size(13)
                        .style(Self::themed_checkbox_style(accent, p.is_light)),
                    checkbox(is_hidden).label("Hide tabs and sidebar")
                        .on_toggle(Message::SettingSidebarHide)
                        .size(16)
                        .text_size(13)
                        .style(Self::themed_checkbox_style(accent, p.is_light)),
                ]
                .spacing(10),
            )
            .padding(iced::Padding {
                top: 0.0,
                left: 18.0,
                right: 0.0,
                bottom: 0.0,
            }),
            checkbox(self.config.sidebar.position_right).label("Move sidebar to the right")
                .on_toggle(Message::SettingSidebarRight)
                .size(16)
                .text_size(13)
                .style(Self::themed_checkbox_style(accent, p.is_light)),
            Space::new().height(10),
            text("Tools").size(12.5).color(p.text_muted),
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
            tool_row(
                self.icons.web_panels.clone(),
                "Web Panels",
                self.config.sidebar.show_web_panels,
                Message::SettingSidebarToolWebPanels,
            ),
            tool_row(
                self.icons.scratchpad.clone(),
                "Scratchpad",
                self.config.sidebar.show_scratchpad,
                Message::SettingSidebarToolScratchpad,
            ),
            tool_row(
                self.icons.ai.clone(),
                "AI Assistant",
                self.config.sidebar.show_ai,
                Message::SettingShowAi,
            ),
            tool_row(
                self.icons.reminders.clone(),
                "Reminders",
                self.config.sidebar.show_reminders,
                Message::SettingShowReminders,
            ),
            tool_row(
                self.icons.sliders.clone(),
                "Compact Tools Popup",
                self.config.sidebar.compact_tools_menu,
                Message::SettingSidebarCompactTools,
            ),
            tool_row(
                self.icons.ai.clone(),
                "Utilities in Topbar",
                self.config.sidebar.utilities_in_topbar,
                Message::SettingSidebarUtilitiesInTopbar,
            ),
            Space::new().height(Length::Fill),
            container(Space::new().width(Length::Fill).height(Length::Fixed(1.0))).style(move |_| container::Style {
                background: Some(Background::Color(p.divider)),
                ..container::Style::default()
            }),
            button(
                row![
                    image(self.icons.settings.clone())
                        .width(Length::Fixed(16.0))
                        .height(Length::Fixed(16.0)),
                    text("Manage Ixo settings").size(12.5).color(accent),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .on_press(Message::OpenInternalPage("ixo://settings".to_string()))
            .padding([8, 6])
            .width(Length::Fill)
            .style(move |_, status| button::Style {
                background: if matches!(status, button::Status::Hovered) {
                    Some(Background::Color(Color::from_rgba(accent.r, accent.g, accent.b, 0.14)))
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
        let p = self.palette();
        let accent = self.ui_accent();
        let q = self.history_search.trim().to_lowercase();
        let search = text_input("Search history...", &self.history_search)
            .on_input(Message::HistorySearchChanged)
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

        let cdp_host = crate::engine::devtools_host();
        let mut list = column![].spacing(2);
        let filtered: Vec<_> = self
            .history
            .entries
            .iter()
            .filter(|h| {
                !h.url.contains("chrome-devtools-frontend")
                    && !h.url.starts_with("devtools://")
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
                container(text("No browsing history yet.").size(12).color(p.text_muted))
                    .padding([12, 4]),
            );
        } else {
            let mut last_date = String::new();
            for h in filtered {
                if h.visited_date != last_date {
                    last_date = h.visited_date.clone();
                    list = list.push(
                        container(text(last_date.clone()).size(12).color(p.text_muted))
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
                            .color(p.text)
                            .wrapping(text::Wrapping::None),
                        Space::new().width(Length::Fill),
                        text(h.visited_at.clone()).size(11).color(p.text_muted),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .on_press(Message::OpenShortcut(u))
                .padding([7, 8])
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
                list = list.push(btn);
            }
        }

        column![
            row![
                text("History").size(14.5).color(p.text),
                Space::new().width(Length::Fill),
                Self::svg_btn(self.icons.close.clone(), 12.0, Message::CloseDrawer, true),
            ]
            .spacing(4)
            .align_y(Alignment::Center),
            search,
            crate::ui::viewport::boost_scrollable(
                scrollable(
                    container(list).padding(iced::Padding {
                        top: 0.0,
                        right: 14.0,
                        bottom: 0.0,
                        left: 0.0,
                    }),
                )
                .direction(Self::slim_scrollbar_dir())
                .style(Self::slim_scrollbar_style(p.is_light))
                .height(Length::Fill),
            ),
            button(
                container(text("Clear History").size(12).color(Color::from_rgb8(0xf8, 0x71, 0x71)))
                    .center_x(Length::Fill)
            )
            .on_press(Message::ClearHistory)
            .padding([7, 10])
            .width(Length::Fill)
            .style(move |_, status| button::Style {
                background: Some(Background::Color(if matches!(
                    status,
                    button::Status::Hovered
                ) {
                    Color::from_rgba(0.937, 0.267, 0.267, 0.16)
                } else {
                    p.card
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
        let p = self.palette();
        let accent = self.ui_accent();
        let locked = !self.config.privacy.primary_password_hash.is_empty() && !self.vault_unlocked;

        if locked {
            return column![
                row![
                    text("Passwords").size(15).color(p.text),
                    Space::new().width(Length::Fill),
                    Self::svg_btn(self.icons.close.clone(), 12.0, Message::CloseDrawer, true),
                ]
                .align_y(Alignment::Center),
                Space::new().height(24),
                text("Vault Locked").size(14).color(p.text),
                text("Enter your Primary Password to view saved logins.")
                    .size(12)
                    .color(p.text_muted),
                text_input("Primary password...", &self.vault_unlock_input)
                    .secure(true)
                    .on_input(Message::VaultUnlockInputChanged)
                    .on_submit(Message::UnlockVault)
                    .padding([8, 10])
                    .size(13),
                button(container(text("Unlock Vault").size(12.5).color(Color::BLACK)).center_x(Length::Fill))
                    .on_press(Message::UnlockVault)
                    .padding([8, 12])
                    .width(Length::Fill)
                    .style(move |_, status| Self::themed_accent_btn_style(accent, status, 8.0)),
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

        let mut list = column![].spacing(6);
        let filtered: Vec<_> = self
            .passwords
            .entries
            .iter()
            .filter(|pw| {
                q.is_empty()
                    || pw.origin.to_lowercase().contains(&q)
                    || pw.username.to_lowercase().contains(&q)
            })
            .collect();

        if filtered.is_empty() {
            list = list.push(
                container(text("No saved passwords yet.").size(12).color(p.text_muted))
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
                            text(host).size(12.5).color(p.text),
                            Space::new().width(Length::Fill),
                            Self::svg_btn(
                                self.icons.close_tab.clone(),
                                10.0,
                                Message::DeletePassword(id),
                                true
                            ),
                        ]
                        .align_y(Alignment::Center),
                        row![
                            text(entry.username.clone()).size(11.5).color(p.text_muted),
                            Space::new().width(Length::Fill),
                            button(text("Copy").size(10.5).color(accent))
                                .on_press(Message::CopyText(entry.username.clone()))
                                .padding([2, 6])
                                .style(|_, _| button::Style {
                                    background: None,
                                    ..button::Style::default()
                                }),
                        ]
                        .align_y(Alignment::Center),
                        row![
                            text(pw_text).size(11.5).color(p.text),
                            Space::new().width(Length::Fill),
                            button(text(if revealed { "Hide" } else { "Show" }).size(10.5).color(p.text_muted))
                                .on_press(Message::ToggleRevealPassword(id))
                                .padding([2, 5])
                                .style(|_, _| button::Style {
                                    background: None,
                                    ..button::Style::default()
                                }),
                            button(text("Copy").size(10.5).color(accent))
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
                .style(move |_| container::Style {
                    background: Some(Background::Color(p.surface)),
                    border: Border {
                        color: p.border,
                        width: 1.0,
                        radius: 8.0.into(),
                    },
                    ..container::Style::default()
                });
                list = list.push(card);
            }
        }

        let mut col = column![
            row![
                text("Passwords").size(15).color(p.text),
                Space::new().width(Length::Fill),
                button(text("+ Add").size(11.5).color(accent))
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
                        button(text("Gen").size(11).color(accent))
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
                    button(container(text("Save Login").size(12).color(Color::BLACK)).center_x(Length::Fill))
                        .on_press(Message::ConfirmAddPassword)
                        .padding([6, 10])
                        .width(Length::Fill)
                        .style(move |_, status| Self::themed_accent_btn_style(accent, status, 7.0)),
                ]
                .spacing(6),
            )
            .padding(8)
            .style(move |_| container::Style {
                background: Some(Background::Color(p.card)),
                border: Border {
                    color: p.border,
                    width: 1.0,
                    radius: 8.0.into(),
                },
                ..container::Style::default()
            });
            col = col.push(add_form);
        }

        col = col
            .push(crate::ui::viewport::boost_scrollable(
                scrollable(
                    container(list).padding(iced::Padding {
                        top: 0.0,
                        right: 12.0,
                        bottom: 0.0,
                        left: 0.0,
                    }),
                )
                .direction(Self::slim_scrollbar_dir())
                .style(Self::slim_scrollbar_style(p.is_light))
                .height(Length::Fill),
            ))
            .push(
            row![
                button(container(text("Import CSV").size(11.5).color(p.text)).center_x(Length::Fill))
                    .on_press(Message::ImportPasswordsCsv)
                    .padding([6, 8])
                    .width(Length::Fill)
                    .style(move |_, status| button::Style {
                        background: Some(Background::Color(if matches!(status, button::Status::Hovered) {
                            p.card_hover
                        } else {
                            p.pill_bg
                        })),
                        border: Border {
                            color: p.border,
                            width: 1.0,
                            radius: 7.0.into(),
                        },
                        ..button::Style::default()
                    }),
                button(container(text("Export CSV").size(11.5).color(p.text)).center_x(Length::Fill))
                    .on_press(Message::ExportPasswordsCsv)
                    .padding([6, 8])
                    .width(Length::Fill)
                    .style(move |_, status| button::Style {
                        background: Some(Background::Color(if matches!(status, button::Status::Hovered) {
                            p.card_hover
                        } else {
                            p.pill_bg
                        })),
                        border: Border {
                            color: p.border,
                            width: 1.0,
                            radius: 7.0.into(),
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
        let prog = if self.dl_pop_anim.is_some() {
            self.dl_pop_progress.clamp(0.0, 1.0)
        } else if self.downloads_popover_open {
            1.0
        } else {
            return None;
        };
        if prog <= 0.01 && !self.downloads_popover_open {
            return None;
        }
        let p = self.palette();
        let mut list = column![].spacing(6);
        if self.downloads.entries.is_empty() {
            list = list.push(
                container(text("No downloads yet.").size(12.5).color(p.text_muted)).padding([16, 8]),
            );
        } else {
            for dl in self.downloads.entries.iter().take(6) {
                list = list.push(self.view_download_row(dl, true));
            }
        }

        let pop_bg = Color::from_rgba(p.menu.r, p.menu.g, p.menu.b, prog);
        let pop_border = Color::from_rgba(p.border.r, p.border.g, p.border.b, prog);
        let pop_w = (self.window_width - 24.0).clamp(320.0, 384.0);

        let card = container(
            column![
                container(text("Downloads").size(13.5).color(p.text))
                    .padding([2, 4]),
                list,
                container(Space::new().width(Length::Fill).height(Length::Fixed(1.0))).style(move |_| container::Style {
                    background: Some(Background::Color(p.divider)),
                    ..container::Style::default()
                }),
                button(
                    container(
                        text("Show all downloads")
                            .size(12.5)
                            .color(p.text),
                    )
                    .center_x(Length::Fill)
                )
                .on_press(Message::OpenInternalPage("ixo://downloads".to_string()))
                .padding([8, 10])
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
            ]
            .spacing(10)
            .padding(12),
        )
        .width(Length::Fixed(pop_w))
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
            self.popover_horizontal_placement(pop_w, (self.window_width - 170.0).max(200.0));
        let top_y = (self.popover_top_y() - 10.0) + 10.0 * prog;
        let popover_with_arrow = column![
            container(PopoverArrow::up(pop_bg, pop_border))
                .width(Length::Fixed(pop_w))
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

    pub(super) fn view_download_row<'a>(
        &'a self,
        dl: &'a DownloadEntry,
        compact: bool,
    ) -> Element<'a, Message> {
        let p = self.palette();
        let accent = self.ui_accent();
        let icon_img = crate::ui::file_icons::view_download_file_icon(&dl.filename, &dl.url);

        let max_chars = if compact { 26 } else { 54 };
        let fname = if dl.filename.chars().count() > max_chars {
            format!(
                "{}…",
                dl.filename
                    .chars()
                    .take(max_chars.saturating_sub(1))
                    .collect::<String>()
            )
        } else {
            dl.filename.clone()
        };
        let status_txt = dl_status_line(dl);
        let mut info_col = column![text(fname)
            .size(13)
            .color(p.text)
            .wrapping(iced::widget::text::Wrapping::None)]
        .spacing(5)
        .width(Length::Fill);

        if matches!(dl.status, DownloadStatus::InProgress | DownloadStatus::Paused)
            && dl.total_bytes > 0
        {
            let fill_color = if dl.status == DownloadStatus::Paused {
                p.text_muted
            } else {
                accent
            };
            if dl.is_turbo && !dl.segment_progress.is_empty() {
                let mut seg_row = row![].spacing(2).width(Length::Fill);
                for &frac in &dl.segment_progress {
                    let pct = (frac * 100.0).clamp(0.0, 100.0).round() as u16;
                    let rem = 100u16.saturating_sub(pct);
                    let mut mini = row![].width(Length::Fill);
                    if pct > 0 {
                        mini = mini.push(
                            container(Space::new().width(Length::Fill).height(Length::Fixed(4.0)))
                                .width(Length::FillPortion(pct))
                                .style(move |_| container::Style {
                                    background: Some(Background::Color(fill_color)),
                                    border: Border {
                                        radius: 2.0.into(),
                                        ..Border::default()
                                    },
                                    ..container::Style::default()
                                }),
                        );
                    }
                    if rem > 0 {
                        mini = mini.push(Space::new().width(Length::FillPortion(rem)));
                    }
                    let seg_bar = container(mini)
                        .width(Length::Fill)
                        .height(Length::Fixed(4.0))
                        .style(move |_| container::Style {
                            background: Some(Background::Color(p.border)),
                            border: Border {
                                radius: 2.0.into(),
                                ..Border::default()
                            },
                            ..container::Style::default()
                        });
                    seg_row = seg_row.push(seg_bar);
                }
                info_col = info_col.push(seg_row);
            } else {
                let pct = ((dl.received_bytes as f64 / dl.total_bytes as f64) * 100.0)
                    .clamp(1.0, 100.0)
                    .round() as u16;
                let rem = 100u16.saturating_sub(pct);
                let mut track_row =
                    row![container(Space::new().width(Length::Fill).height(Length::Fixed(4.0)))
                        .width(Length::FillPortion(pct))
                        .style(move |_| container::Style {
                            background: Some(Background::Color(fill_color)),
                            border: Border {
                                radius: 2.0.into(),
                                ..Border::default()
                            },
                            ..container::Style::default()
                        })];
                if rem > 0 {
                    track_row = track_row.push(Space::new().width(Length::FillPortion(rem)));
                }
                let bar = container(track_row)
                    .width(Length::Fill)
                    .height(Length::Fixed(4.0))
                    .style(move |_| container::Style {
                        background: Some(Background::Color(p.border)),
                        border: Border {
                            radius: 2.0.into(),
                            ..Border::default()
                        },
                        ..container::Style::default()
                    });
                info_col = info_col.push(bar);
            }
        }

        let mut meta_row = row![text(status_txt)
            .size(11.5)
            .color(p.text_muted)
            .wrapping(iced::widget::text::Wrapping::None)]
        .spacing(6)
        .align_y(Alignment::Center);
        if dl.is_turbo
            && dl.turbo_segments > 0
            && matches!(dl.status, DownloadStatus::InProgress | DownloadStatus::Paused)
        {
            let chip_txt = if compact {
                format!("{}×", dl.turbo_segments)
            } else {
                format!("{}× streams", dl.turbo_segments)
            };
            meta_row = meta_row.push(
                container(
                    text(chip_txt)
                        .size(10.0)
                        .color(accent)
                        .wrapping(iced::widget::text::Wrapping::None),
                )
                .padding([1, 5])
                .style(move |_| container::Style {
                    background: Some(Background::Color(Color::from_rgba(
                        accent.r, accent.g, accent.b, 0.12,
                    ))),
                    border: Border {
                        radius: 4.0.into(),
                        ..Border::default()
                    },
                    ..container::Style::default()
                }),
            );
        }
        info_col = info_col.push(meta_row);
        if let Some(scan) = self.download_scans.get(&dl.id) {
            use crate::browser::download_scan::ScanState;
            if let Some(line) = crate::browser::download_scan::summary(&scan.state) {
                let color = match scan.state {
                    ScanState::Dangerous { .. } => Color::from_rgb(0.92, 0.33, 0.30),
                    ScanState::Suspicious { .. } | ScanState::Unknown | ScanState::RiskyType => {
                        Color::from_rgb(0.95, 0.68, 0.25)
                    }
                    ScanState::Clean { .. } => Color::from_rgb(0.35, 0.78, 0.48),
                    _ => p.text_muted,
                };
                let mut scan_row = row![text(line).size(11.0).color(color)]
                    .spacing(8)
                    .align_y(Alignment::Center);
                if scan.report_url().is_some()
                    && matches!(
                        scan.state,
                        ScanState::Dangerous { .. }
                            | ScanState::Suspicious { .. }
                            | ScanState::Clean { .. }
                    )
                {
                    scan_row = scan_row.push(
                        button(text("Report").size(11.0).color(accent))
                            .on_press(Message::OpenDownloadScanReport(dl.id))
                            .padding(0)
                            .style(|_, _| button::Style::default()),
                    );
                }
                info_col = info_col.push(scan_row);
            }
        }

        let dl_id = dl.id;
        let dl_path = dl.destination.clone();
        let dl_url = dl.url.clone();

        let action_btn: Element<'_, Message> = match dl.status {
            DownloadStatus::InProgress => {
                let mut btns = row![].spacing(4).align_y(Alignment::Center);
                btns = btns.push(
                    button(
                        container(text("||").size(10.5).color(p.text))
                            .width(Length::Fill)
                            .height(Length::Fill)
                            .center_x(Length::Fill)
                            .center_y(Length::Fill),
                    )
                    .on_press(Message::PauseDownload(dl_id))
                    .padding(0)
                    .width(Length::Fixed(28.0))
                    .height(Length::Fixed(28.0))
                    .style(move |_, status| button::Style {
                        background: if matches!(status, button::Status::Hovered) {
                            Some(Background::Color(p.card_hover))
                        } else {
                            None
                        },
                        border: Border {
                            radius: 7.0.into(),
                            ..Border::default()
                        },
                        ..button::Style::default()
                    }),
                );
                btns = btns.push(Self::svg_btn(
                    self.icons.close.clone(),
                    12.0,
                    Message::CancelDownload(dl_id),
                    true,
                ));
                btns.into()
            }
            DownloadStatus::Paused => row![
                button(
                    container(text("▶").size(11.0).color(accent))
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .center_x(Length::Fill)
                        .center_y(Length::Fill),
                )
                .on_press(Message::ResumeDownload(dl_id))
                .padding(0)
                .width(Length::Fixed(28.0))
                .height(Length::Fixed(28.0))
                .style(move |_, status| button::Style {
                    background: if matches!(status, button::Status::Hovered) {
                        Some(Background::Color(p.card_hover))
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
                    self.icons.close.clone(),
                    12.0,
                    Message::CancelDownload(dl_id),
                    true,
                ),
            ]
            .spacing(4)
            .align_y(Alignment::Center)
            .into(),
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
            .style(move |_, status| button::Style {
                background: if matches!(status, button::Status::Hovered) {
                    Some(Background::Color(p.card_hover))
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
            action_btn,
        ]
        .spacing(4)
        .align_y(Alignment::Center);

        mouse_area(
            container(row_content)
                .width(Length::Fill)
                .padding([2, 4])
                .style(move |_| container::Style {
                    background: Some(Background::Color(p.card)),
                    border: Border {
                        color: p.border,
                        width: 1.0,
                        radius: 8.0.into(),
                    },
                    ..container::Style::default()
                }),
        )
        .on_right_press(Message::OpenDownloadMenu(dl_id))
        .into()
    }

    /// Full-page internal Downloads Library (`ixo://downloads`).
    pub(super) fn view_downloads_page(&self) -> Element<'_, Message> {
        let p = self.palette();
        let mut list = column![].spacing(8);
        if self.downloads.entries.is_empty() {
            list = list.push(
                container(text("No downloads yet.").size(14).color(p.text_muted)).padding(24),
            );
        } else {
            for dl in &self.downloads.entries {
                list = list.push(self.view_download_row(dl, false));
            }
        }

        let accent = self.ui_accent();
        let has_clearable = self.downloads.entries.iter().any(|e| {
            !matches!(
                e.status,
                DownloadStatus::InProgress | DownloadStatus::Paused
            )
        });
        let open_folder_btn = button(text("Open Downloads Folder").size(12.5).color(p.text))
            .on_press(Message::OpenDownloadsFolder)
            .padding([8, 14])
            .style(move |_, status| {
                let hov = matches!(status, button::Status::Hovered | button::Status::Pressed);
                button::Style {
                    background: Some(Background::Color(if hov {
                        p.surface_hover
                    } else {
                        p.pill_bg
                    })),
                    border: Border {
                        color: if hov { accent } else { p.border },
                        width: 1.0,
                        radius: 8.0.into(),
                    },
                    ..button::Style::default()
                }
            });
        let mut clear_btn = button(
            text("Clear Completed")
                .size(12.5)
                .color(if has_clearable { p.text } else { p.text_muted }),
        )
        .padding([8, 14])
        .style(move |_, status| {
            let hov = has_clearable
                && matches!(status, button::Status::Hovered | button::Status::Pressed);
            button::Style {
                background: Some(Background::Color(if hov {
                    Color::from_rgba(0.92, 0.28, 0.28, 0.16)
                } else {
                    p.pill_bg
                })),
                border: Border {
                    color: if hov {
                        Color::from_rgba(0.95, 0.36, 0.36, 0.55)
                    } else {
                        p.border
                    },
                    width: 1.0,
                    radius: 8.0.into(),
                },
                ..button::Style::default()
            }
        });
        if has_clearable {
            clear_btn = clear_btn.on_press(Message::ClearCompletedDownloads);
        }

        let header: Element<'_, Message> = if self.window_width < 760.0 {
            column![
                text("Downloads").size(24).color(p.text),
                row![open_folder_btn, clear_btn].spacing(8),
            ]
            .spacing(10)
            .into()
        } else {
            row![
                text("Downloads").size(24).color(p.text),
                Space::new().width(Length::Fill),
                open_folder_btn,
                clear_btn,
            ]
            .spacing(10)
            .align_y(Alignment::Center)
            .into()
        };

        let body = column![
            header,
            crate::ui::viewport::boost_scrollable(
                scrollable(list)
                    .direction(Self::slim_scrollbar_dir())
                    .style(Self::slim_scrollbar_style(p.is_light))
                    .height(Length::Fill),
            ),
        ]
        .spacing(16)
        .padding(if self.window_width < 760.0 { 16 } else { 32 })
        .width(Length::Fill)
        .max_width(860);

        container(body)
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(p.page_bg)),
                ..container::Style::default()
            })
            .into()
    }

    /// Full-page internal History View (`ixo://history`).
    pub(super) fn view_history_page(&self) -> Element<'_, Message> {
        let p = self.palette();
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
                    text(h.title.clone()).size(13).color(p.text),
                    Space::new().width(Length::Fill),
                    text(h.visited_at.clone()).size(11.5).color(p.text_muted),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            )
            .on_press(Message::OpenShortcut(u))
            .padding([10, 12])
            .width(Length::Fill)
            .style(move |_, status| button::Style {
                background: Some(Background::Color(if matches!(status, button::Status::Hovered) {
                    p.card_hover
                } else {
                    p.surface
                })),
                border: Border {
                    color: p.border,
                    width: 1.0,
                    radius: 8.0.into(),
                },
                ..button::Style::default()
            });
            list = list.push(row_btn);
        }

        let body = column![
            row![
                text("History").size(24).color(p.text),
                Space::new().width(Length::Fill),
                text_input("Search history...", &self.history_search)
                    .on_input(Message::HistorySearchChanged)
                    .padding([8, 12])
                    .width(Length::Fixed(260.0)),
                button(text("Clear History").size(12.5).color(Color::from_rgb8(0xf8, 0x71, 0x71)))
                    .on_press(Message::ClearHistory)
                    .padding([8, 14])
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
            ]
            .spacing(10)
            .align_y(Alignment::Center),
            crate::ui::viewport::boost_scrollable(
                scrollable(list)
                    .direction(Self::slim_scrollbar_dir())
                    .style(Self::slim_scrollbar_style(p.is_light))
                    .height(Length::Fill),
            ),
        ]
        .spacing(16)
        .padding(32)
        .max_width(860);

        container(body)
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(p.page_bg)),
                ..container::Style::default()
            })
            .into()
    }

    /// Right-click context menu for a download row.
    pub(super) fn view_download_menu_overlay(&self) -> Option<Element<'_, Message>> {
        let dl_id = self.download_menu_id?;
        let dl = self.downloads.entries.iter().find(|d| d.id == dl_id)?;
        let p = self.palette();
        let path = dl.destination.clone();
        let url = dl.url.clone();

        let item = |label: &'static str, msg: Message| {
            button(text(label).size(12.5).color(p.text))
                .on_press(msg)
                .padding([7, 12])
                .width(Length::Fill)
                .style(move |_, status| button::Style {
                    background: if matches!(status, button::Status::Hovered) {
                        Some(Background::Color(p.surface_hover))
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
                rule::horizontal(1),
                item("Delete File", Message::DeleteDownloadFile(dl_id)),
                item("Remove From History", Message::RemoveDownloadEntry(dl_id)),
                item("Clear Completed", Message::ClearCompletedDownloads),
            ]
            .spacing(2)
            .padding(6)
            .width(Length::Fixed(210.0)),
        )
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
        let p = self.palette();
        let divider = || {
            container(
                container(Space::new().width(Length::Fill).height(Length::Fixed(1.0))).style(move |_| container::Style {
                    background: Some(Background::Color(p.divider)),
                    ..container::Style::default()
                }),
            )
            .padding([4, 6])
        };
        let item = |label: &'static str, msg: Message| {
            button(text(label).size(12.5).color(p.text))
                .on_press(msg)
                .padding([7, 12])
                .width(Length::Fill)
                .style(move |_, status| button::Style {
                    background: if matches!(status, button::Status::Hovered) {
                        Some(Background::Color(p.surface_hover))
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
                    "Open Link in Glance",
                    Message::OpenInGlance(ctx.link_url.clone()),
                ))
                .push(item(
                    "Open Link in New Tab",
                    Message::OpenShortcut(ctx.link_url.clone()),
                ))
                .push(item(
                    "Open Link in New Window",
                    Message::OpenLinkInNewWindow(ctx.link_url.clone()),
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
            let sel = ctx.selection.clone();
            col = col
                .push(item("Copy", Message::CopyText(sel.clone())))
                .push(item(
                    "Save Selection to Scratchpad",
                    Message::ScratchpadClipSelection(sel.clone()),
                ))
                .push(item(
                    "Ask Ixo AI about Selection",
                    Message::AiRunSkill(format!("Explain this selected text clearly:\n\n{sel}")),
                ))
                .push(item(
                    "Summarize Selection (AI)",
                    Message::AiRunSkill(format!("/tldr\n\n{sel}")),
                ))
                .push(item(
                    "Rewrite Selection (AI)",
                    Message::AiRunSkill(format!("Rewrite this text clearly and concisely:\n\n{sel}")),
                ))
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

        let card = container(col).style(move |_| container::Style {
            background: Some(Background::Color(p.menu)),
            border: Border {
                color: p.border,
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
        let p = self.palette();
        let divider = || {
            container(
                container(Space::new().width(Length::Fill).height(Length::Fixed(1.0))).style(move |_| container::Style {
                    background: Some(Background::Color(p.divider)),
                    ..container::Style::default()
                }),
            )
            .padding([4, 6])
        };
        let item = |label: &'static str, msg: Message, enabled: bool| -> Element<'_, Message> {
            let txt_col = if enabled { p.text } else { p.text_muted };
            let mut b = button(text(label).size(12.5).color(txt_col))
                .padding([7, 12])
                .width(Length::Fill)
                .style(move |_, status| button::Style {
                    background: if enabled && matches!(status, button::Status::Hovered) {
                        Some(Background::Color(p.surface_hover))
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
                Space::new().width(Length::Fixed(13.0)).into()
            };
            button(
                row![
                    icon_slot,
                    text(label).size(12.5).color(p.text),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .on_press(msg)
            .padding([7, 12])
            .width(Length::Fill)
            .style(move |_, status| button::Style {
                background: if matches!(status, button::Status::Hovered) {
                    Some(Background::Color(p.surface_hover))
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
                let can_hand_off = self
                    .tabs
                    .active_tab()
                    .is_some_and(|t| crate::browser::external_open::is_handoff_safe_url(&t.url));
                col = col.push(divider()).push(item(
                    open_external_label(),
                    Message::OpenInExternalBrowser,
                    can_hand_off,
                ));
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
                        Message::OpenInternalPage("ixo://downloads".to_string()),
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
                                .color(p.text),
                        ]
                        .spacing(9)
                        .align_y(Alignment::Center),
                    )
                    .on_press(Message::NewTabInContainer(cid))
                    .padding([7, 12])
                    .width(Length::Fill)
                    .style(move |_, status| button::Style {
                        background: if matches!(status, button::Status::Hovered) {
                            Some(Background::Color(p.surface_hover))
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

        let card = container(col).style(move |_| container::Style {
            background: Some(Background::Color(p.menu)),
            border: Border {
                color: p.border,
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

    /// Save / Update Password prompt overlay with editable Username & Password fields.
    pub(super) fn view_password_offer_overlay(&self) -> Option<Element<'_, Message>> {
        let offer = self.pending_password_offer.as_ref()?;
        let p = self.palette();
        let accent = self.ui_accent();
        let host = offer
            .origin
            .trim_start_matches("https://")
            .trim_start_matches("http://")
            .to_string();
        let revealed = self.password_offer_reveal;
        let can_save = !offer.password.is_empty();

        let input_style = move |_: &iced::Theme, status: text_input::Status| text_input::Style {
            background: Background::Color(p.input_bg),
            border: Border {
                color: match status {
                    text_input::Status::Focused { .. } => accent,
                    _ => p.border,
                },
                width: 1.0,
                radius: 8.0.into(),
            },
            icon: p.text_muted,
            placeholder: p.text_muted,
            value: p.text,
            selection: Color::from_rgba(accent.r, accent.g, accent.b, 0.35),
        };

        let mut save_btn = button(text("Save").size(12).color(Color::BLACK))
            .padding([7, 18])
            .style(move |_, status| Self::themed_accent_btn_style(accent, status, 8.0));
        if can_save {
            save_btn = save_btn.on_press(Message::AcceptPasswordOffer);
        }

        let card = container(
            column![
                row![
                    text("Save Password?").size(14.5).color(p.text),
                    Space::new().width(Length::Fill),
                    text(host).size(11.5).color(p.text_muted),
                ]
                .align_y(Alignment::Center),
                column![
                    text("Username or Email").size(11).color(p.text_muted),
                    text_input("Username or email", &offer.username)
                        .on_input(Message::PasswordOfferUsernameChanged)
                        .size(12.5)
                        .padding([7, 10])
                        .width(Length::Fill)
                        .style(input_style),
                ]
                .spacing(4),
                column![
                    text("Password").size(11).color(p.text_muted),
                    row![
                        text_input("Password", &offer.password)
                            .on_input(Message::PasswordOfferPasswordChanged)
                            .secure(!revealed)
                            .size(12.5)
                            .padding([7, 10])
                            .width(Length::Fill)
                            .style(input_style),
                        button(
                            text(if revealed { "Hide" } else { "Show" })
                                .size(11.5)
                                .color(p.text),
                        )
                        .on_press(Message::PasswordOfferToggleReveal)
                        .padding([7, 10])
                        .style(move |_, status| button::Style {
                            background: Some(Background::Color(if matches!(
                                status,
                                button::Status::Hovered
                            ) {
                                p.card_hover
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
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                ]
                .spacing(4),
                row![
                    button(text("Not Now").size(12).color(p.text_muted))
                        .on_press(Message::DismissPasswordOffer)
                        .padding([7, 12])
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
                                radius: 8.0.into(),
                                ..Border::default()
                            },
                            ..button::Style::default()
                        }),
                    Space::new().width(Length::Fill),
                    save_btn,
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            ]
            .spacing(10)
            .padding(14),
        )
        .width(Length::Fixed(348.0))
        .style(move |_| container::Style {
            background: Some(Background::Color(p.menu)),
            border: Border {
                color: accent,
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

    /// Warning shown when a finished download was flagged as malware.
    /// Prompt shown when a new version is found (on start or by the background check):
    /// the version, its "What's New" notes, and Update now / Later.
    pub(super) fn view_update_prompt(&self) -> Option<Element<'_, Message>> {
        use crate::browser::updater::UpdateStatus;
        if self.update_prompt_dismissed || !self.config.general.auto_check_updates {
            return None;
        }
        let (version, notes, ready, pkg_managed) = match &self.update_status {
            UpdateStatus::Ready(p) => (
                p.version.clone(),
                &p.notes,
                true,
                p.install_kind.is_package_managed(),
            ),
            // Without background downloads the prompt offers to download and install.
            UpdateStatus::Available(i)
                if !self.config.general.auto_download_updates
                    && !i.install_kind.is_package_managed() =>
            {
                (i.version.clone(), &i.notes, false, false)
            }
            _ => return None,
        };
        let p = self.palette();
        let accent = self.ui_accent();
        let medium = iced::Font {
            weight: iced::font::Weight::Semibold,
            ..iced::Font::DEFAULT
        };
        let current = env!("CARGO_PKG_VERSION");
        let mut body = column![
            text(if pkg_managed {
                format!("Ixo v{version} is installed")
            } else {
                format!("Ixo v{version} is available")
            })
            .size(17)
            .font(medium)
            .color(p.text),
            text(if pkg_managed {
                format!("You are running v{current}. Restart Ixo to switch to the updated version.")
            } else if ready {
                format!("You have v{current}. The update is downloaded and verified.")
            } else {
                format!("You have v{current}.")
            })
            .size(12.5)
            .color(p.text_muted),
        ]
        .spacing(8);
        if !notes.is_empty() {
            let mut list = column![text("What's New").size(12.5).font(medium).color(accent)]
                .spacing(8);
            for note in notes.iter().take(4) {
                let mut item = column![text(note.title.clone()).size(13).color(p.text)].spacing(2);
                if !note.summary.is_empty() {
                    item = item.push(text(note.summary.clone()).size(12).color(p.text_muted));
                }
                list = list.push(item);
            }
            body = body.push(Space::new().height(Length::Fixed(4.0))).push(list);
        }
        let buttons = row![
            button(text("Release notes").size(12.5).color(p.text_muted))
                .on_press(Message::UpdaterOpenReleaseNotes)
                .padding([7, 12])
                .style(|_, _| button::Style::default()),
            Space::new().width(Length::Fill),
            button(text("Later").size(12.5).color(p.text))
                .on_press(Message::UpdaterPromptLater)
                .padding([7, 14])
                .style(move |_, status| button::Style {
                    background: Some(Background::Color(if matches!(status, button::Status::Hovered) {
                        p.card_hover
                    } else {
                        Color::TRANSPARENT
                    })),
                    border: Border {
                        color: p.border_strong,
                        width: 1.0,
                        radius: 999.0.into(),
                    },
                    ..button::Style::default()
                }),
            button(
                text(if pkg_managed { "Restart now" } else { "Update now" })
                    .size(12.5)
                    .color(Color::BLACK),
            )
                .on_press(Message::UpdaterPromptUpdateNow)
                .padding([7, 18])
                .style(move |_, status| Self::themed_accent_btn_style(accent, status, 999.0)),
        ]
        .spacing(8)
        .align_y(iced::Alignment::Center);
        body = body
            .push(Space::new().height(Length::Fixed(6.0)))
            .push(
                text("Ixo closes and reopens to finish the update.")
                    .size(11.5)
                    .color(p.text_muted),
            )
            .push(buttons);

        let card = container(body.padding(22))
            .width(Length::Fixed(480.0))
            .style(move |_| container::Style {
                background: Some(Background::Color(p.menu)),
                border: Border {
                    color: p.border_strong,
                    width: 1.0,
                    radius: 14.0.into(),
                },
                ..container::Style::default()
            });
        Some(
            container(card)
                .width(Length::Fill)
                .height(Length::Fill)
                .center_x(Length::Fill)
                .center_y(Length::Fill)
                .style(|_| container::Style {
                    background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.5))),
                    ..container::Style::default()
                })
                .into(),
        )
    }

    pub(super) fn view_dangerous_download_modal(&self) -> Option<Element<'_, Message>> {
        use crate::browser::download_scan::ScanState;
        let id = self.pending_dangerous_download?;
        let scan = self.download_scans.get(&id)?;
        let ScanState::Dangerous {
            malicious,
            total,
            label,
            engines,
            source,
        } = &scan.state
        else {
            return None;
        };
        let name = self
            .downloads
            .entries
            .iter()
            .find(|d| d.id == id)
            .map(|d| d.filename.clone())
            .unwrap_or_else(|| "This file".to_string());
        let p = self.palette();
        let danger = Color::from_rgb(0.92, 0.33, 0.30);

        let verdict = if *total > 0 {
            format!("{malicious} of {total} antivirus engines on {source} detected this file as malware.")
        } else {
            format!("{label}. Found by {source}.")
        };
        let mut body = column![
            text("Dangerous file downloaded").size(17).color(danger),
            text(name).size(13.5).color(p.text),
            text(verdict).size(12.5).color(p.text),
        ]
        .spacing(8);
        if *total > 0 {
            body = body.push(text(format!("Threat: {label}")).size(12.5).color(p.text));
        }
        for (engine, result) in engines.iter() {
            body = body.push(
                text(format!("{engine}: {result}"))
                    .size(11.5)
                    .color(p.text_muted),
            );
        }
        body = body.push(
            text("Do not open it. Deleting it is the safest choice, especially if someone you do not know sent it.")
                .size(12)
                .color(p.text_muted),
        );
        let mut buttons = row![button(text("Keep file").size(12.5).color(p.text_muted))
            .on_press(Message::DangerousDownloadKeep)
            .padding([7, 12])
            .style(|_, _| button::Style::default())]
        .spacing(8)
        .align_y(iced::Alignment::Center);
        if scan.report_url().is_some() && *total > 0 {
            buttons = buttons.push(
                button(text("View report").size(12.5).color(p.text))
                    .on_press(Message::OpenDownloadScanReport(id))
                    .padding([7, 12])
                    .style(|_, _| button::Style::default()),
            );
        }
        buttons = buttons.push(Space::new().width(Length::Fill)).push(
            button(text("Delete file").size(12.5).color(Color::WHITE))
                .on_press(Message::DangerousDownloadDelete)
                .padding([7, 18])
                .style(move |_, status| button::Style {
                    background: Some(Background::Color(if matches!(status, button::Status::Hovered) {
                        Color::from_rgb(0.82, 0.25, 0.23)
                    } else {
                        danger
                    })),
                    border: Border {
                        radius: 999.0.into(),
                        ..Border::default()
                    },
                    ..button::Style::default()
                }),
        );
        body = body.push(buttons);

        let card = container(body.padding(22))
            .width(Length::Fixed(500.0))
            .style(move |_| container::Style {
                background: Some(Background::Color(p.menu)),
                border: Border {
                    color: danger,
                    width: 1.0,
                    radius: 14.0.into(),
                },
                ..container::Style::default()
            });
        Some(
            container(card)
                .width(Length::Fill)
                .height(Length::Fill)
                .center_x(Length::Fill)
                .center_y(Length::Fill)
                .style(|_| container::Style {
                    background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.6))),
                    ..container::Style::default()
                })
                .into(),
        )
    }

    /// Warning shown when a page on the phishing / malware list was stopped from loading.
    pub(super) fn view_dangerous_site_modal(&self) -> Option<Element<'_, Message>> {
        let req = self.pending_dangerous_site.as_ref()?;
        let p = self.palette();
        let accent = self.ui_accent();
        let (headline, detail) = if req.kind == "malware" {
            (
                "Dangerous site blocked",
                "This site is on a public list of sites that spread malware. It may try to install harmful programs on your computer.",
            )
        } else {
            (
                "Deceptive site blocked",
                "This site is on a public list of phishing sites. It may try to trick you into giving away passwords or card details.",
            )
        };
        let danger = Color::from_rgb(0.92, 0.33, 0.30);

        let card = container(
            column![
                text(headline).size(17).color(danger),
                text(format!("Ixo stopped {} from loading.", req.host))
                    .size(13.5)
                    .color(p.text),
                text(detail).size(12.5).color(p.text_muted),
                row![
                    button(text("Visit anyway").size(12.5).color(p.text_muted))
                        .on_press(Message::DangerousSiteVisitAnyway)
                        .padding([7, 12])
                        .style(move |_, status| button::Style {
                            background: Some(Background::Color(if matches!(
                                status,
                                button::Status::Hovered
                            ) {
                                p.card_hover
                            } else {
                                Color::TRANSPARENT
                            })),
                            border: Border {
                                color: Color::TRANSPARENT,
                                width: 0.0,
                                radius: 999.0.into(),
                            },
                            ..button::Style::default()
                        }),
                    Space::new().width(Length::Fill),
                    button(text("Go back to safety").size(12.5).color(Color::BLACK))
                        .on_press(Message::DangerousSiteGoBack)
                        .padding([7, 18])
                        .style(move |_, status| Self::themed_accent_btn_style(accent, status, 999.0)),
                ]
                .spacing(8)
                .align_y(iced::Alignment::Center),
            ]
            .spacing(12)
            .padding(22),
        )
        .width(Length::Fixed(480.0))
        .style(move |_| container::Style {
            background: Some(Background::Color(p.menu)),
            border: Border {
                color: danger,
                width: 1.0,
                radius: 14.0.into(),
            },
            ..container::Style::default()
        });

        Some(
            container(card)
                .width(Length::Fill)
                .height(Length::Fill)
                .center_x(Length::Fill)
                .center_y(Length::Fill)
                .style(|_| container::Style {
                    background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.6))),
                    ..container::Style::default()
                })
                .into(),
        )
    }

    /// External Protocol Permission Modal (`vscode://`, `antigravity://`, `mailto:`, etc.).
    pub(super) fn view_external_protocol_modal(&self) -> Option<Element<'_, Message>> {
        let req = self.pending_external_protocol.as_ref()?;
        let p = self.palette();
        let accent = self.ui_accent();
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
                .color(p.text),
                checkbox(self.external_proto_always_allow)
                .label(format!(
                    "Always allow {} to open {} links",
                    origin_disp, req.scheme
                ))
                .on_toggle(Message::ToggleExternalProtoAlwaysAllow)
                .size(16)
                .style(Self::themed_checkbox_style(accent, p.is_light)),
                row![
                    Space::new().width(Length::Fill),
                    button(text("Cancel").size(12.5).color(p.text))
                        .on_press(Message::DismissExternalProtocol)
                        .padding([7, 16])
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
                    button(text("Open Link").size(12.5).color(Color::BLACK))
                        .on_press(Message::ConfirmExternalProtocol)
                        .padding([7, 18])
                        .style(move |_, status| Self::themed_accent_btn_style(accent, status, 999.0)),
                ]
                .spacing(8),
            ]
            .spacing(14)
            .padding(20),
        )
        .width(Length::Fixed(460.0))
        .style(move |_| container::Style {
            background: Some(Background::Color(p.menu)),
            border: Border {
                color: p.border,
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
        let p = self.palette();
        let accent = self.ui_accent();
        let action_desc = if req.media_mask == 3 {
            "use your camera and microphone"
        } else {
            match req.kind {
                crate::storage::SitePermissionKind::Camera => "use your camera",
                crate::storage::SitePermissionKind::Microphone => "use your microphone",
                crate::storage::SitePermissionKind::Notifications => "send notifications",
                crate::storage::SitePermissionKind::Location => "access your location",
                crate::storage::SitePermissionKind::Clipboard => "read & write clipboard",
                crate::storage::SitePermissionKind::ScreenShare => "share your screen",
            }
        };

        let card = container(
            column![
                text(format!("Allow {} to {}?", req.host, action_desc))
                    .size(14.5)
                    .color(p.text),
                checkbox(req.remember).label("Remember this decision")
                    .on_toggle(Message::TogglePermissionRemember)
                    .size(16)
                    .style(Self::themed_checkbox_style(accent, p.is_light)),
                row![
                    Space::new().width(Length::Fill),
                    button(text("Block").size(12.5).color(p.text))
                        .on_press(Message::ResolveSitePermission(false))
                        .padding([7, 16])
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
                    button(text("Allow").size(12.5).color(Color::BLACK))
                        .on_press(Message::ResolveSitePermission(true))
                        .padding([7, 18])
                        .style(move |_, status| Self::themed_accent_btn_style(accent, status, 999.0)),
                ]
                .spacing(8),
            ]
            .spacing(12)
            .padding(18),
        )
        .width(Length::Fixed(390.0))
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
        let p = self.palette();
        let pop_bg = p.menu;
        let pop_border = p.border;
        let divider = || {
            container(
                container(Space::new().width(Length::Fill).height(Length::Fixed(1.0))).style(move |_| container::Style {
                    background: Some(Background::Color(p.divider)),
                    ..container::Style::default()
                }),
            )
            .padding([4, 6])
        };
        let row_btn = |label: &'static str, hint: &'static str, msg: Message| -> Element<'_, Message> {
            button(
                row![
                    text(label).size(12.5).color(p.text),
                    Space::new().width(Length::Fill),
                    text(hint).size(11).color(p.text_muted),
                ]
                .align_y(Alignment::Center),
            )
            .on_press(msg)
            .padding([7, 12])
            .width(Length::Fill)
            .style(move |_, status| button::Style {
                background: if matches!(status, button::Status::Hovered) {
                    Some(Background::Color(p.surface_hover))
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
            text("Zoom").size(12.5).color(p.text),
            Space::new().width(Length::Fill),
            button(text("−").size(13).color(p.text_muted))
                .on_press(Message::ZoomOut)
                .padding([3, 8])
                .style(move |_, status| button::Style {
                    background: if matches!(status, button::Status::Hovered) {
                        Some(Background::Color(p.surface_hover))
                    } else {
                        None
                    },
                    border: Border {
                        radius: 6.0.into(),
                        ..Border::default()
                    },
                    ..button::Style::default()
                }),
            button(text(format!("{}%", zoom_pct)).size(12).color(p.text_muted))
                .on_press(Message::ZoomReset)
                .padding([3, 8])
                .style(move |_, status| button::Style {
                    background: if matches!(status, button::Status::Hovered) {
                        Some(Background::Color(p.surface_hover))
                    } else {
                        None
                    },
                    border: Border {
                        radius: 6.0.into(),
                        ..Border::default()
                    },
                    ..button::Style::default()
                }),
            button(text("+").size(13).color(p.text_muted))
                .on_press(Message::ZoomIn)
                .padding([3, 8])
                .style(move |_, status| button::Style {
                    background: if matches!(status, button::Status::Hovered) {
                        Some(Background::Color(p.surface_hover))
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

        let accent = self.ui_accent();
        let mut col = column![].spacing(2).padding(8).width(Length::Fixed(260.0));
        match &self.update_status {
            crate::browser::updater::UpdateStatus::Ready(pending) => {
                let lbl = format!("Restart to update Ixo (v{})", pending.version);
                col = col
                    .push(
                        button(
                            row![
                                text(lbl).size(12.5).color(accent),
                                Space::new().width(Length::Fill),
                                text("Ready").size(10.5).color(accent),
                            ]
                            .align_y(Alignment::Center),
                        )
                        .on_press(Message::UpdaterApplyNow)
                        .padding([8, 12])
                        .width(Length::Fill)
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
                                color: Color::from_rgba(accent.r, accent.g, accent.b, 0.48),
                                width: 1.0,
                                radius: 7.0.into(),
                            },
                            ..button::Style::default()
                        }),
                    )
                    .push(divider());
            }
            crate::browser::updater::UpdateStatus::Available(info) => {
                let lbl = format!("Download Ixo v{}", info.version);
                col = col
                    .push(
                        button(
                            row![
                                text(lbl).size(12.5).color(accent),
                                Space::new().width(Length::Fill),
                                text("Update").size(10.5).color(accent),
                            ]
                            .align_y(Alignment::Center),
                        )
                        .on_press(Message::UpdaterDownloadNow)
                        .padding([8, 12])
                        .width(Length::Fill)
                        .style(move |_, status| button::Style {
                            background: Some(Background::Color(Color::from_rgba(
                                accent.r,
                                accent.g,
                                accent.b,
                                if matches!(status, button::Status::Hovered) {
                                    0.20
                                } else {
                                    0.12
                                },
                            ))),
                            border: Border {
                                color: Color::from_rgba(accent.r, accent.g, accent.b, 0.40),
                                width: 1.0,
                                radius: 7.0.into(),
                            },
                            ..button::Style::default()
                        }),
                    )
                    .push(divider());
            }
            crate::browser::updater::UpdateStatus::Downloading {
                info,
                downloaded,
                total,
            } => {
                let pct = if *total > 0 {
                    format!("{}%", ((*downloaded as f64 / *total as f64) * 100.0).round() as u64)
                } else {
                    crate::storage::format_bytes(*downloaded)
                };
                col = col
                    .push(
                        container(
                            row![
                                text(format!("Updating to v{}...", info.version))
                                    .size(12)
                                    .color(accent),
                                Space::new().width(Length::Fill),
                                text(pct).size(11).color(p.text_muted),
                            ]
                            .align_y(Alignment::Center),
                        )
                        .padding([6, 12]),
                    )
                    .push(divider());
            }
            _ => {}
        }

        col = col
            .push(row_btn("Command Palette", "Ctrl+K", Message::OpenCommandPalette))
            .push(row_btn("New Tab", "Ctrl+T", Message::NewTab))
            .push(row_btn("New Window", "Ctrl+N", Message::NewWindow))
            .push(row_btn(
                "New Private Window",
                "Ctrl+Shift+N",
                Message::NewPrivateWindow,
            ))
            .push(row_btn("Split View", "Ctrl+Shift+S", Message::ToggleSplitView))
            .push(divider())
            .push(row_btn("History", "Ctrl+H", Message::ToggleHistoryDrawer))
            .push(row_btn("Bookmarks", "Ctrl+Shift+O", Message::ToggleBookmarksDrawer))
            .push(row_btn("Downloads", "Ctrl+J", Message::OpenInternalPage("ixo://downloads".to_string())))
            .push(row_btn("Extensions", "", Message::OpenInternalPage("ixo://extensions".to_string())))
            .push(row_btn("Passwords", "", Message::TogglePasswordsDrawer))
            .push(divider())
            .push(row_btn("Find in Page...", "Ctrl+F", Message::OpenFindBar))
            .push(row_btn("Reader Mode", "", Message::ToggleReaderMode))
            .push(row_btn("Quick Scratchpad", "", Message::ToggleScratchpadDrawer))
            .push(row_btn("Translate Page...", "", Message::ToggleTranslatePopover));

        let active_web_url = self
            .tabs
            .active_tab()
            .map(|t| t.url.as_str())
            .filter(|u| u.starts_with("http://") || u.starts_with("https://"));
        if let Some(web_url) = active_web_url {
            if let Some(installed) = self.pwa_store.find_for_url(web_url) {
                col = col.push(
                    button(
                        row![
                            text(format!("Open in {}", installed.name))
                                .size(12.5)
                                .color(p.text),
                            Space::new().width(Length::Fill),
                            text("App").size(11).color(p.text_muted),
                        ]
                        .align_y(Alignment::Center),
                    )
                    .on_press(Message::LaunchInstalledPwa(installed.id.clone()))
                    .padding([7, 12])
                    .width(Length::Fill)
                    .style(move |_, status| button::Style {
                        background: if matches!(status, button::Status::Hovered) {
                            Some(Background::Color(p.surface_hover))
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
            } else {
                let pwa_label = self
                    .tabs
                    .active_tab()
                    .and_then(|t| self.tab_pwa_candidates.get(&t.id))
                    .map(|c| format!("Install {}...", c.name))
                    .unwrap_or_else(|| "Install Page as App...".to_string());
                col = col.push(
                    button(
                        row![
                            text(pwa_label).size(12.5).color(p.text),
                            Space::new().width(Length::Fill),
                            text("PWA").size(11).color(p.text_muted),
                        ]
                        .align_y(Alignment::Center),
                    )
                    .on_press(Message::TogglePwaPopover)
                    .padding([7, 12])
                    .width(Length::Fill)
                    .style(move |_, status| button::Style {
                        background: if matches!(status, button::Status::Hovered) {
                            Some(Background::Color(p.surface_hover))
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
        }

        col = col
            .push(zoom_row)
            .push(row_btn(
                "Eco Mode",
                if self.config.performance.eco_mode {
                    "ON"
                } else if self.effective_eco_mode() {
                    "AUTO"
                } else {
                    "OFF"
                },
                Message::SettingEcoMode(!self.config.performance.eco_mode),
            ))
            .push(divider())
            .push(row_btn("Developer Tools", "F12", Message::ToggleDevTools))
            .push(row_btn("Responsive Mode", "Ctrl+Shift+M", Message::ToggleResponsiveMode))
            .push(divider())
            .push(row_btn(
                "Check for Updates",
                concat!("v", env!("CARGO_PKG_VERSION")),
                Message::UpdaterCheckNow,
            ))
            .push(row_btn("Settings", "Ctrl+,", Message::OpenInternalPage("ixo://settings".to_string())))
            .push(row_btn("Quit", "Ctrl+Q", Message::CloseWindow));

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
        let p = self.palette();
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
        let p = self.palette();
        let accent = self.ui_accent();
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
            let swatch = button(Space::new().width(Length::Fixed(18.0)).height(Length::Fixed(18.0)))
                .on_press(Message::ContainerColorSelected(h_str))
                .padding(3)
                .style(move |_, status| button::Style {
                    background: Some(Background::Color(col)),
                    border: Border {
                        color: if selected {
                            accent
                        } else if matches!(status, button::Status::Hovered) {
                            p.text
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
            let icon_hex = if p.is_light {
                if selected { "#0f172a" } else { "#475569" }
            } else {
                if selected { "#ffffff" } else { "#cbd5e1" }
            };
            let handle = crate::ui::icons::icon_handle_colored(
                crate::ui::icons::container_icon_svg(ic_name),
                icon_hex,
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
                    Some(Background::Color(p.pill_bg))
                } else {
                    None
                },
                border: Border {
                    color: if selected {
                        accent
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
            Color::BLACK
        } else {
            p.text_muted
        }))
        .padding([7, 18])
        .style(move |_, status| {
            if can_done {
                Self::themed_accent_btn_style(accent, status, 8.0)
            } else {
                button::Style {
                    background: Some(Background::Color(p.pill_bg)),
                    border: Border {
                        radius: 8.0.into(),
                        ..Border::default()
                    },
                    ..button::Style::default()
                }
            }
        });
        if can_done {
            done_btn = done_btn.on_press(Message::ConfirmSaveContainer);
        }

        let card = container(
            column![
                container(text(title_txt).size(14.5).color(p.text)).center_x(Length::Fill),
                container(Space::new().width(Length::Fill).height(Length::Fixed(1.0))).style(move |_| {
                    container::Style {
                        background: Some(Background::Color(p.divider)),
                        ..container::Style::default()
                    }
                }),
                text("Name").size(12.5).color(p.text),
                text_input("Add a name", &self.container_name_input)
                    .on_input(Message::ContainerNameChanged)
                    .on_submit(Message::ConfirmSaveContainer)
                    .padding([8, 12])
                    .size(13)
                    .style(move |_, status| text_input::Style {
                        background: Background::Color(p.input_bg),
                        border: Border {
                            color: if matches!(status, text_input::Status::Focused { .. }) {
                                accent
                            } else {
                                p.border
                            },
                            width: 1.4,
                            radius: 999.0.into(),
                        },
                        icon: p.text_muted,
                        placeholder: p.text_muted,
                        value: p.text,
                        selection: Color::from_rgba(accent.r, accent.g, accent.b, 0.25),
                    }),
                text("Color").size(12.5).color(p.text),
                color_row,
                text("Icon").size(12.5).color(p.text),
                icon_row,
                row![
                    Space::new().width(Length::Fill),
                    button(text("Cancel").size(12.5).color(p.text))
                        .on_press(Message::CloseContainerModal)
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
        .style(move |_| container::Style {
            background: Some(Background::Color(p.menu)),
            border: Border {
                color: p.border,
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
        let p = self.palette();
        let url = sc.url.clone();

        let item = |label: &'static str, danger: bool, msg: Message| {
            button(text(label).size(12.5).color(if danger {
                Color::from_rgb8(0xf8, 0x71, 0x71)
            } else {
                p.text
            }))
            .on_press(msg)
            .padding([7, 12])
            .width(Length::Fill)
            .style(move |_, status| button::Style {
                background: if matches!(status, button::Status::Hovered) {
                    Some(Background::Color(p.surface_hover))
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
                text(sc.name.clone()).size(11.5).color(p.text_muted),
                rule::horizontal(1),
                item("Open in New Tab", false, Message::OpenShortcut(url)),
                item("Edit Shortcut", false, Message::EditShortcut(idx)),
                rule::horizontal(1),
                item("Remove", true, Message::RemoveShortcut(idx)),
            ]
            .spacing(3)
            .padding(8)
            .width(Length::Fixed(190.0)),
        )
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
        let p = self.palette();
        let accent = self.ui_accent();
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

        let input_style = move |_: &iced::Theme, status: text_input::Status| text_input::Style {
            background: Background::Color(p.input_bg),
            border: Border {
                color: if matches!(status, text_input::Status::Focused { .. }) {
                    accent
                } else {
                    p.border
                },
                width: 1.2,
                radius: 9.0.into(),
            },
            icon: p.text_muted,
            placeholder: p.text_muted,
            value: p.text,
            selection: Color::from_rgba(accent.r, accent.g, accent.b, 0.25),
        };

        let card = container(
            column![
                text(title).size(13).color(p.text_muted),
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
                            .color(Color::BLACK),
                    )
                    .center_x(Length::Fill),
                )
                .on_press(Message::ConfirmAddShortcut)
                .padding([9, 16])
                .width(Length::Fill)
                .style(move |_, status| Self::themed_accent_btn_style(accent, status, 9.0)),
            ]
            .spacing(10)
            .padding(16),
        )
        .width(Length::Fixed(240.0))
        .style(move |_| container::Style {
            background: Some(Background::Color(p.menu)),
            border: Border {
                color: p.border,
                width: 1.0,
                radius: 12.0.into(),
            },
            ..container::Style::default()
        });

        let arrow = crate::ui::loading::PopoverArrow::up(p.menu, p.border);

        column![arrow, card]
            .align_x(Alignment::Center)
            .spacing(0)
            .into()
    }

    pub(super) fn view_glance_overlay(&self) -> Option<Element<'_, Message>> {
        let g = self.glance.as_ref()?;
        let p = self.palette();
        let accent = self.ui_accent();

        // Smooth ease-out-quint open (220ms) and ease-out-cubic close (160ms) in [0.0, 1.0]
        // Runs purely in Iced/wgpu with CEF resize suppressed during animation (0% extra Chromium load).
        let prog = if let Some(closed_at) = g.closing_at {
            let raw = (closed_at.elapsed().as_secs_f32() / 0.16).clamp(0.0, 1.0);
            let inv = 1.0 - raw;
            inv * inv * inv
        } else {
            let raw = (g.opened_at.elapsed().as_secs_f32() / 0.22).clamp(0.0, 1.0);
            let inv = 1.0 - raw;
            1.0 - inv * inv * inv * inv * inv
        };

        let scale = 0.92 + 0.08 * prog;
        let slide_y = (1.0 - prog) * 28.0;
        let backdrop_alpha = 0.60 * prog;

        let (target_w, target_h) = if g.is_popup {
            (
                (self.window_width * 0.44).clamp(440.0, 620.0),
                (self.window_height * 0.78).clamp(460.0, 740.0),
            )
        } else {
            (
                (self.window_width * 0.80).clamp(500.0, 1360.0),
                (self.window_height * 0.85).clamp(360.0, 980.0),
            )
        };
        let modal_w = (target_w * scale).round();
        let modal_h = (target_h * scale).round();

        let copied_recently = g
            .copied_feedback_at
            .is_some_and(|t| t.elapsed() < std::time::Duration::from_millis(1400));

        let circle_btn = |icon: image::Handle,
                          msg: Message,
                          hover_bg: Color,
                          hover_border: Color|
         -> Element<'_, Message> {
            button(
                container(image(icon).width(14).height(14))
                    .center_x(Length::Fill)
                    .center_y(Length::Fill),
            )
            .on_press(msg)
            .width(Length::Fixed(36.0))
            .height(Length::Fixed(36.0))
            .padding(0)
            .style(move |_, status| {
                let hovered = matches!(status, button::Status::Hovered);
                button::Style {
                    background: Some(Background::Color(if hovered {
                        hover_bg
                    } else {
                        Color::from_rgba(p.chrome.r, p.chrome.g, p.chrome.b, 0.92)
                    })),
                    border: Border {
                        color: if hovered { hover_border } else { p.border },
                        width: 1.0,
                        radius: 999.0.into(),
                    },
                    shadow: iced::Shadow {
                        color: Color::from_rgba(0.0, 0.0, 0.0, 0.38),
                        offset: iced::Vector::new(0.0, 6.0),
                        blur_radius: 16.0,
                    },
                    ..button::Style::default()
                }
            })
            .into()
        };

        // Zen-style minimal floating action rail outside the top-right edge of the card (no topbar!)
        let side_rail = column![
            circle_btn(
                self.icons.close.clone(),
                Message::CloseGlance,
                Color::from_rgba(0.94, 0.27, 0.27, 0.28),
                Color::from_rgba(0.94, 0.27, 0.27, 0.65),
            ),
            circle_btn(
                self.icons.maximize.clone(),
                Message::ExpandGlanceToTab,
                Color::from_rgba(accent.r, accent.g, accent.b, 0.24),
                accent,
            ),
            circle_btn(
                if copied_recently {
                    self.icons.check_accent.clone()
                } else if g.is_loading {
                    self.icons.close.clone()
                } else {
                    self.icons.reload.clone()
                },
                Message::GlanceReload,
                Color::from_rgba(1.0, 1.0, 1.0, 0.10),
                p.border_strong,
            ),
        ]
        .spacing(10)
        .align_x(Alignment::Center);

        let frame = g.webview.as_ref().map(|w| w.frame_buffer());
        let direct_input = g.webview.as_ref().map(|w| w.direct_input());
        let vp = crate::ui::viewport::CefViewport::view(
            g.tab_id,
            frame,
            direct_input,
            self.cef_modifiers(),
            self.modifiers.command(),
            g.closing_at.is_none(),
            Message::GlanceViewport,
        );

        let mut card_col = column![].width(Length::Fill).height(Length::Fill);
        if g.is_loading {
            card_col = card_col.push(
                container(Space::new().width(Length::Fill).height(Length::Fixed(2.0))).style(
                    move |_| container::Style {
                        background: Some(Background::Color(accent)),
                        ..container::Style::default()
                    },
                ),
            );
        }
        card_col = card_col.push(vp);

        let preview_card = container(card_col)
            .width(Length::Fixed(modal_w))
            .height(Length::Fixed(modal_h))
            .clip(true)
            .style(move |_| container::Style {
                background: Some(Background::Color(p.surface)),
                border: Border {
                    color: p.border_strong,
                    width: 1.0,
                    radius: 16.0.into(),
                },
                shadow: iced::Shadow {
                    color: Color::from_rgba(0.0, 0.0, 0.0, 0.62),
                    offset: iced::Vector::new(0.0, 18.0),
                    blur_radius: 48.0,
                },
                ..container::Style::default()
            });

        // Balance the 46px side rail on the left with an invisible spacer so the card stays dead-center
        let modal_row = row![
            Space::new().width(Length::Fixed(46.0)),
            mouse_area(preview_card).on_press(Message::GlanceNoop),
            Space::new().width(Length::Fixed(10.0)),
            mouse_area(side_rail).on_press(Message::GlanceNoop),
        ]
        .align_y(Alignment::Start);

        let positioned = column![Space::new().height(Length::Fixed(slide_y)), modal_row]
            .align_x(Alignment::Center);

        let backdrop = mouse_area(
            container(positioned)
                .width(Length::Fill)
                .height(Length::Fill)
                .center_x(Length::Fill)
                .center_y(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(Color::from_rgba(
                        0.02,
                        0.03,
                        0.05,
                        backdrop_alpha,
                    ))),
                    ..container::Style::default()
                }),
        )
        .on_press(Message::CloseGlance);

        Some(backdrop.into())
    }

    pub(super) fn view_web_panel_drawer_inner(&self, idx: usize) -> Element<'_, Message> {
        let p = self.palette();
        let accent = self.ui_accent();
        let Some(cfg) = self.config.web_panels.get(idx) else {
            return container(text("Web panel not found.").size(13).color(p.text_muted))
                .padding(16)
                .into();
        };
        let label = if cfg.title.chars().count() > 24 {
            format!("{}…", cfg.title.chars().take(23).collect::<String>())
        } else {
            cfg.title.clone()
        };
        let icon_el: Element<'_, Message> = if let Some(h) = self.favicons.get_cached_handle(&cfg.url) {
            image(h)
                .width(Length::Fixed(16.0))
                .height(Length::Fixed(16.0))
                .into()
        } else {
            image(self.icons.globe.clone())
                .width(Length::Fixed(15.0))
                .height(Length::Fixed(15.0))
                .into()
        };

        let header = container(
            row![
                icon_el,
                text(label)
                    .size(13)
                    .color(p.text)
                    .wrapping(iced::widget::text::Wrapping::None),
                Space::new().width(Length::Fill),
                Self::svg_btn(
                    self.icons.reload.clone(),
                    13.0,
                    Message::ReloadWebPanel(idx),
                    true,
                ),
                button(text("↗").size(12.5).color(p.text_muted))
                    .on_press(Message::OpenWebPanelInTab(idx))
                    .padding([4, 7])
                    .style(move |_, status| button::Style {
                        background: if matches!(status, button::Status::Hovered) {
                            Some(Background::Color(p.surface_hover))
                        } else {
                            None
                        },
                        border: Border {
                            radius: 6.0.into(),
                            ..Border::default()
                        },
                        ..button::Style::default()
                    }),
                button(text("Sleep").size(11.0).color(accent))
                    .on_press(Message::SleepWebPanel(idx))
                    .padding([4, 8])
                    .style(move |_, status| button::Style {
                        background: Some(Background::Color(if matches!(
                            status,
                            button::Status::Hovered
                        ) {
                            Color::from_rgba(accent.r, accent.g, accent.b, 0.22)
                        } else {
                            Color::from_rgba(accent.r, accent.g, accent.b, 0.12)
                        })),
                        border: Border {
                            radius: 6.0.into(),
                            ..Border::default()
                        },
                        ..button::Style::default()
                    }),
                Self::svg_btn(self.icons.close.clone(), 12.0, Message::CloseDrawer, true),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .height(Length::Fixed(40.0))
        .padding([6, 10])
        .style(move |_| container::Style {
            background: Some(Background::Color(p.surface)),
            border: Border {
                color: p.divider,
                width: 0.0,
                radius: 0.0.into(),
            },
            ..container::Style::default()
        });

        let body: Element<'_, Message> = if let Some(live) = self.web_panel_views.get(&idx) {
            crate::ui::viewport::CefViewport::view(
                live.tab_id,
                Some(live.webview.frame_buffer()),
                Some(live.webview.direct_input()),
                self.cef_modifiers(),
                self.modifiers.command(),
                self.web_panel_focused,
                Message::WebPanelViewport,
            )
        } else {
            container(text("Loading web panel…").size(12.5).color(p.text_muted))
                .width(Length::Fill)
                .height(Length::Fill)
                .center_x(Length::Fill)
                .center_y(Length::Fill)
                .into()
        };

        column![header, body]
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    pub(super) fn view_scratchpad_drawer_inner(&self) -> Element<'_, Message> {
        let p = self.palette();
        let accent = self.ui_accent();
        let accent_soft = self.ui_accent_soft();
        let txt = self.scratchpad_content.text();
        let char_cnt = txt.chars().count();
        let line_cnt = self.scratchpad_content.line_count();
        let saved_str = if self
            .scratchpad_saved_at
            .map(|t| t.elapsed().as_secs() < 3)
            .unwrap_or(false)
        {
            "Saved ✓"
        } else {
            "Auto-saved"
        };

        let header = container(
            row![
                image(self.icons.scratchpad.clone())
                    .width(Length::Fixed(15.0))
                    .height(Length::Fixed(15.0)),
                text("Scratchpad").size(14.0).color(p.text),
                Space::new().width(Length::Fill),
                Self::svg_btn(
                    self.icons.close_tab.clone(),
                    13.0,
                    Message::ToggleScratchpadDrawer,
                    true,
                ),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .padding([10, 12])
        .width(Length::Fill);

        let tool_btn = |label: &'static str, highlight: bool, msg: Message| -> Element<'_, Message> {
            button(
                text(label)
                    .size(11.5)
                    .color(if highlight { Color::WHITE } else { p.text }),
            )
            .on_press(msg)
            .padding([5, 9])
            .style(move |_, status| button::Style {
                background: Some(Background::Color(if highlight {
                    if matches!(status, button::Status::Hovered) {
                        Color::from_rgba(accent.r, accent.g, accent.b, 0.85)
                    } else {
                        accent
                    }
                } else if matches!(status, button::Status::Hovered) {
                    accent_soft
                } else {
                    p.surface
                })),
                border: Border {
                    color: if highlight { accent } else { p.border },
                    width: 1.0,
                    radius: 7.0.into(),
                },
                ..button::Style::default()
            })
            .into()
        };

        let toolbar = container(
            row![
                tool_btn("+ Clip Page", true, Message::ScratchpadClipCurrentPage),
                tool_btn("Copy", false, Message::ScratchpadCopyAll),
                Space::new().width(Length::Fill),
                tool_btn("Clear", false, Message::ScratchpadClear),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .padding([0, 12]);

        let editor = container(
            text_editor(&self.scratchpad_content)
                .placeholder("Jot down quick notes, links, or snippets...\nAuto-saved to scratchpad.md")
                .on_action(Message::ScratchpadAction)
                .height(Length::Fill)
                .padding(10)
                .style(move |_theme, status| text_editor::Style {
                    background: Background::Color(p.surface),
                    border: Border {
                        color: if matches!(status, text_editor::Status::Focused { .. }) {
                            accent
                        } else {
                            p.border
                        },
                        width: 1.0,
                        radius: 10.0.into(),
                    },
                    placeholder: p.text_muted,
                    value: p.text,
                    selection: Color::from_rgba(accent.r, accent.g, accent.b, 0.30),
                }),
        )
        .padding([8, 12])
        .width(Length::Fill)
        .height(Length::Fill);

        let footer = container(
            row![
                text(format!("{line_cnt} lines · {char_cnt} chars"))
                    .size(11.0)
                    .color(p.text_muted),
                Space::new().width(Length::Fill),
                text(saved_str).size(11.0).color(accent),
            ]
            .align_y(Alignment::Center),
        )
        .padding([6, 14]);

        column![header, toolbar, editor, footer]
            .spacing(4)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    pub(super) fn view_add_web_panel_drawer_inner(&self) -> Element<'_, Message> {
        let p = self.palette();
        let accent = self.ui_accent();

        let header = row![
            text("Web Panels").size(14.5).color(p.text),
            Space::new().width(Length::Fill),
            Self::svg_btn(self.icons.close.clone(), 12.0, Message::CloseDrawer, true),
        ]
        .align_y(Alignment::Center);

        let url_field = text_input("https://app.example.com", &self.web_panel_url_input)
            .on_input(Message::WebPanelUrlInputChanged)
            .on_submit(Message::AddWebPanelSubmit)
            .padding([8, 10])
            .size(12.5)
            .style(move |_, status| {
                let focused = matches!(status, text_input::Status::Focused { .. });
                text_input::Style {
                    background: Background::Color(p.pill_bg),
                    border: Border {
                        color: if focused { accent } else { p.border },
                        width: 1.0,
                        radius: 8.0.into(),
                    },
                    icon: p.text_muted,
                    placeholder: p.text_muted,
                    value: p.text,
                    selection: Color::from_rgba(accent.r, accent.g, accent.b, 0.35),
                }
            });

        let can_add = self.config.web_panels.len() < 6;
        let can_pin_current = can_add
            && self
                .tabs
                .active_tab()
                .map(|t| t.url.starts_with("http://") || t.url.starts_with("https://"))
                .unwrap_or(false);

        let mut add_btn = button(
            container(text("Add Panel").size(12.5).color(Color::WHITE)).center_x(Length::Fill),
        )
        .width(Length::Fill)
        .padding([8, 12])
        .style(move |_, status| button::Style {
            background: Some(Background::Color(if !can_add {
                p.border
            } else if matches!(status, button::Status::Hovered) {
                Color::from_rgba(accent.r, accent.g, accent.b, 0.88)
            } else {
                accent
            })),
            border: Border {
                radius: 8.0.into(),
                ..Border::default()
            },
            ..button::Style::default()
        });
        if can_add && !self.web_panel_url_input.trim().is_empty() {
            add_btn = add_btn.on_press(Message::AddWebPanelSubmit);
        }

        let mut pin_cur_btn = button(
            container(
                text("Pin Current Tab as Panel")
                    .size(12.0)
                    .color(if can_pin_current { p.text } else { p.text_muted }),
            )
            .center_x(Length::Fill),
        )
        .width(Length::Fill)
        .padding([7, 10])
        .style(move |_, status| button::Style {
            background: Some(Background::Color(if can_pin_current
                && matches!(status, button::Status::Hovered)
            {
                p.surface_hover
            } else {
                p.pill_bg
            })),
            border: Border {
                color: p.border,
                width: 1.0,
                radius: 8.0.into(),
            },
            ..button::Style::default()
        });
        if can_pin_current {
            pin_cur_btn = pin_cur_btn.on_press(Message::PinCurrentPageAsWebPanel);
        }

        let mut list = column![].spacing(6);
        if self.config.web_panels.is_empty() {
            list = list.push(
                text("Pin up to 6 web apps to your sidebar for quick side-by-side multitasking. Closed panels can sleep at 0 MB RAM.")
                    .size(11.5)
                    .color(p.text_muted),
            );
        } else {
            for (idx, wp) in self.config.web_panels.iter().enumerate() {
                let is_live = self.web_panel_views.contains_key(&idx);
                let title = if wp.title.chars().count() > 18 {
                    format!("{}…", wp.title.chars().take(17).collect::<String>())
                } else {
                    wp.title.clone()
                };
                let icon_el: Element<'_, Message> = if let Some(h) = self.favicons.get_cached_handle(&wp.url) {
                    image(h)
                        .width(Length::Fixed(16.0))
                        .height(Length::Fixed(16.0))
                        .into()
                } else {
                    image(self.icons.globe.clone())
                        .width(Length::Fixed(15.0))
                        .height(Length::Fixed(15.0))
                        .into()
                };
                let status_dot = container(Space::new().width(Length::Fixed(6.0)).height(Length::Fixed(6.0)))
                    .style(move |_| container::Style {
                        background: Some(Background::Color(if is_live {
                            Color::from_rgb(0.24, 0.82, 0.48)
                        } else {
                            p.text_muted
                        })),
                        border: Border {
                            radius: 3.0.into(),
                            ..Border::default()
                        },
                        ..container::Style::default()
                    });
                let row_el = container(
                    row![
                        button(
                            row![icon_el, text(title).size(12.5).color(p.text), status_dot]
                                .spacing(8)
                                .align_y(Alignment::Center)
                        )
                        .on_press(Message::ToggleWebPanel(idx))
                        .width(Length::Fill)
                        .padding([4, 4])
                        .style(move |_, _| button::Style {
                            background: None,
                            ..button::Style::default()
                        }),
                        Self::svg_btn(
                            self.icons.close.clone(),
                            11.0,
                            Message::RemoveWebPanel(idx),
                            true,
                        ),
                    ]
                    .spacing(4)
                    .align_y(Alignment::Center),
                )
                .padding([6, 8])
                .style(move |_| container::Style {
                    background: Some(Background::Color(p.pill_bg)),
                    border: Border {
                        color: p.border,
                        width: 1.0,
                        radius: 8.0.into(),
                    },
                    ..container::Style::default()
                });
                list = list.push(row_el);
            }
        }

        column![
            header,
            text("Add a side app (chat, AI, notes, docs)")
                .size(11.5)
                .color(p.text_muted),
            url_field,
            add_btn,
            pin_cur_btn,
            container(Space::new().width(Length::Fill).height(Length::Fixed(1.0))).style(
                move |_| container::Style {
                    background: Some(Background::Color(p.divider)),
                    ..container::Style::default()
                }
            ),
            crate::ui::viewport::boost_scrollable(
                scrollable(list)
                    .direction(Self::slim_scrollbar_dir())
                    .style(Self::slim_scrollbar_style(p.is_light))
                    .height(Length::Fill),
            ),
        ]
        .spacing(10)
        .padding(14)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }

    /// Full-page internal Extensions & Userscripts Manager (`ixo://extensions`).
    pub(super) fn view_extensions_page(&self) -> Element<'_, Message> {
        let p = self.palette();
        let accent = self.ui_accent();

        let install_js_btn = button(text("Install .user.js").size(12.5).color(Color::WHITE))
            .on_press(Message::InstallUserscriptFile)
            .padding([8, 14])
            .style(move |_, status| button::Style {
                background: Some(Background::Color(if matches!(
                    status,
                    button::Status::Hovered | button::Status::Pressed
                ) {
                    Color::from_rgba(accent.r, accent.g, accent.b, 0.88)
                } else {
                    accent
                })),
                border: Border {
                    radius: 8.0.into(),
                    ..Border::default()
                },
                ..button::Style::default()
            });

        let load_unpacked_btn = button(text("Load Unpacked (MV3)").size(12.5).color(p.text))
            .on_press(Message::InstallUnpackedExtension)
            .padding([8, 14])
            .style(move |_, status| {
                let hov = matches!(status, button::Status::Hovered | button::Status::Pressed);
                button::Style {
                    background: Some(Background::Color(if hov {
                        p.surface_hover
                    } else {
                        p.pill_bg
                    })),
                    border: Border {
                        color: if hov { accent } else { p.border },
                        width: 1.0,
                        radius: 8.0.into(),
                    },
                    ..button::Style::default()
                }
            });

        let header: Element<'_, Message> = if self.window_width < 760.0 {
            column![
                text("Extensions").size(24).color(p.text),
                row![install_js_btn, load_unpacked_btn].spacing(8),
            ]
            .spacing(10)
            .into()
        } else {
            row![
                text("Extensions").size(24).color(p.text),
                Space::new().width(Length::Fill),
                install_js_btn,
                load_unpacked_btn,
            ]
            .spacing(10)
            .align_y(Alignment::Center)
            .into()
        };

        let mut list = column![].spacing(10);
        if self.extensions_list.is_empty() {
            list = list.push(
                container(
                    column![
                        text("No extensions or userscripts installed yet.")
                            .size(14.5)
                            .color(p.text),
                        text("Paste a Chrome Web Store link, load an unpacked Manifest V3 folder, or install any .user.js userscript.")
                            .size(12.5)
                            .color(p.text_muted),
                    ]
                    .spacing(6),
                )
                .padding(24)
                .width(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(p.card)),
                    border: Border {
                        color: p.border,
                        width: 1.0,
                        radius: 12.0.into(),
                    },
                    ..container::Style::default()
                }),
            );
        } else {
            for ext in &self.extensions_list {
                let id_toggle = ext.id.clone();
                let id_remove = ext.id.clone();
                let kind_label = match ext.kind {
                    crate::browser::extensions::ExtensionKind::Userscript => "Userscript",
                    crate::browser::extensions::ExtensionKind::UnpackedMv3 => "MV3",
                    crate::browser::extensions::ExtensionKind::Chrome => "Chrome",
                };
                let matches_txt = ext.matched_summary();
                let desc = if ext.description.trim().is_empty() {
                    format!("Matches: {matches_txt}")
                } else {
                    format!("{} · Matches: {}", ext.description.trim(), matches_txt)
                };
                let enabled = ext.enabled;
                // Ixo has no extension toolbar, so a Chrome extension's popup or options page
                // opens in a tab from here.
                let open_btn: Element<'_, Message> =
                    if ext.kind == crate::browser::extensions::ExtensionKind::Chrome {
                        button(text("Open").size(12).color(p.text))
                            .on_press(Message::OpenExtensionPage(ext.id.clone()))
                            .padding([6, 10])
                            .style(move |_, status| button::Style {
                                background: Some(Background::Color(
                                    if matches!(status, button::Status::Hovered) {
                                        p.surface_hover
                                    } else {
                                        Color::TRANSPARENT
                                    },
                                )),
                                border: Border {
                                    color: p.border,
                                    width: 1.0,
                                    radius: 7.0.into(),
                                },
                                ..button::Style::default()
                            })
                            .into()
                    } else {
                        Space::new().width(0).into()
                    };

                let card = container(
                    row![
                        column![
                            row![
                                text(ext.name.clone()).size(14).color(p.text),
                                text(format!("v{}", ext.version)).size(11.5).color(p.text_muted),
                                container(text(kind_label).size(10.0).color(accent))
                                    .padding([2, 6])
                                    .style(move |_| container::Style {
                                        background: Some(Background::Color(Color::from_rgba(
                                            accent.r, accent.g, accent.b, 0.14,
                                        ))),
                                        border: Border {
                                            radius: 5.0.into(),
                                            ..Border::default()
                                        },
                                        ..container::Style::default()
                                    }),
                            ]
                            .spacing(8)
                            .align_y(Alignment::Center),
                            text(desc).size(12).color(p.text_muted),
                        ]
                        .spacing(4)
                        .width(Length::Fill),
                        open_btn,
                        iced::widget::toggler(enabled)
                            .on_toggle(move |v| Message::ToggleExtension(id_toggle.clone(), v))
                            .size(18.0),
                        button(text("Remove").size(12).color(Color::from_rgb(0.95, 0.42, 0.42)))
                            .on_press(Message::RemoveExtension(id_remove))
                            .padding([6, 10])
                            .style(move |_, status| button::Style {
                                background: Some(Background::Color(if matches!(
                                    status,
                                    button::Status::Hovered
                                ) {
                                    Color::from_rgba(0.92, 0.28, 0.28, 0.16)
                                } else {
                                    Color::TRANSPARENT
                                })),
                                border: Border {
                                    color: p.border,
                                    width: 1.0,
                                    radius: 7.0.into(),
                                },
                                ..button::Style::default()
                            }),
                    ]
                    .spacing(12)
                    .align_y(Alignment::Center),
                )
                .padding([14, 16])
                .width(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(p.card)),
                    border: Border {
                        color: p.border,
                        width: 1.0,
                        radius: 12.0.into(),
                    },
                    ..container::Style::default()
                });
                list = list.push(card);
            }
        }

        let mut body = column![
            header,
            text("Chrome extensions (Manifest V3, from the Web Store or an unpacked folder) and userscripts (.user.js). Chrome extensions activate after restarting Ixo. Clicking any .user.js link on the web auto-installs here.")
                .size(12.5)
                .color(p.text_muted),
            row![
                text_input("Paste a Chrome Web Store link or a .user.js URL…", &self.extensions_url_input)
                    .on_input(Message::ExtensionUrlInputChanged)
                    .on_submit(Message::InstallExtensionFromUrl)
                    .padding([8, 12])
                    .size(12.5)
                    .width(Length::Fill)
                    .style(move |_, status| {
                        let focused = matches!(status, text_input::Status::Focused { .. });
                        text_input::Style {
                            background: Background::Color(p.pill_bg),
                            border: Border {
                                color: if focused { accent } else { p.border },
                                width: 1.0,
                                radius: 8.0.into(),
                            },
                            icon: p.text_muted,
                            placeholder: p.text_muted,
                            value: p.text,
                            selection: Color::from_rgba(accent.r, accent.g, accent.b, 0.35),
                        }
                    }),
                button(text("Install URL").size(12.5).color(p.text))
                    .on_press(Message::InstallExtensionFromUrl)
                    .padding([8, 14])
                    .style(move |_, status| {
                        let hov = matches!(status, button::Status::Hovered | button::Status::Pressed);
                        button::Style {
                            background: Some(Background::Color(if hov {
                                p.surface_hover
                            } else {
                                p.pill_bg
                            })),
                            border: Border {
                                color: if hov { accent } else { p.border },
                                width: 1.0,
                                radius: 8.0.into(),
                            },
                            ..button::Style::default()
                        }
                    }),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        ]
        .spacing(12)
        .padding(if self.window_width < 760.0 { 16 } else { 32 })
        .width(Length::Fill)
        .max_width(860);

        if let Some(ref msg) = self.extensions_status_msg {
            body = body.push(
                container(text(msg.clone()).size(12).color(accent))
                    .padding([8, 12])
                    .width(Length::Fill)
                    .style(move |_| container::Style {
                        background: Some(Background::Color(Color::from_rgba(
                            accent.r, accent.g, accent.b, 0.10,
                        ))),
                        border: Border {
                            color: Color::from_rgba(accent.r, accent.g, accent.b, 0.30),
                            width: 1.0,
                            radius: 8.0.into(),
                        },
                        ..container::Style::default()
                    }),
            );
        }

        // Search the lists below, or the whole Chrome Web Store in a tab.
        let query = self.extensions_search.trim().to_lowercase();
        let matches_query = |name: &str, category: &str, description: &str| {
            query.is_empty()
                || name.to_lowercase().contains(&query)
                || category.to_lowercase().contains(&query)
                || description.to_lowercase().contains(&query)
        };
        let search_row = row![
            text_input("Search extensions…", &self.extensions_search)
                .on_input(Message::ExtensionSearchChanged)
                .on_submit(Message::SearchWebStore)
                .padding([8, 12])
                .size(12.5)
                .width(Length::Fill)
                .style(move |_, status| {
                    let focused = matches!(status, text_input::Status::Focused { .. });
                    text_input::Style {
                        background: Background::Color(p.pill_bg),
                        border: Border {
                            color: if focused { accent } else { p.border },
                            width: 1.0,
                            radius: 8.0.into(),
                        },
                        icon: p.text_muted,
                        placeholder: p.text_muted,
                        value: p.text,
                        selection: Color::from_rgba(accent.r, accent.g, accent.b, 0.35),
                    }
                }),
            button(text("Search Chrome Web Store").size(12.5).color(p.text))
                .on_press(Message::SearchWebStore)
                .padding([8, 14])
                .style(move |_, status| {
                    let hov = matches!(status, button::Status::Hovered | button::Status::Pressed);
                    button::Style {
                        background: Some(Background::Color(if hov {
                            p.surface_hover
                        } else {
                            p.pill_bg
                        })),
                        border: Border {
                            color: if hov { accent } else { p.border },
                            width: 1.0,
                            radius: 8.0.into(),
                        },
                        ..button::Style::default()
                    }
                }),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        let mut store = column![
            Space::new().height(6),
            text("Popular on the Chrome Web Store").size(15).color(p.text),
            text("Opening an extension's page on the Web Store shows an Add to Ixo button in the toolbar. Chrome extensions start after Ixo restarts; their pages open from Open above.")
                .size(12)
                .color(p.text_muted),
            search_row,
        ]
        .spacing(8);
        let busy = self.extensions_installing.clone();
        let mut shown = 0;
        for item in crate::browser::extensions::STORE_PICKS {
            if !matches_query(item.name, item.category, item.description) {
                continue;
            }
            shown += 1;
            let already = self.extensions_list.iter().any(|e| e.id == item.store_id);
            let action: Element<'_, Message> = if already {
                container(text("Installed").size(11.5).color(p.text_muted))
                    .padding([6, 12])
                    .style(move |_| container::Style {
                        background: Some(Background::Color(p.pill_bg)),
                        border: Border {
                            color: p.border,
                            width: 1.0,
                            radius: 7.0.into(),
                        },
                        ..container::Style::default()
                    })
                    .into()
            } else {
                let this_busy = busy.as_deref() == Some(item.store_id);
                let mut b = button(
                    text(if this_busy { "Adding…" } else { "Add" })
                        .size(12)
                        .color(Color::WHITE),
                )
                .padding([6, 14])
                .style(move |_, status| button::Style {
                    background: Some(Background::Color(if matches!(
                        status,
                        button::Status::Hovered | button::Status::Pressed
                    ) {
                        Color::from_rgba(accent.r, accent.g, accent.b, 0.88)
                    } else {
                        accent
                    })),
                    border: Border {
                        radius: 7.0.into(),
                        ..Border::default()
                    },
                    ..button::Style::default()
                });
                if busy.is_none() {
                    b = b.on_press(Message::InstallStorePick(item.store_id.to_string()));
                }
                b.into()
            };
            store = store.push(
                container(
                    row![
                        column![
                            row![
                                text(item.name).size(13.5).color(p.text),
                                container(text(item.category).size(10.0).color(p.text_muted))
                                    .padding([2, 6])
                                    .style(move |_| container::Style {
                                        background: Some(Background::Color(p.pill_bg)),
                                        border: Border {
                                            radius: 5.0.into(),
                                            ..Border::default()
                                        },
                                        ..container::Style::default()
                                    }),
                            ]
                            .spacing(8)
                            .align_y(Alignment::Center),
                            text(item.description).size(12).color(p.text_muted),
                        ]
                        .spacing(4)
                        .width(Length::Fill),
                        action,
                    ]
                    .spacing(12)
                    .align_y(Alignment::Center),
                )
                .padding([12, 16])
                .width(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(p.card)),
                    border: Border {
                        color: p.border,
                        width: 1.0,
                        radius: 12.0.into(),
                    },
                    ..container::Style::default()
                }),
            );
        }
        if shown == 0 {
            store = store.push(
                text("No match in this list. Press Enter or Search Chrome Web Store to look on the Web Store.")
                    .size(12)
                    .color(p.text_muted),
            );
        }
        // Built-in Curated Gallery (1-Click Install, 0 MB idle)
        let mut gallery = column![
            Space::new().height(6),
            text("Discover — 1-Click Built-in Extensions (0 MB idle)")
                .size(15)
                .color(p.text),
        ]
        .spacing(8);

        for item in crate::browser::extensions::CURATED_EXTENSIONS {
            if !matches_query(item.name, item.category, item.description) {
                continue;
            }
            let already = self.extensions_list.iter().any(|e| e.id == item.id);
            let cid = item.id.to_string();
            let action: Element<'_, Message> = if already {
                container(text("Installed").size(11.5).color(p.text_muted))
                    .padding([6, 12])
                    .style(move |_| container::Style {
                        background: Some(Background::Color(p.pill_bg)),
                        border: Border {
                            color: p.border,
                            width: 1.0,
                            radius: 7.0.into(),
                        },
                        ..container::Style::default()
                    })
                    .into()
            } else {
                button(text("Install").size(12).color(Color::WHITE))
                    .on_press(Message::InstallCuratedExtension(cid))
                    .padding([6, 14])
                    .style(move |_, status| button::Style {
                        background: Some(Background::Color(if matches!(
                            status,
                            button::Status::Hovered | button::Status::Pressed
                        ) {
                            Color::from_rgba(accent.r, accent.g, accent.b, 0.88)
                        } else {
                            accent
                        })),
                        border: Border {
                            radius: 7.0.into(),
                            ..Border::default()
                        },
                        ..button::Style::default()
                    })
                    .into()
            };

            gallery = gallery.push(
                container(
                    row![
                        column![
                            row![
                                text(item.name).size(13.5).color(p.text),
                                container(text(item.category).size(10.0).color(p.text_muted))
                                    .padding([2, 6])
                                    .style(move |_| container::Style {
                                        background: Some(Background::Color(p.pill_bg)),
                                        border: Border {
                                            radius: 5.0.into(),
                                            ..Border::default()
                                        },
                                        ..container::Style::default()
                                    }),
                            ]
                            .spacing(8)
                            .align_y(Alignment::Center),
                            text(item.description).size(12).color(p.text_muted),
                        ]
                        .spacing(4)
                        .width(Length::Fill),
                        action,
                    ]
                    .spacing(12)
                    .align_y(Alignment::Center),
                )
                .padding([12, 16])
                .width(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(p.card)),
                    border: Border {
                        color: p.border,
                        width: 1.0,
                        radius: 12.0.into(),
                    },
                    ..container::Style::default()
                }),
            );
        }

        let scroll_content = column![list, store, gallery].spacing(14).width(Length::Fill);

        body = body.push(crate::ui::viewport::boost_scrollable(
            scrollable(scroll_content)
                .direction(Self::slim_scrollbar_dir())
                .style(Self::slim_scrollbar_style(p.is_light))
                .height(Length::Fill),
        ));

        container(body)
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(p.page_bg)),
                ..container::Style::default()
            })
            .into()
    }

    /// Cached handle for the transparent Night Owl mascot cutout (decoded lazily on first view).
    pub(super) fn mascot_owl_handle() -> image::Handle {
        static HANDLE: std::sync::OnceLock<image::Handle> = std::sync::OnceLock::new();
        HANDLE
            .get_or_init(|| {
                image::Handle::from_bytes(include_bytes!("../../assets/mascot_owl.png").as_slice())
            })
            .clone()
    }

    /// Post-update "What's New" editorial split page (`ixo://whats-new`, 0 MB CEF RAM).
    /// Left column showcases Ixo + full borderless Night Owl mascot; right column presents
    /// centered typographic release notes loaded from `docs/WHATS_NEW.toml` with a subtle
    /// 420ms exponential ease-out entrance animation (0% idle CPU once settled).
    pub(super) fn view_whats_new_page(&self) -> Element<'_, Message> {
        use crate::browser::updater::{current_release_notes, ReleaseHighlight, CURRENT_VERSION};

        let p = self.palette();
        let accent = self.ui_accent();
        let notes = current_release_notes();
        let is_narrow = self.window_width < 820.0;

        // Subtle 420ms exponential ease-out entrance (0.0 -> 1.0), settles to 1.0 with 0% idle CPU.
        let ease = match self.whats_new_anim {
            Some(started) => {
                let t = (started.elapsed().as_secs_f32() / 0.42).clamp(0.0, 1.0);
                1.0 - (1.0 - t).powi(3)
            }
            None => 1.0,
        };
        let owl_shift = (1.0 - ease) * 14.0;
        let prose_shift = (1.0 - ease) * 18.0;
        let fade = |c: Color| Color {
            a: c.a * (0.20 + 0.80 * ease),
            ..c
        };

        let text_col = fade(p.text);
        let muted_col = fade(p.text_muted);
        let accent_col = fade(accent);

        let semibold = iced::Font {
            weight: iced::font::Weight::Semibold,
            ..iced::Font::DEFAULT
        };
        let medium = iced::Font {
            weight: iced::font::Weight::Medium,
            ..iced::Font::DEFAULT
        };

        let brand_header = row![
            image(self.logo_start_handle.clone())
                .width(Length::Fixed(48.0))
                .height(Length::Fixed(48.0))
                .content_fit(iced::ContentFit::Contain),
            text("Ixo").size(34).font(semibold).color(text_col),
        ]
        .spacing(12)
        .align_y(Alignment::Center);

        let mascot_size = if is_narrow {
            170.0
        } else {
            (self.window_width * 0.22).clamp(210.0, 310.0)
        };
        let mascot = container(
            image(Self::mascot_owl_handle())
                .width(Length::Fixed(mascot_size))
                .height(Length::Fixed(mascot_size))
                .content_fit(iced::ContentFit::Contain),
        )
        .padding(iced::Padding {
            top: owl_shift,
            right: 0.0,
            bottom: 0.0,
            left: 0.0,
        });

        let quiet_link = |label: &'static str, msg: Message| -> Element<'_, Message> {
            button(text(label).size(12.5).color(muted_col))
                .on_press(msg)
                .padding([6, 10])
                .style(move |_, status| button::Style {
                    background: if matches!(status, button::Status::Hovered) {
                        Some(Background::Color(p.hover_overlay))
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

        let left_actions = column![
            button(text("Start Browsing").size(13.5).font(medium).color(Color::BLACK))
                .on_press(Message::UpdaterDismissWhatsNew)
                .padding([10, 24])
                .style(move |_, status| Self::themed_accent_btn_style(accent, status, 9.0)),
            row![
                quiet_link("Release Notes", Message::UpdaterOpenReleaseNotes),
                text("·").size(12).color(p.border_strong),
                quiet_link(
                    "Update Settings",
                    Message::OpenInternalPage("ixo://settings".to_string()),
                ),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        ]
        .spacing(12)
        .align_x(Alignment::Center);

        let left_panel = container(
            column![
                brand_header,
                Space::new().height(if is_narrow {
                    Length::Fixed(18.0)
                } else {
                    Length::Fill
                }),
                mascot,
                Space::new().height(if is_narrow {
                    Length::Fixed(18.0)
                } else {
                    Length::Fill
                }),
                left_actions,
            ]
            .align_x(Alignment::Center)
            .width(Length::Fill)
            .height(if is_narrow {
                Length::Shrink
            } else {
                Length::Fill
            }),
        )
        .padding(if is_narrow { [32, 24] } else { [40, 32] })
        .width(if is_narrow {
            Length::Fill
        } else {
            Length::FillPortion(5)
        })
        .height(if is_narrow {
            Length::Shrink
        } else {
            Length::Fill
        })
        .style(move |_| container::Style {
            background: Some(Background::Color(p.chrome)),
            ..container::Style::default()
        });

        let build_prose_section =
            |heading: &'static str, heading_col: Color, items: &'static [ReleaseHighlight]| -> Element<'_, Message> {
                let mut col = column![text(heading).size(12.5).font(semibold).color(heading_col)]
                    .spacing(16)
                    .width(Length::Fill);
                for item in items {
                    col = col.push(
                        column![
                            text(&item.title).size(15.5).font(medium).color(text_col),
                            text(&item.summary).size(13.5).color(muted_col),
                        ]
                        .spacing(5)
                        .width(Length::Fill),
                    );
                }
                col.into()
            };

        let hairline = || {
            container(Space::new().width(Length::Fill).height(Length::Fixed(1.0))).style(move |_| {
                container::Style {
                    background: Some(Background::Color(p.divider)),
                    ..container::Style::default()
                }
            })
        };

        let right_prose = column![
            column![
                text("What's New").size(30).font(semibold).color(text_col),
                text(format!("Version {CURRENT_VERSION}"))
                    .size(14.5)
                    .font(medium)
                    .color(accent_col),
            ]
            .spacing(4),
            text(&notes.tagline).size(14).color(muted_col),
            Space::new().height(4),
            hairline(),
            Space::new().height(4),
            build_prose_section("New in this release", accent_col, &notes.new),
            Space::new().height(8),
            hairline(),
            Space::new().height(4),
            build_prose_section("Fixes & Performance", muted_col, &notes.fixes),
            Space::new().height(12),
            text("Ixo checks for updates quietly in the background and verifies every download with SHA-256.")
                .size(12)
                .color(muted_col),
        ]
        .spacing(16)
        .max_width(620)
        .width(Length::Fill);

        let right_body = container(right_prose)
            .padding(iced::Padding {
                top: (if is_narrow { 28.0 } else { 52.0 }) + prose_shift,
                right: if is_narrow { 28.0 } else { 48.0 },
                bottom: if is_narrow { 32.0 } else { 48.0 },
                left: if is_narrow { 28.0 } else { 48.0 },
            })
            .width(Length::Fill)
            .center_x(Length::Fill);

        let page: Element<'_, Message> = if is_narrow {
            crate::ui::viewport::boost_scrollable(
                scrollable(column![left_panel, hairline(), right_body].width(Length::Fill))
                    .direction(Self::slim_scrollbar_dir())
                    .style(Self::slim_scrollbar_style(p.is_light))
                    .height(Length::Fill),
            )
        } else {
            let v_divider = container(Space::new().width(Length::Fixed(1.0)).height(Length::Fill))
                .style(move |_| container::Style {
                    background: Some(Background::Color(p.divider)),
                    ..container::Style::default()
                });
            let right_scroll = crate::ui::viewport::boost_scrollable(
                scrollable(right_body)
                    .direction(Self::slim_scrollbar_dir())
                    .style(Self::slim_scrollbar_style(p.is_light))
                    .width(Length::FillPortion(7))
                    .height(Length::Fill),
            );
            row![left_panel, v_divider, right_scroll]
                .width(Length::Fill)
                .height(Length::Fill)
                .into()
        };

        container(page)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(p.page_bg)),
                ..container::Style::default()
            })
            .into()
    }
}

fn open_external_label() -> &'static str {
    if cfg!(target_os = "windows") {
        "Open Page in Microsoft Edge"
    } else if cfg!(target_os = "macos") {
        "Open Page in Safari"
    } else {
        "Open Page in Another Browser"
    }
}
