//! Virtualized Protocol Logs (5,000-entry bounded history) + Device Console
//! (`espConsole` raw non-protocol COM lines, `ISS-0045`) with category/priority/search
//! filtering, expandable pretty JSON, native disk export, and history clearing.

use std::collections::HashSet;
use std::fs::OpenOptions;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use chrono::Utc;
use gpui_kit::{
    AnyElement, AppContext as _, Context, Entity, IntoElement, ParentElement, Render, Size, Styled,
    Subscription, Window,
    assets::IconName,
    component::{
        ActiveTheme as _, Disableable as _, Icon, VirtualListScrollHandle,
        button::{Button, ButtonVariants as _},
        h_flex,
        input::{Input, InputEvent, InputState},
        tag::Tag,
        v_flex, v_virtual_list,
    },
    div, px,
};
use pinora_protocol::LogPriority;

use crate::pages::page_header;
use crate::settings::default_app_data_dir;
use crate::state::AppState;
use crate::state::logs::{CONSOLE_CAPACITY, LOG_CAPACITY, LogCategory, LogFilters, PriorityFilter};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LogsTab {
    #[default]
    Protocol,
    Console,
}

/// Writes exported protocol logs JSON to a unique timestamped file under the
/// user's Downloads directory (falling back to `%APPDATA%\PinoraStudio\exports`).
pub fn export_logs_to_disk(json: &str) -> Result<PathBuf, String> {
    let dir = dirs::download_dir()
        .or_else(|| default_app_data_dir().map(|d| d.join("exports")))
        .unwrap_or_else(std::env::temp_dir);
    let stamp = Utc::now().format("%Y-%m-%dT%H-%M-%S%.3fZ").to_string();
    write_unique_export(&dir, &stamp, json)
}

fn write_unique_export(dir: &Path, stamp: &str, json: &str) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("Could not create export folder: {e}"))?;
    for suffix in 0..1024 {
        let name = if suffix == 0 {
            format!("pinora-logs-{stamp}.json")
        } else {
            format!("pinora-logs-{stamp}-{suffix}.json")
        };
        let path = dir.join(name);
        let mut file = match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(file) => file,
            Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(format!("Could not create log export: {error}")),
        };
        if let Err(error) = file.write_all(json.as_bytes()) {
            drop(file);
            let _ = std::fs::remove_file(&path);
            return Err(format!("Could not write log export: {error}"));
        }
        return Ok(path);
    }
    Err("Could not find an unused log export filename".into())
}

#[cfg(test)]
#[test]
fn repeated_exports_preserve_the_previous_file_and_report_invalid_destinations() {
    let timestamp = Utc::now().timestamp_nanos_opt().unwrap();
    let dir =
        std::env::temp_dir().join(format!("pinora-export-{}-{timestamp}", std::process::id()));
    let first = write_unique_export(&dir, "same-timestamp", "first").unwrap();
    let second = write_unique_export(&dir, "same-timestamp", "second").unwrap();
    assert_ne!(first, second);
    assert_eq!(std::fs::read_to_string(&first).unwrap(), "first");
    assert_eq!(std::fs::read_to_string(&second).unwrap(), "second");
    assert!(write_unique_export(&first, "same-timestamp", "invalid").is_err());
    std::fs::remove_file(first).unwrap();
    std::fs::remove_file(second).unwrap();
    std::fs::remove_dir(dir).unwrap();
}

pub struct LogsPage {
    state: Entity<AppState>,
    active_tab: LogsTab,
    filters: LogFilters,
    search_input: Entity<InputState>,
    expanded_ids: HashSet<u64>,
    protocol_scroll: VirtualListScrollHandle,
    console_scroll: VirtualListScrollHandle,
    export_notice: Option<Result<String, String>>,
    export_pending: bool,
    _subscriptions: Vec<Subscription>,
}

