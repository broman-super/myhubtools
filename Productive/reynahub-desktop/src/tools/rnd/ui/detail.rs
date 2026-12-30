use dioxus::prelude::*;

use crate::tools::rnd::model::{ChecklistItem, Milestone, Project};
use crate::tools::rnd::state::{
    checklist_add, checklist_delete, checklist_toggle, checklist_update, milestone_add,
    milestone_add_child, milestone_delete, milestone_update, project_soft_delete, today_wib,
    SaveQueue,
};
use crate::tools::rnd::tree::{checklist_progress, effective_status, flatten};
use crate::tools::rnd::ui::dashboard::{priority_badge_class, status_badge_class};
use crate::tools::rnd::ui::forms::{ChecklistForm, ConfirmDialog, MilestoneForm};
use crate::tools::rnd::ui::timeline_view::TimelineView;

#[derive(Clone, PartialEq)]
enum MilestoneTarget {
    NewRoot,
    NewChild(String),
    Edit(Milestone),
}

#[derive(Clone, PartialEq)]
struct ChecklistTarget {
    milestone_id: String,
    item: Option<ChecklistItem>,
}

#[derive(Clone, PartialEq)]
enum ConfirmAction {
    DeleteProject,
    DeleteMilestone { id: String, title: String },
    DeleteChecklist {
        milestone_id: String,
        item_id: String,
        title: String,
    },
}

fn now_iso() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

fn milestone_badge_class(status: &str) -> &'static str {
    match status {
        "Selesai" => "badge badge-success",
        "Berjalan" => "badge badge-info",
        _ => "badge badge-neutral",
    }
}

fn display_title(title: &str, fallback: &str) -> String {
    if title.trim().is_empty() {
        fallback.to_string()
    } else {
        title.to_string()
    }
}

