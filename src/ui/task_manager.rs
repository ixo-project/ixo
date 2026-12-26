use std::collections::{HashMap, HashSet};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use iced::widget::{
    button, column, container, image, mouse_area, row, scrollable, stack, text, Space,
};
use iced::{Alignment, Background, Border, Color, Element, Length};

use crate::engine::{CdpTargetInfo, OsProcessInfo, ProcessRole};
use crate::ui::app::{
    is_internal_page, IxoApp, Message, TaskMgrContextTarget, TaskMgrRowId, TaskMgrSort,
};

fn format_mem_precise(bytes: u64) -> String {
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    if bytes == 0 {
        return "0 MB".to_string();
    }
    let b = bytes as f64;
    if b < MB {
        format!("{} KB", (bytes / 1024).max(1))
    } else if b < GB {
        format!("{:.1} MB", b / MB)
    } else {
        format!("{:.2} GB", b / GB)
    }
}

fn format_cpu_pct(pct: f32) -> String {
    if pct < 0.05 {
        "0.0%".to_string()
    } else {
        format!("{:.1}%", pct)
    }
}

fn truncate_chars(s: &str, max: usize) -> String {
    if s.chars().count() > max {
        format!("{}…", s.chars().take(max.saturating_sub(1)).collect::<String>())
    } else {
        s.to_string()
    }
}

fn target_kind_badge(kind: &str) -> (&'static str, Color) {
    match kind {
        "page" => ("Document", Color::from_rgb8(0x38, 0xbd, 0xf8)),
        "iframe" => ("Subframe", Color::from_rgb8(0xa8, 0x55, 0xf7)),
        "service_worker" => ("Service Worker", Color::from_rgb8(0x22, 0xc5, 0x5e)),
        "shared_worker" => ("Shared Worker", Color::from_rgb8(0x14, 0xb8, 0xa6)),
        "worker" => ("Worker", Color::from_rgb8(0xf5, 0x9e, 0x0b)),
        "background_page" => ("Background", Color::from_rgb8(0xf4, 0x72, 0xb6)),
        _ => ("Target", Color::from_rgb8(0x94, 0xa3, 0xb8)),
    }
}

fn role_dot_color(role: ProcessRole, accent: Color) -> Color {
    match role {
        ProcessRole::BrowserMain => accent,
        ProcessRole::Gpu => Color::from_rgb8(0x38, 0xbd, 0xf8),
        ProcessRole::NetworkService => Color::from_rgb8(0x22, 0xc5, 0x5e),
        ProcessRole::AudioService | ProcessRole::StorageService | ProcessRole::Utility => {
            Color::from_rgb8(0xa8, 0x55, 0xf7)
        }
        ProcessRole::Renderer => Color::from_rgb8(0xf5, 0x9e, 0x0b),
        ProcessRole::Zygote | ProcessRole::Subprocess => Color::from_rgb8(0x71, 0x71, 0x7a),
    }
}

impl IxoApp {
    pub(super) fn spawn_task_manager_refresh(&mut self) {
        self.spawn_task_manager_refresh_delayed(0);
    }

