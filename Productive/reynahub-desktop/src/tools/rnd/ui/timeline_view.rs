use chrono::{DateTime, Utc};
use dioxus::prelude::*;

use crate::tools::rnd::model::Project;
use crate::tools::rnd::state::today_wib;
use crate::tools::rnd::timeline::timeline_bars;

fn fmt_ts(ts: i64) -> String {
    DateTime::<Utc>::from_timestamp_millis(ts)
        .map(|d| d.format("%Y-%m-%d").to_string())
        .unwrap_or_else(|| "—".to_string())
}

struct Row {
    title: String,
    target_date: String,
    status: String,
    label_style: String,
    bar_style: String,
}

#[component]
pub fn TimelineView(project: Project) -> Element {
    let today = today_wib();
    let data = timeline_bars(&project, &today);
    if data.bars.is_empty() {
        return rsx! {
            div {
                class: "state-panel",
                "Belum ada tanggal target. Tambahkan tanggal pada tahapan untuk melihat timeline."
            }
        };
    }

    let lo = fmt_ts(data.lo_ts);
    let hi = fmt_ts(data.hi_ts);
    let today_pct = format!("{:.2}%", data.today_pct);
    let today_style = format!("left: {today_pct};");
    let rows: Vec<Row> = data
        .bars
        .iter()
        .map(|bar| Row {
            title: if bar.title.trim().is_empty() {
                "Tanpa judul".to_string()
            } else {
                bar.title.clone()
            },
            target_date: if bar.status == "Overdue" {
                format!("{} (overdue)", bar.target_date)
            } else {
                bar.target_date.clone()
            },
            status: bar.status.clone(),
            label_style: format!("padding-left: {}px;", bar.depth * 14),
            bar_style: format!("left: {:.2}%; width: {:.2}%;", bar.left_pct, bar.width_pct),
        })
        .collect();

    rsx! {
        div { class: "timeline",
            div { class: "tl-legend",
                span { class: "tl-legend-item",
                    span { class: "tl-legend-swatch", "data-status": "Selesai" }
                    "Selesai"
                }
                span { class: "tl-legend-item",
                    span { class: "tl-legend-swatch", "data-status": "Berjalan" }
                    "Berjalan"
                }
                span { class: "tl-legend-item",
                    span { class: "tl-legend-swatch", "data-status": "Belum mulai" }
                    "Belum mulai"
                }
                span { class: "tl-legend-item",
                    span { class: "tl-legend-swatch", "data-status": "Overdue" }
                    "Overdue"
                }
            }
            div { class: "tl-range",
                span { "{lo}" }
                span { "{hi}" }
            }
            div { class: "tl-rows",
                for (index, row) in rows.into_iter().enumerate() {
                    div { key: "{index}-{row.title}", class: "tl-row",
                        div { class: "tl-label", style: "{row.label_style}",
                            span { "{row.title}" }
                            span { class: "tl-label-date", "{row.target_date}" }
                        }
                        div { class: "tl-track",
                            div { class: "tl-today", style: "{today_style}",
                                if index == 0 {
                                    span { class: "tl-today-label", "Hari ini" }
                                }
                            }
                            div {
                                class: "tl-bar",
                                "data-status": "{row.status}",
                                style: "{row.bar_style}",
                                title: "{row.title} — {row.status}",
                            }
                        }
                    }
                }
            }
        }
    }
}
