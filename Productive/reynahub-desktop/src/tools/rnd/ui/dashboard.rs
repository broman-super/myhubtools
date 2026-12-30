use dioxus::prelude::*;

use crate::tools::rnd::model::Project;
use crate::tools::rnd::state::{dashboard_summary, filter_projects};
use crate::tools::rnd::tree::{checklist_progress, effective_status};
use crate::tools::rnd::ui::LoadStatus;

pub const PROJECT_STATUSES: [&str; 4] = ["Ideation", "On Track", "At Risk", "Done"];
pub const PRIORITIES: [&str; 4] = ["", "P1", "P2", "P3"];
const STATUS_FILTERS: [(&str, &str); 5] = [
    ("all", "Semua"),
    ("Ideation", "Ideation"),
    ("On Track", "On Track"),
    ("At Risk", "At Risk"),
    ("Done", "Done"),
];

pub(crate) fn status_badge_class(status: &str) -> &'static str {
    match status {
        "On Track" => "badge badge-success",
        "At Risk" => "badge badge-warning",
        "Done" => "badge badge-info",
        "Ideation" => "badge badge-purple",
        _ => "badge badge-neutral",
    }
}

pub(crate) fn priority_badge_class(priority: &str) -> &'static str {
    match priority {
        "P1" => "badge badge-danger",
        "P2" => "badge badge-warning",
        "P3" => "badge badge-info",
        _ => "badge badge-neutral",
    }
}

#[component]
pub fn Dashboard(
    projects: Vec<Project>,
    status: LoadStatus,
    on_open_project: EventHandler<String>,
    on_new_project: EventHandler<()>,
    on_retry: EventHandler<()>,
) -> Element {
    let mut query = use_signal(String::new);
    let mut status_filter = use_signal(|| "all".to_string());
    let mut show_archived = use_signal(|| false);

    let today = crate::tools::rnd::state::today_wib();
    let ready = matches!(status, LoadStatus::Ready);

    let content: Element = match status {
        LoadStatus::Loading => rsx! {
            div { class: "state-panel",
                div { class: "spinner" }
                p { "Memuat data roadmap..." }
            }
        },
        LoadStatus::Failed(message) => rsx! {
            div { class: "state-panel error", role: "alert",
                p { class: "state-title", "Gagal memuat data" }
                p { "{message}" }
                button {
                    class: "btn btn-primary",
                    r#type: "button",
                    onclick: move |_| on_retry.call(()),
                    "Coba lagi"
                }
            }
        },
        LoadStatus::Ready => {
            let summary = dashboard_summary(&projects, &today);
            let filtered: Vec<Project> = filter_projects(
                &projects,
                &query(),
                &status_filter(),
                show_archived(),
                &today,
            )
            .into_iter()
            .cloned()
            .collect();
            let empty_message = if query().trim().is_empty() {
                "Belum ada project. Tambahkan project baru untuk mulai melacak roadmap.".to_string()
            } else {
                format!("Tidak ada hasil untuk \"{}\".", query().trim())
            };

            rsx! {
                div { class: "summary-grid",
                    div { class: "card summary-card",
                        div { class: "summary-label",
                            span { class: "summary-dot" }
                            "Total Proyek"
                        }
                        div { class: "summary-value", "{summary.total}" }
                    }
                    div { class: "card summary-card",
                        div { class: "summary-label",
                            span { class: "summary-dot active" }
                            "Aktif"
                        }
                        div { class: "summary-value", "{summary.active}" }
                    }
                    div { class: "card summary-card",
                        div { class: "summary-label",
                            span { class: "summary-dot done" }
                            "Selesai"
                        }
                        div { class: "summary-value", "{summary.done}" }
                    }
                    div { class: "card summary-card",
                        div { class: "summary-label",
                            span { class: "summary-dot risk" }
                            "At Risk"
                        }
                        div { class: "summary-value", "{summary.at_risk}" }
                    }
                }

                div { class: "toolbar",
                    input {
                        class: "input search-input",
                        r#type: "text",
                        value: "{query}",
                        placeholder: "Cari nama atau kode proyek...",
                        oninput: move |evt| query.set(evt.value()),
                        onkeydown: move |evt| evt.stop_propagation(),
                    }
                    div { class: "chip-row",
                        for (key, label) in STATUS_FILTERS {
                            button {
                                key: "{key}",
                                class: if status_filter() == key { "chip active" } else { "chip" },
                                r#type: "button",
                                "aria-pressed": if status_filter() == key { "true" } else { "false" },
                                onclick: move |_| status_filter.set(key.to_string()),
                                "{label}"
                            }
                        }
                        button {
                            class: if show_archived() { "chip active" } else { "chip" },
                            r#type: "button",
                            "aria-pressed": if show_archived() { "true" } else { "false" },
                            onclick: move |_| show_archived.toggle(),
                            "Tampilkan arsip"
                        }
                    }
                }

                h2 { class: "section-title", "Semua Project" }
                if filtered.is_empty() {
                    div { class: "state-panel", "{empty_message}" }
                } else {
                    div { class: "project-grid",
                        for project in filtered {
                            ProjectCard {
                                key: "{project.id}",
                                project,
                                on_open: on_open_project,
                            }
                        }
                    }
                }
            }
        }
    };

    rsx! {
        div { class: "dashboard",
            div { class: "dashboard-header",
                div {
                    h1 { class: "dashboard-title", "Dashboard" }
                    p { class: "dashboard-subtitle", "Ringkasan progres produk baru Divisi R&D." }
                }
                if ready {
                    button {
                        class: "btn btn-primary",
                        r#type: "button",
                        onclick: move |_| on_new_project.call(()),
                        "Proyek Baru"
                    }
                }
            }
            {content}
        }
    }
}