#[component]
pub fn Detail(
    project_id: String,
    projects: Signal<Vec<Project>>,
    save_queue: Signal<SaveQueue>,
    on_back: EventHandler<()>,
    on_edit_project: EventHandler<Project>,
    on_deleted: EventHandler<()>,
) -> Element {
    let mut tab = use_signal(|| "roadmap".to_string());
    let mut milestone_modal = use_signal(|| None::<MilestoneTarget>);
    let mut checklist_modal = use_signal(|| None::<ChecklistTarget>);
    let mut confirm = use_signal(|| None::<ConfirmAction>);

    let today = today_wib();
    let Some(project) = projects().into_iter().find(|p| p.id == project_id) else {
        return rsx! {
            div { class: "detail",
                button {
                    class: "btn btn-secondary btn-sm",
                    r#type: "button",
                    onclick: move |_| on_back.call(()),
                    "Kembali"
                }
                div { class: "state-panel", style: "margin-top: 16px;", "Proyek tidak ditemukan." }
            }
        };
    };

    let effective = effective_status(&project, &today).to_string();
    let status_class = status_badge_class(&effective);
    let priority_class = priority_badge_class(&project.priority);
    let (done, total) = checklist_progress(&project);
    let pct = if total > 0 {
        ((done as f64 / total as f64) * 100.0).round() as u32
    } else {
        0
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
    let start_label = if project.start_date.trim().is_empty() {
        "—".to_string()
    } else {
        project.start_date.clone()
    };
    let target_label = if project.target_release_date.trim().is_empty() {
        "—".to_string()
    } else {
        project.target_release_date.clone()
    };
    let title = display_title(&project.name, "Tanpa nama");
    let project_for_edit = project.clone();
    let flat: Vec<(usize, Milestone)> = flatten(&project.milestones)
        .into_iter()
        .map(|(depth, m)| (depth, m.clone()))
        .collect();

    let milestone_modal_el: Option<Element> = milestone_modal().map(|target| {
        let key = match &target {
            MilestoneTarget::NewRoot => "ms-new-root".to_string(),
            MilestoneTarget::NewChild(parent) => format!("ms-new-{parent}"),
            MilestoneTarget::Edit(m) => format!("ms-edit-{}", m.id),
        };
        let initial = match &target {
            MilestoneTarget::Edit(m) => Some(m.clone()),
            _ => None,
        };
        let pid = project_id.clone();
        rsx! {
            MilestoneForm {
                key: "{key}",
                initial,
                on_close: move |_| milestone_modal.set(None),
                on_save: move |fields: Milestone| {
                    let Some(target_now) = milestone_modal() else {
                        return;
                    };
                    let today = today_wib();
                    {
                        let mut p = projects.write();
                        let mut q = save_queue.write();
                        match target_now {
                            MilestoneTarget::NewRoot => {
                                milestone_add(&mut p, &mut q, &pid, fields, &today);
                            }
                            MilestoneTarget::NewChild(parent) => {
                                milestone_add_child(&mut p, &mut q, &pid, &parent, fields, &today);
                            }
                            MilestoneTarget::Edit(existing) => {
                                milestone_update(
                                    &mut p,
                                    &mut q,
                                    &pid,
                                    &existing.id,
                                    fields,
                                    &today,
                                );
                            }
                        }
                    }
                    milestone_modal.set(None);
                },
            }
        }
    });

    let checklist_modal_el: Option<Element> = checklist_modal().map(|target| {
        let key = match &target.item {
            Some(item) => format!("cl-edit-{}", item.id),
            None => format!("cl-new-{}", target.milestone_id),
        };
        let initial = target.item.clone();
        let milestone_id = target.milestone_id.clone();
        let pid = project_id.clone();
        rsx! {
            ChecklistForm {
                key: "{key}",
                initial,
                on_close: move |_| checklist_modal.set(None),
                on_save: move |item: ChecklistItem| {
                    let Some(target) = checklist_modal() else {
                        return;
                    };
                    let today = today_wib();
                    {
                        let mut p = projects.write();
                        let mut q = save_queue.write();
                        match target.item {
                            Some(existing) => {
                                checklist_update(
                                    &mut p,
                                    &mut q,
                                    &pid,
                                    &milestone_id,
                                    &existing.id,
                                    item,
                                    &today,
                                );
                            }
                            None => {
                                checklist_add(
                                    &mut p,
                                    &mut q,
                                    &pid,
                                    &milestone_id,
                                    item,
                                    &today,
                                );
                            }
                        }
                    }
                    checklist_modal.set(None);
                },
            }
        }
    });

    let confirm_el: Option<Element> = confirm().map(|action| {
        let (heading, message, confirm_label) = match &action {
            ConfirmAction::DeleteProject => (
                "Hapus proyek".to_string(),
                format!(
                    "Proyek \"{}\" akan dipindahkan ke sampah dan disembunyikan dari daftar. Data tetap tersimpan dan dapat dipulihkan lewat halaman Trash di web.",
                    project.name
                ),
                "Hapus proyek".to_string(),
            ),
            ConfirmAction::DeleteMilestone { title, .. } => (
                "Hapus tahapan".to_string(),
                format!(
                    "Tahapan \"{title}\" beserta sub-tahapan dan checklist di dalamnya akan dihapus."
                ),
                "Hapus tahapan".to_string(),
            ),
            ConfirmAction::DeleteChecklist { title, .. } => (
                "Hapus item checklist".to_string(),
                format!("Item checklist \"{title}\" akan dihapus."),
                "Hapus item".to_string(),
            ),
        };
        let pid = project_id.clone();
        rsx! {
            ConfirmDialog {
                title: heading,
                message,
                confirm_label,
                on_cancel: move |_| confirm.set(None),
                on_confirm: move |_| {
                    let Some(action) = confirm() else {
                        return;
                    };
                    match action {
                        ConfirmAction::DeleteProject => {
                            {
                                let mut p = projects.write();
                                let mut q = save_queue.write();
                                project_soft_delete(&mut p, &mut q, &pid, &now_iso());
                            }
                            confirm.set(None);
                            on_deleted.call(());
                        }
                        ConfirmAction::DeleteMilestone { id, .. } => {
                            {
                                let mut p = projects.write();
                                let mut q = save_queue.write();
                                milestone_delete(&mut p, &mut q, &pid, &id);
                            }
                            confirm.set(None);
                        }
                        ConfirmAction::DeleteChecklist {
                            milestone_id,
                            item_id,
                            ..
                        } => {
                            {
                                let mut p = projects.write();
                                let mut q = save_queue.write();
                                checklist_delete(&mut p, &mut q, &pid, &milestone_id, &item_id);
                            }
                            confirm.set(None);
                        }
                    }
                },
            }
        }
    });

    let tags = project.tags.clone();
    let description = project.description.trim().to_string();

    rsx! {
        div { class: "detail",
            div { class: "detail-topbar",
                button {
                    class: "btn btn-secondary btn-sm",
                    r#type: "button",
                    onclick: move |_| on_back.call(()),
                    "Kembali"
                }
                div { class: "detail-actions",
                    button {
                        class: "btn btn-secondary btn-sm",
                        r#type: "button",
                        onclick: move |_| on_edit_project.call(project_for_edit.clone()),
                        "Edit proyek"
                    }
                    button {
                        class: "btn btn-danger btn-sm",
                        r#type: "button",
                        onclick: move |_| confirm.set(Some(ConfirmAction::DeleteProject)),
                        "Hapus proyek"
                    }
                }
            }

            div { class: "card detail-header",
                div { class: "detail-title-row",
                    h1 { class: "detail-title", "{title}" }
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
                p { class: "detail-meta", "{meta}" }
                if !description.is_empty() {
                    p { class: "detail-desc", "{description}" }
                }
                if !tags.is_empty() {
                    div { class: "project-card-tags",
                        for tag in tags {
                            span { key: "{tag}", class: "tag", "{tag}" }
                        }
                    }
                }
                div { class: "detail-progress",
                    div { class: "progress-meta",
                        span { "Progress checklist ({done}/{total})" }
                        strong { "{pct}%" }
                    }
                    div { class: "progress",
                        div { class: "progress-fill", style: "width: {pct}%;" }
                    }
                }
                div { class: "detail-dates",
                    span { "Mulai: {start_label}" }
                    span { "Target rilis: {target_label}" }
                }
            }

            div { class: "detail-tabs", role: "tablist",
                button {
                    class: if tab() == "roadmap" { "tab active" } else { "tab" },
                    r#type: "button",
                    role: "tab",
                    "aria-selected": if tab() == "roadmap" { "true" } else { "false" },
                    onclick: move |_| tab.set("roadmap".to_string()),
                    "Roadmap"
                }
                button {
                    class: if tab() == "timeline" { "tab active" } else { "tab" },
                    r#type: "button",
                    role: "tab",
                    "aria-selected": if tab() == "timeline" { "true" } else { "false" },
                    onclick: move |_| tab.set("timeline".to_string()),
                    "Timeline"
                }
            }

            if tab() == "timeline" {
                TimelineView { project: project.clone() }
            } else {
                div { class: "roadmap-toolbar",
                    h2 { class: "section-title", style: "margin: 0;", "Tahapan" }
                    button {
                        class: "btn btn-primary btn-sm",
                        r#type: "button",
                        onclick: move |_| milestone_modal.set(Some(MilestoneTarget::NewRoot)),
                        "Tambah tahapan"
                    }
                }
                if flat.is_empty() {
                    div { class: "state-panel",
                        "Belum ada tahapan. Tambahkan milestone untuk mulai menyusun roadmap."
                    }
                } else {
                    div { class: "milestone-list",
                        for (depth, m) in flat {
                            MilestoneRow {
                                key: "{m.id}",
                                milestone: m.clone(),
                                depth,
                                today: today.clone(),
                                project_id: project_id.clone(),
                                projects,
                                save_queue,
                                on_edit: move |m: Milestone| milestone_modal.set(Some(MilestoneTarget::Edit(m))),
                                on_delete: move |(id, title): (String, String)| confirm.set(Some(ConfirmAction::DeleteMilestone { id, title })),
                                on_add_child: move |parent_id: String| milestone_modal.set(Some(MilestoneTarget::NewChild(parent_id))),
                                on_add_checklist: move |milestone_id: String| checklist_modal.set(Some(ChecklistTarget { milestone_id, item: None })),
                                on_edit_checklist: move |(milestone_id, item): (String, ChecklistItem)| checklist_modal.set(Some(ChecklistTarget { milestone_id, item: Some(item) })),
                                on_delete_checklist: move |(milestone_id, item_id, title): (String, String, String)| confirm.set(Some(ConfirmAction::DeleteChecklist { milestone_id, item_id, title })),
                            }
                        }
                    }
                }
            }

            {milestone_modal_el}
            {checklist_modal_el}
            {confirm_el}
        }
    }
}

#[component]
fn MilestoneRow(
    milestone: Milestone,
    depth: usize,
    today: String,
    project_id: String,
    projects: Signal<Vec<Project>>,
    save_queue: Signal<SaveQueue>,
    on_edit: EventHandler<Milestone>,
    on_delete: EventHandler<(String, String)>,
    on_add_child: EventHandler<String>,
    on_add_checklist: EventHandler<String>,
    on_edit_checklist: EventHandler<(String, ChecklistItem)>,
    on_delete_checklist: EventHandler<(String, String, String)>,
) -> Element {
    let m = milestone;
    let status_text = if m.status.trim().is_empty() {
        "Belum mulai".to_string()
    } else {
        m.status.clone()
    };
    let status_class = milestone_badge_class(&status_text);
    let overdue = !m.target_date.trim().is_empty()
        && m.target_date.as_str() < today.as_str()
        && m.status != "Selesai";
    let target = if m.target_date.trim().is_empty() {
        "—".to_string()
    } else {
        m.target_date.clone()
    };
    let title = display_title(&m.title, "Tanpa judul");
    let description = m.description.trim().to_string();
    let indent = format!("margin-left: {}px;", depth * 22);
    let checklist_items = m.checklist.clone();

    let m_edit = m.clone();
    let delete_id = m.id.clone();
    let delete_title = title.clone();
    let child_parent = m.id.clone();
    let add_checklist_mid = m.id.clone();
    let checklist_milestone_id = m.id.clone();

    rsx! {
        article {
            class: if depth > 0 { "card milestone-node child" } else { "card milestone-node" },
            style: "{indent}",
            div { class: "milestone-head",
                div { class: "milestone-title-row",
                    h3 { class: "milestone-title", "{title}" }
                    span { class: "{status_class}", "{status_text}" }
                    if overdue {
                        span { class: "badge badge-warning", "Overdue" }
                    }
                    span { class: "milestone-target", "Target: {target}" }
                }
                div { class: "milestone-actions",
                    button {
                        class: "btn btn-ghost btn-sm",
                        r#type: "button",
                        title: "Tambah sub-tahapan",
                        onclick: move |_| on_add_child.call(child_parent.clone()),
                        "Tambah sub"
                    }
                    button {
                        class: "btn btn-ghost btn-sm",
                        r#type: "button",
                        title: "Edit tahapan",
                        onclick: move |_| on_edit.call(m_edit.clone()),
                        "Edit"
                    }
                    button {
                        class: "btn btn-ghost btn-sm danger-text",
                        r#type: "button",
                        title: "Hapus tahapan",
                        onclick: move |_| on_delete.call((delete_id.clone(), delete_title.clone())),
                        "Hapus"
                    }
                }
            }
            if !description.is_empty() {
                p { class: "milestone-desc", "{description}" }
            }
            div { class: "checklist-section",
                div { class: "checklist-head",
                    span { class: "checklist-label", "Checklist" }
                    button {
                        class: "btn btn-ghost btn-sm",
                        r#type: "button",
                        title: "Tambah item checklist",
                        onclick: move |_| on_add_checklist.call(add_checklist_mid.clone()),
                        "Tambah item"
                    }
                }
                if checklist_items.is_empty() {
                    p { class: "checklist-empty", "Belum ada item checklist." }
                } else {
                    div { class: "checklist",
                        for item in checklist_items {
                            ChecklistRow {
                                key: "{item.id}",
                                item,
                                milestone_id: checklist_milestone_id.clone(),
                                project_id: project_id.clone(),
                                today: today.clone(),
                                projects,
                                save_queue,
                                on_edit: on_edit_checklist,
                                on_delete: on_delete_checklist,
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn ChecklistRow(
    item: ChecklistItem,
    milestone_id: String,
    project_id: String,
    today: String,
    projects: Signal<Vec<Project>>,
    save_queue: Signal<SaveQueue>,
    on_edit: EventHandler<(String, ChecklistItem)>,
    on_delete: EventHandler<(String, String, String)>,
) -> Element {
    let title = display_title(&item.title, "Tanpa judul");
    let notes = item.notes.trim().to_string();
    let completed_at = item.completed_at.clone();
    let edit_item = item.clone();
    let edit_mid = milestone_id.clone();
    let del_mid = milestone_id.clone();
    let del_id = item.id.clone();
    let del_title = title.clone();
    let mid_toggle = milestone_id.clone();
    let pid_toggle = project_id.clone();
    let item_id_toggle = item.id.clone();
    let today_toggle = today.clone();
    let aria_toggle = if item.is_completed {
        "Tandai belum selesai"
    } else {
        "Tandai selesai"
    };

    rsx! {
        div { class: "checklist-item",
            label { class: "checklist-check-wrap",
                input {
                    r#type: "checkbox",
                    class: "checklist-check",
                    checked: item.is_completed,
                    title: "{aria_toggle}",
                    "aria-label": "{aria_toggle}",
                    onchange: move |_| {
                        let mut p = projects.write();
                        let mut q = save_queue.write();
                        checklist_toggle(
                            &mut p,
                            &mut q,
                            &pid_toggle,
                            &mid_toggle,
                            &item_id_toggle,
                            &today_toggle,
                        );
                    },
                }
                div { class: "checklist-text",
                    span {
                        class: if item.is_completed { "checklist-title done" } else { "checklist-title" },
                        "{title}"
                    }
                    if !notes.is_empty() {
                        span { class: "checklist-notes", "{notes}" }
                    }
                    if let Some(at) = completed_at {
                        if item.is_completed && !at.trim().is_empty() {
                            span { class: "checklist-done-at", "Selesai: {at}" }
                        }
                    }
                }
            }
            div { class: "checklist-actions",
                button {
                    class: "btn btn-ghost btn-sm",
                    r#type: "button",
                    title: "Edit item checklist",
                    onclick: move |_| on_edit.call((edit_mid.clone(), edit_item.clone())),
                    "Edit"
                }
                button {
                    class: "btn btn-ghost btn-sm danger-text",
                    r#type: "button",
                    title: "Hapus item checklist",
                    onclick: move |_| on_delete.call((del_mid.clone(), del_id.clone(), del_title.clone())),
                    "Hapus"
                }
            }
        }
    }
}