impl LogsPage {
    pub fn new(state: Entity<AppState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Search messages, sources, JSON…"));

        let sub_search = cx.subscribe(&search_input, |this, input, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.filters.search = input.read(cx).value().to_string();
                cx.notify();
            }
        });
        let mut oldest_receipt = None;
        let sub_state = cx.observe(&state, move |this, state, cx| {
            let oldest = state
                .read(cx)
                .logs()
                .records()
                .front()
                .map(|r| r.receipt_id);
            if oldest != oldest_receipt {
                retain_expanded_rows(&mut this.expanded_ids, oldest);
                oldest_receipt = oldest;
            }
            cx.notify();
        });

        Self {
            state,
            active_tab: LogsTab::Protocol,
            filters: LogFilters::default(),
            search_input,
            expanded_ids: HashSet::new(),
            protocol_scroll: VirtualListScrollHandle::new(),
            console_scroll: VirtualListScrollHandle::new(),
            export_notice: None,
            export_pending: false,
            _subscriptions: vec![sub_search, sub_state],
        }
    }

    fn reset_filters(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.filters = LogFilters::default();
        self.search_input
            .update(cx, |inp, cx| inp.set_value("", window, cx));
        cx.notify();
    }

    fn toggle_expanded(&mut self, receipt_id: u64, cx: &mut Context<Self>) {
        if !self.expanded_ids.remove(&receipt_id) {
            self.expanded_ids.insert(receipt_id);
        }
        cx.notify();
    }

    fn export_protocol_logs(&mut self, cx: &mut Context<Self>) {
        if self.export_pending {
            return;
        }
        let snapshot = self.state.read(cx).logs().export_snapshot();
        self.export_pending = true;
        self.export_notice = None;
        cx.spawn(async move |view, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    snapshot
                        .to_json()
                        .and_then(|json| export_logs_to_disk(&json))
                        .map(|path| format!("Exported JSON logs to {}", path.display()))
                })
                .await;
            let _ = view.update(cx, |this, cx| {
                this.export_pending = false;
                this.export_notice = Some(result);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
}

fn retain_expanded_rows(expanded: &mut HashSet<u64>, oldest: Option<u64>) {
    if let Some(oldest) = oldest {
        expanded.retain(|id| *id >= oldest);
    } else {
        expanded.clear();
    }
}

#[cfg(test)]
#[test]
fn expired_log_rows_are_removed_without_collapsing_retained_rows() {
    let mut expanded = HashSet::from([20, 23, 28]);
    retain_expanded_rows(&mut expanded, Some(23));
    assert_eq!(expanded, HashSet::from([23, 28]));
    retain_expanded_rows(&mut expanded, Some(25));
    assert_eq!(expanded, HashSet::from([28]));
    retain_expanded_rows(&mut expanded, None);
    assert!(expanded.is_empty());
}

fn priority_tag(priority: LogPriority) -> AnyElement {
    match priority {
        LogPriority::Low => Tag::secondary().outline().child("Low").into_any_element(),
        LogPriority::Medium => Tag::warning().outline().child("Medium").into_any_element(),
        LogPriority::High => Tag::warning().child("High").into_any_element(),
        LogPriority::Critical => Tag::danger().child("Critical").into_any_element(),
    }
}

impl Render for LogsPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let list_height = (window.viewport_size().height * 0.55).max(px(220.0));
        let (total_protocol, total_console) = {
            let s = self.state.read(cx);
            (s.logs().len(), s.console().len())
        };

        let priority_enabled = matches!(
            self.filters.category,
            LogCategory::All | LogCategory::SystemLogs
        );
        let filters_active = !self.filters.is_default();

        let content_area: AnyElement = match self.active_tab {
            LogsTab::Protocol => {
                let matching_count_and_sizes: (usize, Vec<Size<gpui_kit::Pixels>>) = {
                    let s = self.state.read(cx);
                    let visible = s.logs().filtered_newest_first(&self.filters);
                    let sizes = visible
                        .iter()
                        .map(|rec| {
                            let h = if self.expanded_ids.contains(&rec.receipt_id) {
                                280.0
                            } else {
                                102.0
                            };
                            Size {
                                width: px(900.0),
                                height: px(h),
                            }
                        })
                        .collect();
                    (visible.len(), sizes)
                };
                let (visible_count, item_sizes) = matching_count_and_sizes;
                let item_sizes = Rc::new(item_sizes);

                let list_box: AnyElement = if visible_count == 0 {
                    v_flex()
                        .w_full()
                        .min_h(px(176.0))
                        .p_6()
                        .items_center()
                        .justify_center()
                        .gap_2()
                        .rounded_xl()
                        .border_1()
                        .border_color(theme.border)
                        .bg(theme.background.opacity(0.6))
                        .child(
                            Icon::new(IconName::Terminal)
                                .size(px(22.0))
                                .text_color(theme.muted_foreground),
                        )
                        .child(div().text_sm().text_color(theme.muted_foreground).child(
                            if total_protocol > 0 {
                                "No entries match these filters. Reset filters to view all logs."
                            } else {
                                "No messages yet. Incoming protocol traffic will appear here."
                            },
                        ))
                        .into_any_element()
                } else {
                    let view_entity = cx.entity();
                    div()
                        .w_full()
                        .h(list_height)
                        .rounded_xl()
                        .border_1()
                        .border_color(theme.border)
                        .bg(theme.background.opacity(0.6))
                        .overflow_hidden()
                        .child(
                            v_virtual_list(
                                view_entity,
                                "protocol-logs-virtual-list",
                                item_sizes,
                                |this, range, _window, cx| {
                                    let theme = cx.theme();
                                    let s = this.state.read(cx);
                                    let visible = s.logs().filtered_newest_first(&this.filters);
                                    let rows: Vec<_> = visible
                                        .into_iter()
                                        .skip(range.start)
                                        .take(range.len())
                                        .map(|rec| {
                                            let expanded =
                                                this.expanded_ids.contains(&rec.receipt_id);
                                            let json_text = expanded.then(|| rec.pretty_json());
                                            (
                                                rec.receipt_id,
                                                rec.formatted_time(),
                                                rec.summary.clone(),
                                                expanded,
                                                json_text,
                                            )
                                        })
                                        .collect();

                                    rows.into_iter()
                                        .map(|(receipt_id, time, summary, expanded, json_text)| {
                                            let cat_tag =
                                                if summary.category == LogCategory::Registration {
                                                    Tag::info()
                                                        .outline()
                                                        .child(summary.category.label())
                                                } else {
                                                    Tag::secondary()
                                                        .outline()
                                                        .child(summary.category.label())
                                                };
                                            v_flex()
                                                .w_full()
                                                .px_4()
                                                .py_2p5()
                                                .gap_1p5()
                                                .border_b_1()
                                                .border_color(theme.border.opacity(0.65))
                                                .child(
                                                    h_flex()
                                                        .w_full()
                                                        .flex_wrap()
                                                        .items_center()
                                                        .justify_between()
                                                        .gap_2()
                                                        .child(
                                                            h_flex()
                                                                .flex_wrap()
                                                                .items_center()
                                                                .gap_2()
                                                                .child(
                                                                    div()
                                                                        .text_xs()
                                                                        .font_family(
                                                                            theme
                                                                                .mono_font_family
                                                                                .clone(),
                                                                        )
                                                                        .text_color(
                                                                            theme.muted_foreground,
                                                                        )
                                                                        .child(format!(
                                                                            "#{receipt_id}"
                                                                        )),
                                                                )
                                                                .child(
                                                                    div()
                                                                        .text_xs()
                                                                        .font_family(
                                                                            theme
                                                                                .mono_font_family
                                                                                .clone(),
                                                                        )
                                                                        .text_color(
                                                                            theme.muted_foreground,
                                                                        )
                                                                        .child(time),
                                                                )
                                                                .child(cat_tag)
                                                                .child(
                                                                    Tag::secondary()
                                                                        .outline()
                                                                        .child(summary.variant),
                                                                )
                                                                .children(
                                                                    summary
                                                                        .priority
                                                                        .map(priority_tag),
                                                                )
                                                                .child(
                                                                    div()
                                                                        .text_xs()
                                                                        .font_family(
                                                                            theme
                                                                                .mono_font_family
                                                                                .clone(),
                                                                        )
                                                                        .text_color(
                                                                            theme.muted_foreground,
                                                                        )
                                                                        .child(summary.source),
                                                                ),
                                                        )
                                                        .child(
                                                            Button::new(format!(
                                                                "log-expand-{receipt_id}"
                                                            ))
                                                            .ghost()
                                                            .label(if expanded {
                                                                "Hide JSON"
                                                            } else {
                                                                "Show JSON"
                                                            })
                                                            .on_click(cx.listener(
                                                                move |this, _, _, cx| {
                                                                    this.toggle_expanded(
                                                                        receipt_id, cx,
                                                                    );
                                                                },
                                                            )),
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .text_sm()
                                                        .text_color(theme.foreground)
                                                        .child(summary.text),
                                                )
                                                .children(json_text.map(|json| {
                                                    div()
                                                        .w_full()
                                                        .h(px(160.0))
                                                        .p_2p5()
                                                        .rounded_md()
                                                        .border_1()
                                                        .border_color(theme.border)
                                                        .bg(theme.group_box)
                                                        .font_family(theme.mono_font_family.clone())
                                                        .text_xs()
                                                        .text_color(theme.muted_foreground)
                                                        .overflow_hidden()
                                                        .child(json)
                                                }))
                                        })
                                        .collect()
                                },
                            )
                            .track_scroll(&self.protocol_scroll),
                        )
                        .into_any_element()
                };

                v_flex()
                    .w_full()
                    .gap_4()
                    .child(
                        v_flex()
                            .w_full()
                            .p_4()
                            .gap_3()
                            .rounded_xl()
                            .border_1()
                            .border_color(theme.border)
                            .bg(theme.group_box)
                            .child(
                                h_flex()
                                    .w_full()
                                    .flex_wrap()
                                    .items_center()
                                    .gap_1p5()
                                    .children(LogCategory::ALL.into_iter().map(|cat| {
                                        let active = self.filters.category == cat;
                                        let btn = Button::new(format!("log-cat-{cat:?}"))
                                            .label(cat.label())
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.filters.category = cat;
                                                this.filters.priority = PriorityFilter::All;
                                                cx.notify();
                                            }));
                                        if active { btn.primary() } else { btn.outline() }
                                    })),
                            )
                            .child(
                                h_flex()
                                    .w_full()
                                    .flex_wrap()
                                    .items_center()
                                    .gap_3()
                                    .child(h_flex().flex_wrap().gap_1().children(
                                        PriorityFilter::ALL.into_iter().map(|prio| {
                                            let active = self.filters.priority == prio;
                                            let btn = Button::new(format!("log-prio-{prio:?}"))
                                                .label(prio.label())
                                                .disabled(!priority_enabled)
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.filters.priority = prio;
                                                    cx.notify();
                                                }));
                                            if active { btn.primary() } else { btn.outline() }
                                        }),
                                    ))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w(px(220.0))
                                            .child(Input::new(&self.search_input)),
                                    )
                                    .child(
                                        Button::new("logs-reset-filters")
                                            .outline()
                                            .label("Reset filters")
                                            .disabled(!filters_active)
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.reset_filters(window, cx);
                                            })),
                                    ),
                            ),
                    )
                    .child(
                        h_flex()
                            .w_full()
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                h_flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(theme.muted_foreground)
                                            .child(format!(
                                                "{visible_count} of {total_protocol} entries (newest {LOG_CAPACITY} kept)"
                                            )),
                                    )
                                    .children(filters_active.then(|| {
                                        Tag::info().outline().child("Filters active")
                                    })),
                            )
                            .child(
                                h_flex()
                                    .gap_2()
                                    .child(
                                        Button::new("logs-export-json")
                                            .outline()
                                            .icon(IconName::Download)
                                            .label(if self.export_pending { "Exporting…" } else { "Export JSON" })
                                            .disabled(self.export_pending || total_protocol == 0)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.export_protocol_logs(cx);
                                            })),
                                    )
                                    .child(
                                        Button::new("logs-clear-history")
                                            .ghost()
                                            .label("Clear history")
                                            .disabled(total_protocol == 0)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.expanded_ids.clear();
                                                this.state.update(cx, |s, cx| s.clear_logs(cx));
                                            })),
                                    ),
                            ),
                    )
                    .children(self.export_notice.as_ref().map(|res| match res {
                        Ok(msg) => div()
                            .text_xs()
                            .text_color(theme.success)
                            .child(msg.clone()),
                        Err(err) => div()
                            .text_xs()
                            .text_color(theme.danger)
                            .child(err.clone()),
                    }))
                    .child(list_box)
                    .into_any_element()
            }

            LogsTab::Console => {
                let sizes = Rc::new(vec![
                    Size {
                        width: px(900.0),
                        height: px(32.0),
                    };
                    total_console
                ]);

                let console_box: AnyElement = if total_console == 0 {
                    v_flex()
                        .w_full()
                        .min_h(px(176.0))
                        .p_6()
                        .text_center()
                        .items_center()
                        .justify_center()
                        .gap_2()
                        .rounded_xl()
                        .border_1()
                        .border_color(theme.border)
                        .bg(theme.background.opacity(0.6))
                        .child(
                            div()
                                .text_sm()
                                .text_color(theme.muted_foreground)
                                .child("No raw console lines yet. Non-protocol ESP-IDF / serial boot output appears here."),
                        )
                        .into_any_element()
                } else {
                    let view_entity = cx.entity();
                    div()
                        .w_full()
                        .h(list_height)
                        .rounded_xl()
                        .border_1()
                        .border_color(theme.border)
                        .bg(theme.background.opacity(0.6))
                        .overflow_hidden()
                        .child(
                            v_virtual_list(
                                view_entity,
                                "console-logs-virtual-list",
                                sizes,
                                |this, range, _window, cx| {
                                    let theme = cx.theme();
                                    let s = this.state.read(cx);
                                    let rows: Vec<_> = s
                                        .console()
                                        .records()
                                        .iter()
                                        .rev()
                                        .skip(range.start)
                                        .take(range.len())
                                        .map(|r| (r.seq, r.formatted_time(), r.line.clone()))
                                        .collect();

                                    rows.into_iter()
                                        .map(|(seq, time, line)| {
                                            h_flex()
                                                .w_full()
                                                .px_3()
                                                .py_1()
                                                .gap_3()
                                                .border_b_1()
                                                .border_color(theme.border.opacity(0.35))
                                                .font_family(theme.mono_font_family.clone())
                                                .text_xs()
                                                .child(
                                                    div()
                                                        .text_color(theme.muted_foreground)
                                                        .child(format!("#{seq} {time}")),
                                                )
                                                .child(
                                                    div()
                                                        .flex_1()
                                                        .text_color(theme.foreground)
                                                        .child(line),
                                                )
                                        })
                                        .collect()
                                },
                            )
                            .track_scroll(&self.console_scroll),
                        )
                        .into_any_element()
                };

                v_flex()
                    .w_full()
                    .gap_3()
                    .child(
                        h_flex()
                            .w_full()
                            .items_center()
                            .justify_between()
                            .flex_wrap()
                            .gap_2()
                            .child(div().text_xs().text_color(theme.muted_foreground).child(
                                format!(
                                    "{total_console} console lines (newest {CONSOLE_CAPACITY} kept)"
                                ),
                            ))
                            .child(
                                Button::new("console-clear")
                                    .ghost()
                                    .label("Clear console")
                                    .disabled(total_console == 0)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.state.update(cx, |s, cx| s.clear_console(cx));
                                    })),
                            ),
                    )
                    .child(console_box)
                    .into_any_element()
            }
        };

        v_flex()
            .w_full()
            .gap_5()
            .child(page_header(
                "Diagnostics",
                "Logs",
                "Virtualized protocol traffic inspection, JSON export, and raw device console output.",
                Some(
                    h_flex()
                        .flex_wrap()
                        .gap_2()
                        .child({
                            let btn = Button::new("logs-tab-protocol")
                                .label(format!("Protocol ({total_protocol})"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.active_tab = LogsTab::Protocol;
                                    cx.notify();
                                }));
                            if self.active_tab == LogsTab::Protocol {
                                btn.primary()
                            } else {
                                btn.outline()
                            }
                        })
                        .child({
                            let btn = Button::new("logs-tab-console")
                                .label(format!("Device console ({total_console})"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.active_tab = LogsTab::Console;
                                    cx.notify();
                                }));
                            if self.active_tab == LogsTab::Console {
                                btn.primary()
                            } else {
                                btn.outline()
                            }
                        })
                        .into_any_element(),
                ),
                cx,
            ))
            .child(content_area)
    }
}