#[component]
fn ProjectCard(project: Project, on_open: EventHandler<String>) -> Element {
    let today = crate::tools::rnd::state::today_wib();
    let effective = effective_status(&project, &today).to_string();
    let (done, total) = checklist_progress(&project);
    let pct = if total > 0 {
        ((done as f64 / total as f64) * 100.0).round() as u32
    } else {
        0
    };
    let status_class = status_badge_class(&effective);
    let priority_class = priority_badge_class(&project.priority);
    let title = if project.name.trim().is_empty() {
        "Tanpa nama".to_string()
    } else {
        project.name.clone()
    };
    let meta = [project.code.trim(), project.category.trim()]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
    let meta = if meta.is_empty() {
        "Tanpa kode".to_string()
    } else {
        meta
    };
    let description = if project.description.trim().is_empty() {
        "Tidak ada deskripsi.".to_string()
    } else {
        project.description.clone()
    };
    let tags: Vec<String> = project.tags.iter().take(3).cloned().collect();
    let extra_tags = project.tags.len().saturating_sub(3);
    let target = if project.target_release_date.trim().is_empty() {
        "—".to_string()
    } else {
        project.target_release_date.clone()
    };
    let open_id = project.id.clone();
    let key_open_id = project.id.clone();
    let card_id = project.id.clone();

    rsx! {
        article {
            class: "project-card",
            role: "button",
            tabindex: "0",
            "data-project-id": "{card_id}",
            onclick: move |_| on_open.call(open_id.clone()),
            onkeydown: move |evt: KeyboardEvent| {
                let key = evt.key();
                let space = matches!(&key, Key::Character(c) if c == " ");
                if key == Key::Enter || space {
                    evt.prevent_default();
                    on_open.call(key_open_id.clone());
                }
            },
            div { class: "project-card-top",
                div { class: "project-card-badges",
                    span { class: "{status_class}", "{effective}" }
                    if !project.priority.trim().is_empty() {
                        span { class: "{priority_class}", "{project.priority}" }
                    }
                    if project.archived {
                        span { class: "badge badge-warning", "Arsip" }
                    }
                }
            }
            h3 { class: "project-card-title", "{title}" }
            p { class: "project-card-meta", "{meta}" }
            p { class: "project-card-desc", "{description}" }
            div { class: "project-card-footer",
                if !tags.is_empty() {
                    div { class: "project-card-tags",
                        for tag in tags {
                            span { class: "tag", "{tag}" }
                        }
                        if extra_tags > 0 {
                            span { class: "tag", "+{extra_tags}" }
                        }
                    }
                }
                div { class: "progress-meta",
                    span { "Progress checklist ({done}/{total})" }
                    strong { "{pct}%" }
                }
                div { class: "progress",
                    div { class: "progress-fill", style: "width: {pct}%;" }
                }
                p { class: "project-card-meta", style: "margin: 10px 0 0;",
                    "Target rilis: {target}"
                }
            }
        }
    }
}