    pub(super) fn spawn_task_manager_refresh_delayed(&mut self, delay_ms: u64) {
        if self
            .task_mgr_in_flight
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return;
        }
        self.task_mgr_last_poll = Instant::now();
        let tx = self.task_mgr_tx.clone();
        let flag = self.task_mgr_in_flight.clone();
        let port = crate::engine::cdp_port();
        let _ = std::thread::Builder::new()
            .name("ixo-task-mgr".to_string())
            .spawn(move || {
                if delay_ms > 0 {
                    std::thread::sleep(Duration::from_millis(delay_ms));
                }
                let snap = crate::engine::snapshot_task_manager(port);
                let _ = tx.send(snap);
                flag.store(false, Ordering::Release);
            });
    }

    /// Associates real live Chromium CDP targets (pages, OOPIF subframes, workers, service workers)
    /// to their owning open tabs / live Web Panels, plus collects any unmatched background targets.
    fn group_cdp_targets<'a>(
        &self,
        targets: &'a [CdpTargetInfo],
    ) -> (
        HashMap<u64, Vec<&'a CdpTargetInfo>>,
        HashMap<usize, Vec<&'a CdpTargetInfo>>,
        Vec<&'a CdpTargetInfo>,
    ) {
        let mut by_tab: HashMap<u64, Vec<&'a CdpTargetInfo>> = HashMap::new();
        let mut by_panel: HashMap<usize, Vec<&'a CdpTargetInfo>> = HashMap::new();
        let mut page_id_to_tab: HashMap<&'a str, u64> = HashMap::new();
        let mut page_id_to_panel: HashMap<&'a str, usize> = HashMap::new();
        let mut assigned_ids: HashSet<&'a str> = HashSet::new();

        // 1. Match "page" targets to awake web tabs (exact normalized URL first, then host)
        let mut used_page_targets: HashSet<&'a str> = HashSet::new();
        for tab in &self.tabs.tabs {
            if tab.is_sleeping() || is_internal_page(&tab.url) || tab.url.is_empty() {
                continue;
            }
            let norm_tab = crate::engine::normalize_target_url(&tab.url);
            let tab_host = crate::ui::favicon_cache::extract_host(&tab.url);
            let matched = targets
                .iter()
                .find(|t| {
                    t.kind == "page"
                        && !used_page_targets.contains(t.id.as_str())
                        && crate::engine::normalize_target_url(&t.url) == norm_tab
                })
                .or_else(|| {
                    let th = tab_host.as_deref()?;
                    targets.iter().find(|t| {
                        t.kind == "page"
                            && !used_page_targets.contains(t.id.as_str())
                            && crate::ui::favicon_cache::extract_host(&t.url).as_deref() == Some(th)
                    })
                });
            if let Some(pg) = matched {
                used_page_targets.insert(pg.id.as_str());
                assigned_ids.insert(pg.id.as_str());
                page_id_to_tab.insert(pg.id.as_str(), tab.id);
                by_tab.entry(tab.id).or_default().push(pg);
            }
        }

        // 2. Match remaining "page" targets to live Web Panels
        for (&wp_idx, _live) in &self.web_panel_views {
            let Some(cfg) = self.config.web_panels.get(wp_idx) else {
                continue;
            };
            let norm_wp = crate::engine::normalize_target_url(&cfg.url);
            let wp_host = crate::ui::favicon_cache::extract_host(&cfg.url);
            let matched = targets
                .iter()
                .find(|t| {
                    t.kind == "page"
                        && !used_page_targets.contains(t.id.as_str())
                        && crate::engine::normalize_target_url(&t.url) == norm_wp
                })
                .or_else(|| {
                    let wh = wp_host.as_deref()?;
                    targets.iter().find(|t| {
                        t.kind == "page"
                            && !used_page_targets.contains(t.id.as_str())
                            && crate::ui::favicon_cache::extract_host(&t.url).as_deref() == Some(wh)
                    })
                });
            if let Some(pg) = matched {
                used_page_targets.insert(pg.id.as_str());
                assigned_ids.insert(pg.id.as_str());
                page_id_to_panel.insert(pg.id.as_str(), wp_idx);
                by_panel.entry(wp_idx).or_default().push(pg);
            }
        }

        // 3. Attach OOPIF iframes & workers to their parent page target (by parent_id or matching host)
        let mut unmatched: Vec<&'a CdpTargetInfo> = Vec::new();
        for t in targets {
            if assigned_ids.contains(t.id.as_str()) {
                continue;
            }
            if let Some(ref pid) = t.parent_id {
                if let Some(&tid) = page_id_to_tab.get(pid.as_str()) {
                    assigned_ids.insert(t.id.as_str());
                    by_tab.entry(tid).or_default().push(t);
                    continue;
                }
                if let Some(&wp_idx) = page_id_to_panel.get(pid.as_str()) {
                    assigned_ids.insert(t.id.as_str());
                    by_panel.entry(wp_idx).or_default().push(t);
                    continue;
                }
            }
            if matches!(
                t.kind.as_str(),
                "worker" | "service_worker" | "shared_worker" | "iframe"
            ) {
                if let Some(host) = crate::ui::favicon_cache::extract_host(&t.url) {
                    if let Some(tab) = self.tabs.tabs.iter().find(|tab| {
                        !tab.is_sleeping()
                            && crate::ui::favicon_cache::extract_host(&tab.url).as_deref()
                                == Some(host.as_str())
                    }) {
                        assigned_ids.insert(t.id.as_str());
                        by_tab.entry(tab.id).or_default().push(t);
                        continue;
                    }
                    if let Some(&wp_idx) = self.web_panel_views.keys().find(|&&i| {
                        self.config
                            .web_panels
                            .get(i)
                            .and_then(|c| crate::ui::favicon_cache::extract_host(&c.url))
                            .as_deref()
                            == Some(host.as_str())
                    }) {
                        assigned_ids.insert(t.id.as_str());
                        by_panel.entry(wp_idx).or_default().push(t);
                        continue;
                    }
                }
            }
            unmatched.push(t);
        }

        (by_tab, by_panel, unmatched)
    }

    pub(super) fn view_task_manager_overlay(&self) -> Option<Element<'_, Message>> {
        if !self.task_mgr_open {
            return None;
        }
        let p = self.palette();
        let accent = self.ui_accent();
        let is_light = self.is_light_theme();
        let danger = Color::from_rgb8(0xf8, 0x71, 0x71);
        let green = Color::from_rgb8(0x22, 0xc5, 0x5e);
        let amber = Color::from_rgb8(0xf5, 0x9e, 0x0b);

        let snap = self.task_mgr_snapshot.as_ref();
        let total_ram = snap
            .map(|s| s.total_mem_bytes)
            .unwrap_or(self.cached_process_ram_bytes);
        let total_cpu = snap.map(|s| s.total_cpu_percent).unwrap_or(0.0);
        let os_proc_count = snap.map(|s| s.processes.len()).unwrap_or(0);
        let global_stats = crate::engine::global_window_stats_snapshot();
        let (awake_tabs, sleeping_tabs, window_count) = if global_stats.window_count > 0 {
            (
                global_stats.awake_tabs,
                global_stats.sleeping_tabs,
                global_stats.window_count,
            )
        } else {
            (
                self.tabs
                    .tabs
                    .iter()
                    .filter(|t| !t.is_sleeping() && !is_internal_page(&t.url) && !t.url.is_empty())
                    .count(),
                self.tabs.tabs.iter().filter(|t| t.is_sleeping()).count(),
                1,
            )
        };
        let cdp_targets: &[CdpTargetInfo] =
            snap.map(|s| s.cdp_targets.as_slice()).unwrap_or(&[]);
        let proc_by_pid: HashMap<u32, &OsProcessInfo> = snap
            .map(|s| s.processes.iter().map(|pr| (pr.pid, pr)).collect())
            .unwrap_or_default();
        let mut pid_share_counts: HashMap<u32, usize> = HashMap::new();
        if let Some(s) = snap {
            for &pid in s.tab_pids.values() {
                *pid_share_counts.entry(pid).or_insert(0) += 1;
            }
        }

        let (targets_by_tab, targets_by_panel, unmatched_targets) =
            self.group_cdp_targets(cdp_targets);

        let modal_w = (self.window_width - 72.0).clamp(620.0, 860.0);
        let modal_h = (self.window_height - 84.0).clamp(420.0, 620.0);

        // ── Header + Live Real Telemetry Summary ────────────────────────────
        let header = row![
            row![
                image(self.logo_tab_handle.clone())
                    .width(Length::Fixed(20.0))
                    .height(Length::Fixed(20.0)),
                column![
                    text("Ixo Task Manager").size(15.5).color(p.text),
                    text(if os_proc_count > 0 {
                        if window_count > 1 {
                            format!(
                                "{os_proc_count} real OS processes · {awake_tabs} awake · {sleeping_tabs} sleeping · {window_count} windows"
                            )
                        } else {
                            format!(
                                "{os_proc_count} real OS processes · {awake_tabs} awake · {sleeping_tabs} sleeping"
                            )
                        }
                    } else {
                        "Scanning real OS processes & Chromium targets…".to_string()
                    })
                    .size(11.0)
                    .color(p.text_muted),
                ]
                .spacing(1),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
            Space::new().width(Length::Fill),
            // Real Total CPU pill
            container(
                row![
                    text("CPU").size(10.5).color(p.text_muted),
                    text(format_cpu_pct(total_cpu)).size(12.5).color(if total_cpu >= 35.0 {
                        danger
                    } else if total_cpu >= 15.0 {
                        amber
                    } else {
                        p.text
                    }),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding([5, 10])
            .style(move |_| container::Style {
                background: Some(Background::Color(p.surface)),
                border: Border {
                    color: p.border,
                    width: 1.0,
                    radius: 8.0.into(),
                },
                ..container::Style::default()
            }),
            // Real Total RAM pill
            container(
                row![
                    text("RAM").size(10.5).color(p.text_muted),
                    text(if total_ram > 0 {
                        format_mem_precise(total_ram)
                    } else {
                        "Measuring…".to_string()
                    })
                    .size(12.5)
                    .color(accent),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding([5, 10])
            .style(move |_| container::Style {
                background: Some(Background::Color(p.surface)),
                border: Border {
                    color: p.border,
                    width: 1.0,
                    radius: 8.0.into(),
                },
                ..container::Style::default()
            }),
            button(
                image(self.icons.reload.clone())
                    .width(Length::Fixed(13.0))
                    .height(Length::Fixed(13.0)),
            )
            .on_press(Message::RefreshTaskManager)
            .padding([6, 8])
            .style(move |_, st| button::Style {
                background: Some(Background::Color(if matches!(st, button::Status::Hovered) {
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
            button(
                image(self.icons.close.clone())
                    .width(Length::Fixed(12.0))
                    .height(Length::Fixed(12.0)),
            )
            .on_press(Message::CloseTaskManager)
            .padding([7, 9])
            .style(move |_, st| button::Style {
                background: Some(Background::Color(if matches!(st, button::Status::Hovered) {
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
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        // ── Sortable Table Header (Windows Task Manager style) ──────────────
        let sort_arrow = |col: TaskMgrSort| -> &'static str {
            if self.task_mgr_sort == col {
                if self.task_mgr_sort_desc {
                    " ▾"
                } else {
                    " ▴"
                }
            } else {
                ""
            }
        };
        let hdr_btn = |label: String,
                       col: TaskMgrSort,
                       w: Length,
                       align_right: bool|
         -> Element<'_, Message> {
            let active_col = self.task_mgr_sort == col;
            let txt = text(label)
                .size(11.0)
                .color(if active_col { accent } else { p.text_muted });
            let inner: Element<'_, Message> = if align_right {
                container(txt).width(Length::Fill).align_x(Alignment::End).into()
            } else {
                container(txt).width(Length::Fill).into()
            };
            button(inner)
                .on_press(Message::TaskMgrSetSort(col))
                .padding([6, 8])
                .width(w)
                .style(move |_, st| button::Style {
                    background: if matches!(st, button::Status::Hovered) {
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

        let table_header = container(
            row![
                hdr_btn(
                    format!("Task / Process{}", sort_arrow(TaskMgrSort::Name)),
                    TaskMgrSort::Name,
                    Length::Fill,
                    false
                ),
                hdr_btn(
                    format!("PID{}", sort_arrow(TaskMgrSort::Pid)),
                    TaskMgrSort::Pid,
                    Length::Fixed(78.0),
                    true
                ),
                hdr_btn(
                    format!("CPU{}", sort_arrow(TaskMgrSort::Cpu)),
                    TaskMgrSort::Cpu,
                    Length::Fixed(74.0),
                    true
                ),
                hdr_btn(
                    format!("Memory{}", sort_arrow(TaskMgrSort::Memory)),
                    TaskMgrSort::Memory,
                    Length::Fixed(108.0),
                    true
                ),
            ]
            .spacing(4)
            .align_y(Alignment::Center),
        )
        .padding([2, 8])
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

        let section_label = |label: String| -> Element<'_, Message> {
            container(text(label).size(10.5).color(p.text_muted))
                .padding(iced::Padding {
                    top: 8.0,
                    right: 8.0,
                    bottom: 3.0,
                    left: 8.0,
                })
                .into()
        };

        // Helper to build a single Tab row + optional expanded CDP child rows
        let build_tab_rows = |list: &mut Vec<Element<'_, Message>>,
                              tab: &crate::tab::Tab,
                              is_current: bool| {
            let tid = tab.id;
            let expand_key = format!("tab:{tid}");
            let children = targets_by_tab.get(&tid).map(|v| v.as_slice()).unwrap_or(&[]);
            let has_children = !tab.is_sleeping() && !children.is_empty();
            let is_expanded = has_children && self.task_mgr_expanded.contains(&expand_key);
            let is_selected = self.task_mgr_selected == Some(TaskMgrRowId::Tab(tid));

            let tab_heap_bytes: u64 = if tab.is_sleeping() || is_internal_page(&tab.url) {
                0
            } else {
                let cdp_sum: u64 = children.iter().map(|c| c.js_heap_bytes).sum();
                if cdp_sum > 0 {
                    cdp_sum
                } else {
                    tab.mem_bytes
                }
            };

            let tab_pid = if tab.is_sleeping() || is_internal_page(&tab.url) {
                None
            } else {
                snap.and_then(|s| s.tab_pids.get(&tid).copied())
            };
            let tab_os_proc = tab_pid.and_then(|pid| proc_by_pid.get(&pid).copied());
            let pid_shared = tab_pid
                .and_then(|pid| pid_share_counts.get(&pid).copied())
                .unwrap_or(1)
                > 1;

            let ws_name = self
                .tabs
                .workspaces
                .iter()
                .find(|w| w.id == tab.workspace_id)
                .map(|w| w.name.as_str())
                .unwrap_or("Space");

            let title_display = if tab.title.trim().is_empty() {
                tab.url.clone()
            } else {
                tab.title.clone()
            };
            let host = crate::ui::favicon_cache::extract_host(&tab.url)
                .unwrap_or_else(|| tab.url.clone());

            let heap_suffix = if tab_os_proc.is_some() && tab_heap_bytes > 0 {
                format!(" · {} JS", format_mem_precise(tab_heap_bytes))
            } else {
                String::new()
            };
            let status_txt = if tab.is_sleeping() {
                format!("{ws_name} · Sleeping (0 MB)")
            } else if is_internal_page(&tab.url) {
                format!("{ws_name} · Native Rust UI")
            } else if tab.is_audio_playing {
                format!("{ws_name} · Playing Audio · {host}{heap_suffix}")
            } else if is_current {
                format!("{ws_name} · Active Tab · {host}{heap_suffix}")
            } else {
                format!("{ws_name} · {host}{heap_suffix}")
            };

            let chevron: Element<'_, Message> = if has_children {
                button(
                    text(if is_expanded { "▾" } else { "▸" })
                        .size(12.0)
                        .color(p.text_muted),
                )
                .on_press(Message::TaskMgrToggleExpand(expand_key.clone()))
                .padding([2, 5])
                .style(|_, _| button::Style {
                    background: None,
                    ..button::Style::default()
                })
                .into()
            } else {
                Space::new().width(Length::Fixed(18.0)).into()
            };

            let mem_text = if tab.is_sleeping() || is_internal_page(&tab.url) {
                "0 MB".to_string()
            } else if let Some(pr) = tab_os_proc {
                if pid_shared {
                    format!("{} (shared)", format_mem_precise(pr.mem_bytes))
                } else {
                    format_mem_precise(pr.mem_bytes)
                }
            } else if tab_heap_bytes > 0 {
                format!("{} JS", format_mem_precise(tab_heap_bytes))
            } else {
                "Awake".to_string()
            };
            let mem_col = if tab.is_sleeping() || is_internal_page(&tab.url) {
                green
            } else if let Some(pr) = tab_os_proc {
                if pr.mem_bytes >= 450 * 1024 * 1024 {
                    amber
                } else {
                    p.text
                }
            } else if tab_heap_bytes >= 150 * 1024 * 1024 {
                amber
            } else {
                p.text
            };

            let pid_text = if tab.is_sleeping() {
                "Sleep".to_string()
            } else if is_internal_page(&tab.url) {
                "Native".to_string()
            } else if let Some(pid) = tab_pid {
                format!("{pid}")
            } else {
                "Tab".to_string()
            };
            let (cpu_text, cpu_col) = if let Some(pr) = tab_os_proc {
                let col = if pr.cpu_percent >= 25.0 {
                    danger
                } else if pr.cpu_percent >= 10.0 {
                    amber
                } else {
                    p.text_muted
                };
                (format_cpu_pct(pr.cpu_percent), col)
            } else {
                ("—".to_string(), p.text_muted)
            };

            let mut title_row = row![
                text(truncate_chars(&title_display, 44))
                    .size(12.5)
                    .color(if tab.is_sleeping() { p.text_muted } else { p.text })
                    .wrapping(text::Wrapping::None),
            ]
            .spacing(6)
            .align_y(Alignment::Center);

            if is_current {
                title_row = title_row.push(
                    container(text("Current").size(9.5).color(accent))
                        .padding([1, 6])
                        .style(move |_| container::Style {
                            background: Some(Background::Color(Color::from_rgba(
                                accent.r, accent.g, accent.b, 0.16,
                            ))),
                            border: Border {
                                radius: 5.0.into(),
                                ..Border::default()
                            },
                            ..container::Style::default()
                        }),
                );
            }
            if children.len() >= 2 {
                title_row = title_row.push(
                    text(format!("({})", children.len()))
                        .size(11.0)
                        .color(p.text_muted),
                );
            }

            let row_bg = if is_selected {
                Color::from_rgba(accent.r, accent.g, accent.b, 0.15)
            } else if is_current {
                Color::from_rgba(accent.r, accent.g, accent.b, 0.06)
            } else {
                Color::TRANSPARENT
            };
            let row_border = if is_selected {
                Color::from_rgba(accent.r, accent.g, accent.b, 0.45)
            } else {
                Color::TRANSPARENT
            };

            let row_widget = container(
                row![
                    chevron,
                    self.tab_visual(&tab.url, is_internal_page(&tab.url), 15.0),
                    column![
                        title_row,
                        text(truncate_chars(&status_txt, 56))
                            .size(10.5)
                            .color(p.text_muted)
                            .wrapping(text::Wrapping::None),
                    ]
                    .spacing(1)
                    .width(Length::Fill),
                    container(text(pid_text).size(11.0).color(p.text_muted))
                        .width(Length::Fixed(78.0))
                        .align_x(Alignment::End),
                    container(text(cpu_text).size(11.5).color(cpu_col))
                        .width(Length::Fixed(74.0))
                        .align_x(Alignment::End),
                    container(text(mem_text).size(11.5).color(mem_col))
                        .width(Length::Fixed(108.0))
                        .align_x(Alignment::End),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding([6, 8])
            .width(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(row_bg)),
                border: Border {
                    color: row_border,
                    width: 1.0,
                    radius: 8.0.into(),
                },
                ..container::Style::default()
            });

            let ctx = TaskMgrContextTarget::Tab {
                tab_id: tid,
                title: title_display,
                url: tab.url.clone(),
                is_sleeping: tab.is_sleeping(),
                is_active: Some(tid) == self.tabs.active_tab_id || Some(tid) == self.split_tab_id,
            };
            let click_msg = if is_selected && has_children {
                Message::TaskMgrToggleExpand(expand_key.clone())
            } else {
                Message::TaskMgrSelect(TaskMgrRowId::Tab(tid))
            };
            list.push(
                mouse_area(row_widget)
                    .on_press(click_msg)
                    .on_right_press(Message::TaskMgrOpenCtxMenu(ctx))
                    .into(),
            );

            // Render real CDP child targets (Document, OOPIF Subframes, Workers, Service Workers)
            if is_expanded {
                for child in children {
                    let (badge, badge_col) = target_kind_badge(&child.kind);
                    let child_sel =
                        self.task_mgr_selected == Some(TaskMgrRowId::CdpTarget(child.id.clone()));
                    let child_title = if !child.title.trim().is_empty() {
                        child.title.clone()
                    } else {
                        child.url.clone()
                    };
                    let child_mem = if child.js_heap_bytes > 0 {
                        format!("{} JS", format_mem_precise(child.js_heap_bytes))
                    } else {
                        "—".to_string()
                    };
                    let child_bg = if child_sel {
                        Color::from_rgba(accent.r, accent.g, accent.b, 0.14)
                    } else {
                        Color::TRANSPARENT
                    };
                    let child_row = container(
                        row![
                            Space::new().width(Length::Fixed(28.0)),
                            container(text(badge).size(9.5).color(badge_col))
                                .padding([1, 6])
                                .style(move |_| container::Style {
                                    background: Some(Background::Color(Color::from_rgba(
                                        badge_col.r,
                                        badge_col.g,
                                        badge_col.b,
                                        0.14,
                                    ))),
                                    border: Border {
                                        radius: 5.0.into(),
                                        ..Border::default()
                                    },
                                    ..container::Style::default()
                                }),
                            column![
                                text(truncate_chars(&child_title, 44))
                                    .size(11.5)
                                    .color(p.text)
                                    .wrapping(text::Wrapping::None),
                                text(truncate_chars(&child.url, 56))
                                    .size(10.0)
                                    .color(p.text_muted)
                                    .wrapping(text::Wrapping::None),
                            ]
                            .spacing(0)
                            .width(Length::Fill),
                            container(text("CDP").size(10.5).color(p.text_muted))
                                .width(Length::Fixed(78.0))
                                .align_x(Alignment::End),
                            container(text("—").size(11.0).color(p.text_muted))
                                .width(Length::Fixed(74.0))
                                .align_x(Alignment::End),
                            container(text(child_mem).size(11.0).color(p.text_muted))
                                .width(Length::Fixed(108.0))
                                .align_x(Alignment::End),
                        ]
                        .spacing(6)
                        .align_y(Alignment::Center),
                    )
                    .padding([4, 8])
                    .width(Length::Fill)
                    .style(move |_| container::Style {
                        background: Some(Background::Color(child_bg)),
                        border: Border {
                            color: if child_sel {
                                Color::from_rgba(accent.r, accent.g, accent.b, 0.40)
                            } else {
                                Color::TRANSPARENT
                            },
                            width: 1.0,
                            radius: 7.0.into(),
                        },
                        ..container::Style::default()
                    });

                    let child_ctx = TaskMgrContextTarget::CdpTarget {
                        target_id: child.id.clone(),
                        kind: child.kind.clone(),
                        title: child_title,
                        url: child.url.clone(),
                        parent_tab_id: Some(tid),
                    };
                    list.push(
                        mouse_area(child_row)
                            .on_press(Message::TaskMgrSelect(TaskMgrRowId::CdpTarget(
                                child.id.clone(),
                            )))
                            .on_right_press(Message::TaskMgrOpenCtxMenu(child_ctx))
                            .into(),
                    );
                }
            }
        };

        let mut rows: Vec<Element<'_, Message>> = Vec::new();

        // ── Section 1: Current Tab (always right at the top!) ───────────────
        if let Some(active_tab) = self.tabs.active_tab() {
            rows.push(section_label("CURRENT TAB".to_string()));
            build_tab_rows(&mut rows, active_tab, true);
        }

        // ── Section 2: All Other Tabs & Live Side Panels ────────────────────
        let active_id = self.tabs.active_tab_id;
        let mut other_tabs: Vec<&crate::tab::Tab> = self
            .tabs
            .tabs
            .iter()
            .filter(|t| Some(t.id) != active_id)
            .collect();

        let tab_mem_key = |t: &crate::tab::Tab| -> u64 {
            if t.is_sleeping() || is_internal_page(&t.url) {
                0
            } else {
                if let Some(pid) = snap.and_then(|s| s.tab_pids.get(&t.id).copied()) {
                    if let Some(pr) = proc_by_pid.get(&pid) {
                        return pr.mem_bytes;
                    }
                }
                let cdp_sum: u64 = targets_by_tab
                    .get(&t.id)
                    .map(|v| v.iter().map(|c| c.js_heap_bytes).sum())
                    .unwrap_or(0);
                cdp_sum.max(t.mem_bytes)
            }
        };
        let tab_cpu_key = |t: &crate::tab::Tab| -> f32 {
            if t.is_sleeping() || is_internal_page(&t.url) {
                0.0
            } else {
                snap.and_then(|s| s.tab_pids.get(&t.id).copied())
                    .and_then(|pid| proc_by_pid.get(&pid))
                    .map(|pr| pr.cpu_percent)
                    .unwrap_or(0.0)
            }
        };
        let tab_pid_key = |t: &crate::tab::Tab| -> u32 {
            if t.is_sleeping() || is_internal_page(&t.url) {
                0
            } else {
                snap.and_then(|s| s.tab_pids.get(&t.id).copied()).unwrap_or(0)
            }
        };
        other_tabs.sort_by(|a, b| {
            let ord = match self.task_mgr_sort {
                TaskMgrSort::Name => a
                    .title
                    .to_ascii_lowercase()
                    .cmp(&b.title.to_ascii_lowercase()),
                TaskMgrSort::Cpu => tab_cpu_key(a)
                    .partial_cmp(&tab_cpu_key(b))
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then_with(|| tab_mem_key(a).cmp(&tab_mem_key(b))),
                TaskMgrSort::Pid => tab_pid_key(a)
                    .cmp(&tab_pid_key(b))
                    .then_with(|| (!a.is_sleeping()).cmp(&(!b.is_sleeping()))),
                TaskMgrSort::Memory => {
                    tab_mem_key(a).cmp(&tab_mem_key(b)).then_with(|| {
                        (!a.is_sleeping()).cmp(&(!b.is_sleeping()))
                    })
                }
            };
            if self.task_mgr_sort_desc {
                ord.reverse()
            } else {
                ord
            }
        });

        let panel_count = self.web_panel_views.len();
        if !other_tabs.is_empty() || panel_count > 0 {
            rows.push(section_label(format!(
                "ALL TABS & PANELS ({} tabs{})",
                other_tabs.len(),
                if panel_count > 0 {
                    format!(", {panel_count} live panels")
                } else {
                    String::new()
                }
            )));
            for tab in other_tabs {
                build_tab_rows(&mut rows, tab, false);
            }
            // Live Web Panels
            let mut panel_idxs: Vec<usize> = self.web_panel_views.keys().copied().collect();
            panel_idxs.sort_unstable();
            for wp_idx in panel_idxs {
                let Some(cfg) = self.config.web_panels.get(wp_idx) else {
                    continue;
                };
                let expand_key = format!("panel:{wp_idx}");
                let wp_children = targets_by_panel
                    .get(&wp_idx)
                    .map(|v| v.as_slice())
                    .unwrap_or(&[]);
                let has_children = !wp_children.is_empty();
                let is_expanded = has_children && self.task_mgr_expanded.contains(&expand_key);
                let is_sel = self.task_mgr_selected == Some(TaskMgrRowId::WebPanel(wp_idx));
                let wp_heap: u64 = wp_children.iter().map(|c| c.js_heap_bytes).sum();
                let wp_pid = self
                    .web_panel_views
                    .get(&wp_idx)
                    .and_then(|live| snap.and_then(|s| s.tab_pids.get(&live.tab_id).copied()));
                let wp_os_proc = wp_pid.and_then(|pid| proc_by_pid.get(&pid).copied());
                let wp_pid_shared = wp_pid
                    .and_then(|pid| pid_share_counts.get(&pid).copied())
                    .unwrap_or(1)
                    > 1;
                let row_bg = if is_sel {
                    Color::from_rgba(accent.r, accent.g, accent.b, 0.15)
                } else {
                    Color::TRANSPARENT
                };

                let chevron: Element<'_, Message> = if has_children {
                    button(
                        text(if is_expanded { "▾" } else { "▸" })
                            .size(12.0)
                            .color(p.text_muted),
                    )
                    .on_press(Message::TaskMgrToggleExpand(expand_key))
                    .padding([2, 5])
                    .style(|_, _| button::Style {
                        background: None,
                        ..button::Style::default()
                    })
                    .into()
                } else {
                    Space::new().width(Length::Fixed(18.0)).into()
                };

                let wp_pid_txt = wp_pid
                    .map(|pid| format!("{pid}"))
                    .unwrap_or_else(|| "Panel".to_string());
                let wp_cpu_txt = wp_os_proc
                    .map(|pr| format_cpu_pct(pr.cpu_percent))
                    .unwrap_or_else(|| "—".to_string());
                let wp_mem_txt = if let Some(pr) = wp_os_proc {
                    if wp_pid_shared {
                        format!("{} (shared)", format_mem_precise(pr.mem_bytes))
                    } else {
                        format_mem_precise(pr.mem_bytes)
                    }
                } else if wp_heap > 0 {
                    format!("{} JS", format_mem_precise(wp_heap))
                } else {
                    "Awake".to_string()
                };

                let wp_row = container(
                    row![
                        chevron,
                        self.tab_visual(&cfg.url, false, 15.0),
                        column![
                            row![
                                text(truncate_chars(&cfg.title, 40))
                                    .size(12.5)
                                    .color(p.text)
                                    .wrapping(text::Wrapping::None),
                                text("Side Panel").size(10.0).color(accent),
                            ]
                            .spacing(6)
                            .align_y(Alignment::Center),
                            text(truncate_chars(&cfg.url, 56))
                                .size(10.5)
                                .color(p.text_muted)
                                .wrapping(text::Wrapping::None),
                        ]
                        .spacing(1)
                        .width(Length::Fill),
                        container(text(wp_pid_txt).size(11.0).color(p.text_muted))
                            .width(Length::Fixed(78.0))
                            .align_x(Alignment::End),
                        container(text(wp_cpu_txt).size(11.5).color(p.text_muted))
                            .width(Length::Fixed(74.0))
                            .align_x(Alignment::End),
                        container(text(wp_mem_txt).size(11.5).color(p.text))
                            .width(Length::Fixed(108.0))
                            .align_x(Alignment::End),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .padding([6, 8])
                .width(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(row_bg)),
                    border: Border {
                        color: if is_sel {
                            Color::from_rgba(accent.r, accent.g, accent.b, 0.45)
                        } else {
                            Color::TRANSPARENT
                        },
                        width: 1.0,
                        radius: 8.0.into(),
                    },
                    ..container::Style::default()
                });

                let wp_click_msg = if is_sel && has_children {
                    Message::TaskMgrToggleExpand(format!("panel:{wp_idx}"))
                } else {
                    Message::TaskMgrSelect(TaskMgrRowId::WebPanel(wp_idx))
                };
                rows.push(
                    mouse_area(wp_row)
                        .on_press(wp_click_msg)
                        .on_right_press(Message::TaskMgrOpenCtxMenu(
                            TaskMgrContextTarget::WebPanel {
                                idx: wp_idx,
                                title: cfg.title.clone(),
                                url: cfg.url.clone(),
                                is_live: true,
                            },
                        ))
                        .into(),
                );
                if is_expanded {
                    for child in wp_children {
                        let (badge, badge_col) = target_kind_badge(&child.kind);
                        let child_sel = self.task_mgr_selected
                            == Some(TaskMgrRowId::CdpTarget(child.id.clone()));
                        let child_title = if !child.title.trim().is_empty() {
                            child.title.clone()
                        } else {
                            child.url.clone()
                        };
                        let child_mem = if child.js_heap_bytes > 0 {
                            format!("{} JS", format_mem_precise(child.js_heap_bytes))
                        } else {
                            "—".to_string()
                        };
                        let child_bg = if child_sel {
                            Color::from_rgba(accent.r, accent.g, accent.b, 0.14)
                        } else {
                            Color::TRANSPARENT
                        };
                        let child_row = container(
                            row![
                                Space::new().width(Length::Fixed(28.0)),
                                container(text(badge).size(9.5).color(badge_col))
                                    .padding([1, 6])
                                    .style(move |_| container::Style {
                                        background: Some(Background::Color(Color::from_rgba(
                                            badge_col.r,
                                            badge_col.g,
                                            badge_col.b,
                                            0.14,
                                        ))),
                                        border: Border {
                                            radius: 5.0.into(),
                                            ..Border::default()
                                        },
                                        ..container::Style::default()
                                    }),
                                text(truncate_chars(&child_title, 44))
                                    .size(11.5)
                                    .color(p.text)
                                    .wrapping(text::Wrapping::None)
                                    .width(Length::Fill),
                                container(text("CDP").size(10.5).color(p.text_muted))
                                    .width(Length::Fixed(78.0))
                                    .align_x(Alignment::End),
                                container(text("—").size(11.0).color(p.text_muted))
                                    .width(Length::Fixed(74.0))
                                    .align_x(Alignment::End),
                                container(text(child_mem).size(11.0).color(p.text_muted))
                                    .width(Length::Fixed(108.0))
                                    .align_x(Alignment::End),
                            ]
                            .spacing(6)
                            .align_y(Alignment::Center),
                        )
                        .padding([4, 8])
                        .width(Length::Fill)
                        .style(move |_| container::Style {
                            background: Some(Background::Color(child_bg)),
                            border: Border {
                                radius: 7.0.into(),
                                ..Border::default()
                            },
                            ..container::Style::default()
                        });
                        rows.push(
                            mouse_area(child_row)
                                .on_press(Message::TaskMgrSelect(TaskMgrRowId::CdpTarget(
                                    child.id.clone(),
                                )))
                                .on_right_press(Message::TaskMgrOpenCtxMenu(
                                    TaskMgrContextTarget::CdpTarget {
                                        target_id: child.id.clone(),
                                        kind: child.kind.clone(),
                                        title: child_title,
                                        url: child.url.clone(),
                                        parent_tab_id: None,
                                    },
                                ))
                                .into(),
                        );
                    }
                }
            }
        }

        // ── Section 3: Background Workers / Unmatched CDP Targets (if any) ──
        if !unmatched_targets.is_empty() {
            let bg_key = "group:workers".to_string();
            let bg_exp = self.task_mgr_expanded.contains(&bg_key);
            rows.push(section_label(format!(
                "BACKGROUND WORKERS & EXTENSIONS ({})",
                unmatched_targets.len()
            )));
            let bg_hdr = container(
                row![
                    button(
                        text(if bg_exp { "▾" } else { "▸" })
                            .size(12.0)
                            .color(p.text_muted),
                    )
                    .on_press(Message::TaskMgrToggleExpand(bg_key.clone()))
                    .padding([2, 5])
                    .style(|_, _| button::Style {
                        background: None,
                        ..button::Style::default()
                    }),
                    text(format!("Background Targets ({})", unmatched_targets.len()))
                        .size(12.5)
                        .color(p.text),
                    Space::new().width(Length::Fill),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding([5, 8])
            .width(Length::Fill);
            rows.push(
                mouse_area(bg_hdr)
                    .on_press(Message::TaskMgrToggleExpand(bg_key))
                    .into(),
            );
            if bg_exp {
                for t in unmatched_targets {
                    let (badge, badge_col) = target_kind_badge(&t.kind);
                    let is_sel =
                        self.task_mgr_selected == Some(TaskMgrRowId::CdpTarget(t.id.clone()));
                    let title = if !t.title.trim().is_empty() {
                        t.title.clone()
                    } else {
                        t.url.clone()
                    };
                    let bg = if is_sel {
                        Color::from_rgba(accent.r, accent.g, accent.b, 0.14)
                    } else {
                        Color::TRANSPARENT
                    };
                    let item = container(
                        row![
                            Space::new().width(Length::Fixed(24.0)),
                            container(text(badge).size(9.5).color(badge_col))
                                .padding([1, 6])
                                .style(move |_| container::Style {
                                    background: Some(Background::Color(Color::from_rgba(
                                        badge_col.r,
                                        badge_col.g,
                                        badge_col.b,
                                        0.14,
                                    ))),
                                    border: Border {
                                        radius: 5.0.into(),
                                        ..Border::default()
                                    },
                                    ..container::Style::default()
                                }),
                            text(truncate_chars(&title, 48))
                                .size(11.5)
                                .color(p.text)
                                .wrapping(text::Wrapping::None)
                                .width(Length::Fill),
                            container(text("CDP").size(10.5).color(p.text_muted))
                                .width(Length::Fixed(78.0))
                                .align_x(Alignment::End),
                            container(text("—").size(11.0).color(p.text_muted))
                                .width(Length::Fixed(74.0))
                                .align_x(Alignment::End),
                            container(
                                text(if t.js_heap_bytes > 0 {
                                    format_mem_precise(t.js_heap_bytes)
                                } else {
                                    "—".to_string()
                                })
                                .size(11.0)
                                .color(p.text_muted),
                            )
                            .width(Length::Fixed(108.0))
                            .align_x(Alignment::End),
                        ]
                        .spacing(6)
                        .align_y(Alignment::Center),
                    )
                    .padding([4, 8])
                    .width(Length::Fill)
                    .style(move |_| container::Style {
                        background: Some(Background::Color(bg)),
                        border: Border {
                            radius: 7.0.into(),
                            ..Border::default()
                        },
                        ..container::Style::default()
                    });
                    rows.push(
                        mouse_area(item)
                            .on_press(Message::TaskMgrSelect(TaskMgrRowId::CdpTarget(t.id.clone())))
                            .on_right_press(Message::TaskMgrOpenCtxMenu(
                                TaskMgrContextTarget::CdpTarget {
                                    target_id: t.id.clone(),
                                    kind: t.kind.clone(),
                                    title,
                                    url: t.url.clone(),
                                    parent_tab_id: None,
                                },
                            ))
                            .into(),
                    );
                }
            }
        }

        // ── Section 4: Real OS Process Tree (Windows Task Manager Style!) ───
        rows.push(section_label(format!(
            "OS PROCESSES — REAL KERNEL USAGE ({os_proc_count})"
        )));
        let os_group_key = "group:os".to_string();
        let os_expanded = self.task_mgr_expanded.contains(&os_group_key);
        let os_group_sel = self.task_mgr_selected == Some(TaskMgrRowId::BrowserGroup);
        let root_pid = std::process::id();

        let os_parent = container(
            row![
                button(
                    text(if os_expanded { "▾" } else { "▸" })
                        .size(12.0)
                        .color(p.text_muted),
                )
                .on_press(Message::TaskMgrToggleExpand(os_group_key.clone()))
                .padding([2, 5])
                .style(|_, _| button::Style {
                    background: None,
                    ..button::Style::default()
                }),
                image(self.logo_tab_handle.clone())
                    .width(Length::Fixed(15.0))
                    .height(Length::Fixed(15.0)),
                row![
                    text("Ixo Browser").size(12.5).color(p.text),
                    text(format!("({os_proc_count} processes)"))
                        .size(11.0)
                        .color(p.text_muted),
                ]
                .spacing(6)
                .align_y(Alignment::Center)
                .width(Length::Fill),
                container(text(format!("{root_pid}")).size(11.0).color(p.text_muted))
                    .width(Length::Fixed(78.0))
                    .align_x(Alignment::End),
                container(
                    text(format_cpu_pct(total_cpu))
                        .size(11.5)
                        .color(if total_cpu >= 35.0 {
                            danger
                        } else if total_cpu >= 15.0 {
                            amber
                        } else {
                            p.text
                        }),
                )
                .width(Length::Fixed(74.0))
                .align_x(Alignment::End),
                container(text(format_mem_precise(total_ram)).size(11.5).color(accent))
                    .width(Length::Fixed(108.0))
                    .align_x(Alignment::End),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .padding([7, 8])
        .width(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(if os_group_sel {
                Color::from_rgba(accent.r, accent.g, accent.b, 0.14)
            } else {
                p.surface
            })),
            border: Border {
                color: p.border,
                width: 1.0,
                radius: 8.0.into(),
            },
            ..container::Style::default()
        });

        rows.push(
            mouse_area(os_parent)
                .on_press(Message::TaskMgrToggleExpand(os_group_key))
                .into(),
        );

        if os_expanded {
            if let Some(s) = snap {
                let mut procs: Vec<&OsProcessInfo> = s.processes.iter().collect();
                procs.sort_by(|a, b| {
                    let ord = match self.task_mgr_sort {
                        TaskMgrSort::Memory => a.mem_bytes.cmp(&b.mem_bytes),
                        TaskMgrSort::Cpu => a
                            .cpu_percent
                            .partial_cmp(&b.cpu_percent)
                            .unwrap_or(std::cmp::Ordering::Equal),
                        TaskMgrSort::Name => a
                            .name
                            .to_ascii_lowercase()
                            .cmp(&b.name.to_ascii_lowercase()),
                        TaskMgrSort::Pid => a.pid.cmp(&b.pid),
                    };
                    if self.task_mgr_sort_desc {
                        ord.reverse()
                    } else {
                        ord
                    }
                });

                for proc_info in procs {
                    let pid = proc_info.pid;
                    let is_sel = self.task_mgr_selected == Some(TaskMgrRowId::OsProc(pid));
                    let dot = role_dot_color(proc_info.role, accent);
                    let row_bg = if is_sel {
                        Color::from_rgba(accent.r, accent.g, accent.b, 0.15)
                    } else {
                        Color::TRANSPARENT
                    };
                    let cpu_col = if proc_info.cpu_percent >= 25.0 {
                        danger
                    } else if proc_info.cpu_percent >= 10.0 {
                        amber
                    } else {
                        p.text_muted
                    };
                    let mem_col = if proc_info.mem_bytes >= 450 * 1024 * 1024 {
                        amber
                    } else {
                        p.text
                    };

                    let proc_row = container(
                        row![
                            Space::new().width(Length::Fixed(22.0)),
                            container(
                                Space::new()
                                    .width(Length::Fixed(7.0))
                                    .height(Length::Fixed(7.0)),
                            )
                            .style(move |_| container::Style {
                                background: Some(Background::Color(dot)),
                                border: Border {
                                    radius: 4.0.into(),
                                    ..Border::default()
                                },
                                ..container::Style::default()
                            }),
                            column![
                                row![
                                    text(proc_info.name.clone()).size(12.0).color(p.text),
                                    if !proc_info.can_kill {
                                        text("· Main").size(10.0).color(accent)
                                    } else {
                                        text("").size(10.0)
                                    },
                                ]
                                .spacing(5)
                                .align_y(Alignment::Center),
                                text(truncate_chars(&proc_info.detail, 54))
                                    .size(10.0)
                                    .color(p.text_muted)
                                    .wrapping(text::Wrapping::None),
                            ]
                            .spacing(1)
                            .width(Length::Fill),
                            container(text(format!("{pid}")).size(11.0).color(p.text_muted))
                                .width(Length::Fixed(78.0))
                                .align_x(Alignment::End),
                            container(
                                text(format_cpu_pct(proc_info.cpu_percent))
                                    .size(11.5)
                                    .color(cpu_col),
                            )
                            .width(Length::Fixed(74.0))
                            .align_x(Alignment::End),
                            container(
                                text(format_mem_precise(proc_info.mem_bytes))
                                    .size(11.5)
                                    .color(mem_col),
                            )
                            .width(Length::Fixed(108.0))
                            .align_x(Alignment::End),
                        ]
                        .spacing(6)
                        .align_y(Alignment::Center),
                    )
                    .padding([5, 8])
                    .width(Length::Fill)
                    .style(move |_| container::Style {
                        background: Some(Background::Color(row_bg)),
                        border: Border {
                            color: if is_sel {
                                Color::from_rgba(accent.r, accent.g, accent.b, 0.45)
                            } else {
                                Color::TRANSPARENT
                            },
                            width: 1.0,
                            radius: 7.0.into(),
                        },
                        ..container::Style::default()
                    });

                    let proc_ctx = TaskMgrContextTarget::OsProcess {
                        pid,
                        name: proc_info.name.clone(),
                        can_kill: proc_info.can_kill,
                    };
                    rows.push(
                        mouse_area(proc_row)
                            .on_press(Message::TaskMgrSelect(TaskMgrRowId::OsProc(pid)))
                            .on_right_press(Message::TaskMgrOpenCtxMenu(proc_ctx))
                            .into(),
                    );
                }
            } else {
                rows.push(
                    container(
                        text("Collecting real process metrics from OS…")
                            .size(12.0)
                            .color(p.text_muted),
                    )
                    .padding([12, 24])
                    .into(),
                );
            }
        }

        let list_scroll = crate::ui::viewport::boost_scrollable(
            scrollable(column(rows).spacing(2).padding([2, 2]))
                .direction(Self::slim_scrollbar_dir())
                .style(Self::slim_scrollbar_style(is_light))
                .height(Length::Fill),
        );

        // ── Footer Action Bar ───────────────────────────────────────────────
        let (can_end_selected, end_label) = match &self.task_mgr_selected {
            Some(TaskMgrRowId::OsProc(pid)) => {
                let killable = snap
                    .and_then(|s| s.processes.iter().find(|p| p.pid == *pid))
                    .map(|p| p.can_kill)
                    .unwrap_or(false);
                (killable, format!("End Process ({pid})"))
            }
            Some(TaskMgrRowId::Tab(_)) => (true, "End Tab".to_string()),
            Some(TaskMgrRowId::WebPanel(_)) => (true, "Sleep Panel".to_string()),
            Some(TaskMgrRowId::CdpTarget(_)) => (true, "Close Target".to_string()),
            _ => (false, "End Process".to_string()),
        };

        let status_text = self
            .task_mgr_status
            .as_ref()
            .filter(|(at, _)| at.elapsed().as_secs() < 6)
            .map(|(_, msg)| (msg.clone(), green))
            .unwrap_or_else(|| {
                (
                    "Right-click any tab or OS process to hibernate, reload, or end · Shift+Esc"
                        .to_string(),
                    p.text_muted,
                )
            });

        let mut end_btn = button(
            text(end_label)
                .size(12.0)
                .color(if can_end_selected {
                    Color::WHITE
                } else {
                    p.text_muted
                }),
        )
        .padding([7, 14])
        .style(move |_, st| button::Style {
            background: Some(Background::Color(if !can_end_selected {
                p.surface
            } else if matches!(st, button::Status::Hovered) {
                Color::from_rgb8(0xdc, 0x26, 0x26)
            } else {
                Color::from_rgb8(0xef, 0x44, 0x44)
            })),
            border: Border {
                color: if can_end_selected {
                    Color::from_rgb8(0xf8, 0x71, 0x71)
                } else {
                    p.border
                },
                width: 1.0,
                radius: 8.0.into(),
            },
            ..button::Style::default()
        });
        if can_end_selected {
            end_btn = end_btn.on_press(Message::TaskMgrEndSelected);
        }

        let footer = row![
            text(status_text.0)
                .size(11.0)
                .color(status_text.1)
                .width(Length::Fill),
            button(text("Free RAM Now").size(12.0).color(p.text))
                .on_press(Message::FreeRamNow)
                .padding([7, 12])
                .style(move |_, st| button::Style {
                    background: Some(Background::Color(if matches!(st, button::Status::Hovered) {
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
            end_btn,
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        let modal_card = container(
            column![header, table_header, list_scroll, footer]
                .spacing(10)
                .padding(16)
                .height(Length::Fill),
        )
        .width(Length::Fixed(modal_w))
        .height(Length::Fixed(modal_h))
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

        let base_layer: Element<'_, Message> = mouse_area(
            container(mouse_area(modal_card).on_press(Message::TaskMgrCloseCtxMenu))
                .width(Length::Fill)
                .height(Length::Fill)
                .center_x(Length::Fill)
                .center_y(Length::Fill)
                .style(|_| container::Style {
                    background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.52))),
                    ..container::Style::default()
                }),
        )
        .on_press(Message::CloseTaskManager)
        .into();

        if let Some((ref target, cx, cy)) = self.task_mgr_ctx_menu {
            let ctx_layer = self.view_task_mgr_ctx_menu(target, cx, cy);
            return Some(stack![base_layer, ctx_layer].into());
        }

        Some(base_layer)
    }

    fn view_task_mgr_ctx_menu(
        &self,
        target: &TaskMgrContextTarget,
        cx: f32,
        cy: f32,
    ) -> Element<'_, Message> {
        let p = self.palette();
        let danger = Color::from_rgb8(0xf8, 0x71, 0x71);

        let sep = || -> Element<'_, Message> {
            container(
                container(Space::new().width(Length::Fill).height(Length::Fixed(1.0))).style(
                    move |_| container::Style {
                        background: Some(Background::Color(p.divider)),
                        ..container::Style::default()
                    },
                ),
            )
            .padding([4, 8])
            .into()
        };

        let item = |label: String, is_danger: bool, msg: Message| -> Element<'_, Message> {
            let col = if is_danger { danger } else { p.text };
            button(text(label).size(12.5).color(col))
                .on_press(msg)
                .padding([7, 12])
                .width(Length::Fill)
                .style(move |_, st| button::Style {
                    background: if matches!(st, button::Status::Hovered) {
                        Some(Background::Color(if is_danger {
                            Color::from_rgba(0.94, 0.27, 0.27, 0.16)
                        } else {
                            p.surface_hover
                        }))
                    } else {
                        None
                    },
                    text_color: col,
                    border: Border {
                        radius: 7.0.into(),
                        ..Border::default()
                    },
                    ..button::Style::default()
                })
                .into()
        };

        let mut col = column![].spacing(2).padding(6).width(Length::Fixed(232.0));
        match target {
            TaskMgrContextTarget::Tab {
                tab_id,
                title,
                url,
                is_sleeping,
                is_active,
            } => {
                col = col.push(
                    container(
                        text(truncate_chars(title, 28))
                            .size(10.5)
                            .color(p.text_muted),
                    )
                    .padding([3, 10]),
                );
                col = col.push(sep());
                col = col.push(item(
                    "Switch to Tab".to_string(),
                    false,
                    Message::TaskMgrFocusTab(*tab_id),
                ));
                if *is_sleeping {
                    col = col.push(item(
                        "Wake Tab".to_string(),
                        false,
                        Message::TaskMgrWakeTab(*tab_id),
                    ));
                } else {
                    if !*is_active {
                        col = col.push(item(
                            "Hibernate Tab (0 MB)".to_string(),
                            false,
                            Message::TaskMgrSleepTab(*tab_id),
                        ));
                    }
                    col = col.push(item(
                        "Reload Tab".to_string(),
                        false,
                        Message::TaskMgrReloadTab(*tab_id),
                    ));
                }
                if !url.is_empty() {
                    col = col.push(item(
                        "Copy URL".to_string(),
                        false,
                        Message::CopyText(url.clone()),
                    ));
                }
                col = col.push(sep());
                col = col.push(item(
                    "End Tab (Close)".to_string(),
                    true,
                    Message::TaskMgrCloseTab(*tab_id),
                ));
            }
            TaskMgrContextTarget::WebPanel {
                idx,
                title,
                url,
                is_live,
            } => {
                col = col.push(
                    container(
                        text(truncate_chars(title, 28))
                            .size(10.5)
                            .color(p.text_muted),
                    )
                    .padding([3, 10]),
                );
                col = col.push(sep());
                col = col.push(item(
                    "Open Side Panel".to_string(),
                    false,
                    Message::TaskMgrOpenPanel(*idx),
                ));
                if *is_live {
                    col = col.push(item(
                        "Sleep Panel (0 MB)".to_string(),
                        true,
                        Message::TaskMgrSleepPanel(*idx),
                    ));
                }
                if !url.is_empty() {
                    col = col.push(item(
                        "Copy URL".to_string(),
                        false,
                        Message::CopyText(url.clone()),
                    ));
                }
            }
            TaskMgrContextTarget::OsProcess {
                pid,
                name,
                can_kill,
            } => {
                col = col.push(
                    container(
                        text(format!("{} · PID {}", truncate_chars(name, 20), pid))
                            .size(10.5)
                            .color(p.text_muted),
                    )
                    .padding([3, 10]),
                );
                col = col.push(sep());
                col = col.push(item(
                    format!("Copy PID ({pid})"),
                    false,
                    Message::CopyText(pid.to_string()),
                ));
                col = col.push(sep());
                if *can_kill {
                    col = col.push(item(
                        format!("End Process (PID {pid})"),
                        true,
                        Message::TaskMgrEndProcess(*pid),
                    ));
                } else {
                    col = col.push(
                        container(
                            text("Main Browser Process (Protected)")
                                .size(11.5)
                                .color(p.text_muted),
                        )
                        .padding([7, 12]),
                    );
                }
            }
            TaskMgrContextTarget::CdpTarget {
                target_id,
                kind,
                title,
                url,
                parent_tab_id,
            } => {
                let (badge, _) = target_kind_badge(kind);
                col = col.push(
                    container(
                        text(format!("{badge} · {}", truncate_chars(title, 20)))
                            .size(10.5)
                            .color(p.text_muted),
                    )
                    .padding([3, 10]),
                );
                col = col.push(sep());
                if let Some(tid) = parent_tab_id {
                    col = col.push(item(
                        "Switch to Parent Tab".to_string(),
                        false,
                        Message::TaskMgrFocusTab(*tid),
                    ));
                    if self.tabs.active_tab_id != Some(*tid) && self.split_tab_id != Some(*tid) {
                        col = col.push(item(
                            "Hibernate Parent Tab (0 MB)".to_string(),
                            false,
                            Message::TaskMgrSleepTab(*tid),
                        ));
                    }
                }
                if !url.is_empty() {
                    col = col.push(item(
                        "Copy Target URL".to_string(),
                        false,
                        Message::CopyText(url.clone()),
                    ));
                }
                col = col.push(sep());
                if kind == "page" {
                    if let Some(tid) = parent_tab_id {
                        col = col.push(item(
                            "End Parent Tab".to_string(),
                            true,
                            Message::TaskMgrCloseTab(*tid),
                        ));
                    } else {
                        col = col.push(item(
                            "Close Target".to_string(),
                            true,
                            Message::TaskMgrCloseCdpTarget(target_id.clone()),
                        ));
                    }
                } else {
                    col = col.push(item(
                        "Close Target".to_string(),
                        true,
                        Message::TaskMgrCloseCdpTarget(target_id.clone()),
                    ));
                }
            }
        }

        let menu_card = container(col).style(move |_| container::Style {
            background: Some(Background::Color(p.menu)),
            border: Border {
                color: p.border,
                width: 1.0,
                radius: 10.0.into(),
            },
            shadow: iced::Shadow {
                color: Color::from_rgba(0.0, 0.0, 0.0, 0.55),
                offset: iced::Vector::new(0.0, 8.0),
                blur_radius: 24.0,
            },
            ..container::Style::default()
        });

        let menu_w = 236.0;
        let menu_h = 210.0;
        let left = cx.clamp(12.0, (self.window_width - menu_w - 12.0).max(12.0));
        let top = cy.clamp(12.0, (self.window_height - menu_h - 12.0).max(12.0));

        mouse_area(
            container(mouse_area(menu_card).on_press(Message::GlanceNoop))
                .padding(iced::Padding {
                    top,
                    left,
                    right: 0.0,
                    bottom: 0.0,
                })
                .width(Length::Fill)
                .height(Length::Fill),
        )
        .on_press(Message::TaskMgrCloseCtxMenu)
        .into()
    }
}
