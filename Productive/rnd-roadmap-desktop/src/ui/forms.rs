use chrono::NaiveDate;
use dioxus::prelude::*;

use crate::model::{ChecklistItem, Milestone, Project};
use crate::ui::dashboard::{PRIORITIES, PROJECT_STATUSES};

pub const MILESTONE_STATUSES: [&str; 3] = ["Belum mulai", "Berjalan", "Selesai"];

fn valid_ymd(s: &str) -> bool {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").is_ok()
}

#[component]
pub fn ModalCloseButton(on_close: EventHandler<()>) -> Element {
    rsx! {
        button {
            class: "btn-icon",
            r#type: "button",
            title: "Tutup",
            "aria-label": "Tutup",
            onclick: move |_| on_close.call(()),
            "×"
        }
    }
}

/// Form proyek (buat baru atau edit). `project: None` = proyek baru.
/// ID proyek baru diisi oleh `state::project_add`.
#[component]
pub fn ProjectForm(
    project: Option<Project>,
    on_save: EventHandler<Project>,
    on_close: EventHandler<()>,
) -> Element {
    let editing = project.is_some();
    let base = project.clone();
    let init = project.unwrap_or_default();

    let mut name = use_signal(|| init.name.clone());
    let mut code = use_signal(|| init.code.clone());
    let mut category = use_signal(|| init.category.clone());
    let mut description = use_signal(|| init.description.clone());
    let mut status = use_signal(|| {
        if init.status.trim().is_empty() {
            "Ideation".to_string()
        } else {
            init.status.clone()
        }
    });
    let mut priority = use_signal(|| init.priority.clone());
    let mut tags = use_signal(|| init.tags.join(", "));
    let mut start_date = use_signal(|| init.start_date.clone());
    let mut target_date = use_signal(|| init.target_release_date.clone());
    let mut archived = use_signal(|| init.archived);
    let mut error = use_signal(|| None::<String>);

    let onsubmit = move |evt: FormEvent| {
        evt.prevent_default();
        let name_value = name().trim().to_string();
        if name_value.is_empty() {
            error.set(Some("Nama proyek wajib diisi.".to_string()));
            return;
        }
        let start_value = start_date().trim().to_string();
        if !start_value.is_empty() && !valid_ymd(&start_value) {
            error.set(Some("Tanggal mulai harus berformat YYYY-MM-DD.".to_string()));
            return;
        }
        let target_value = target_date().trim().to_string();
        if !target_value.is_empty() && !valid_ymd(&target_value) {
            error.set(Some("Target rilis harus berformat YYYY-MM-DD.".to_string()));
            return;
        }
        error.set(None);
        let mut p = base.clone().unwrap_or_default();
        p.name = name_value;
        p.code = code().trim().to_string();
        p.category = category().trim().to_string();
        p.description = description().trim().to_string();
        p.status = status();
        p.priority = priority();
        p.tags = tags()
            .split(',')
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .map(str::to_string)
            .collect();
        p.start_date = start_value;
        p.target_release_date = target_value;
        p.archived = archived();
        on_save.call(p);
    };

    let title = if editing { "Edit Proyek" } else { "Proyek Baru" };

    rsx! {
        div {
            class: "modal-backdrop",
            onclick: move |_| on_close.call(()),
            form {
                class: "modal",
                onclick: move |evt| evt.stop_propagation(),
                onsubmit,
                div { class: "modal-header",
                    h2 { class: "modal-title", "{title}" }
                    ModalCloseButton { on_close }
                }
                div { class: "modal-body",
                    label { class: "field",
                        span { class: "field-label", "Nama proyek *" }
                        input {
                            class: "input",
                            r#type: "text",
                            value: "{name}",
                            placeholder: "Contoh: Sensor IoT Generasi 2",
                            oninput: move |evt| name.set(evt.value()),
                            onkeydown: move |evt| evt.stop_propagation(),
                        }
                    }
                    div { class: "field-row",
                        label { class: "field",
                            span { class: "field-label", "Kode" }
                            input {
                                class: "input",
                                r#type: "text",
                                value: "{code}",
                                placeholder: "Contoh: IOT-02",
                                oninput: move |evt| code.set(evt.value()),
                                onkeydown: move |evt| evt.stop_propagation(),
                            }
                        }
                        label { class: "field",
                            span { class: "field-label", "Kategori" }
                            input {
                                class: "input",
                                r#type: "text",
                                value: "{category}",
                                placeholder: "Contoh: IoT",
                                oninput: move |evt| category.set(evt.value()),
                                onkeydown: move |evt| evt.stop_propagation(),
                            }
                        }
                    }
                    label { class: "field",
                        span { class: "field-label", "Deskripsi" }
                        textarea {
                            class: "textarea",
                            value: "{description}",
                            placeholder: "Ringkasan singkat proyek",
                            oninput: move |evt| description.set(evt.value()),
                            onkeydown: move |evt| evt.stop_propagation(),
                        }
                    }
                    div { class: "field-row",
                        label { class: "field",
                            span { class: "field-label", "Status" }
                            select {
                                class: "select",
                                value: "{status}",
                                oninput: move |evt| status.set(evt.value()),
                                onkeydown: move |evt| evt.stop_propagation(),
                                for s in PROJECT_STATUSES {
                                    option { value: "{s}", selected: status() == s, "{s}" }
                                }
                            }
                        }
                        label { class: "field",
                            span { class: "field-label", "Prioritas" }
                            select {
                                class: "select",
                                value: "{priority}",
                                oninput: move |evt| priority.set(evt.value()),
                                onkeydown: move |evt| evt.stop_propagation(),
                                for p in PRIORITIES {
                                    option { value: "{p}", selected: priority() == p,
                                        if p.is_empty() { "Tanpa prioritas" } else { "{p}" }
                                    }
                                }
                            }
                        }
                    }
                    label { class: "field",
                        span { class: "field-label", "Tag (pisahkan dengan koma)" }
                        input {
                            class: "input",
                            r#type: "text",
                            value: "{tags}",
                            placeholder: "Contoh: sensor, iot, prototipe",
                            oninput: move |evt| tags.set(evt.value()),
                            onkeydown: move |evt| evt.stop_propagation(),
                        }
                    }
                    div { class: "field-row",
                        label { class: "field",
                            span { class: "field-label", "Tanggal mulai" }
                            input {
                                class: "input",
                                r#type: "date",
                                value: "{start_date}",
                                oninput: move |evt| start_date.set(evt.value()),
                                onkeydown: move |evt| evt.stop_propagation(),
                            }
                        }
                        label { class: "field",
                            span { class: "field-label", "Target rilis" }
                            input {
                                class: "input",
                                r#type: "date",
                                value: "{target_date}",
                                oninput: move |evt| target_date.set(evt.value()),
                                onkeydown: move |evt| evt.stop_propagation(),
                            }
                        }
                    }
                    label { class: "checkbox-row",
                        input {
                            r#type: "checkbox",
                            checked: archived(),
                            onchange: move |evt| archived.set(evt.checked()),
                            onkeydown: move |evt| evt.stop_propagation(),
                        }
                        "Arsipkan proyek"
                    }
                    {error().map(|msg| rsx! {
                        div { class: "field-error", role: "alert", "{msg}" }
                    })}
                }
                div { class: "modal-footer",
                    button {
                        class: "btn btn-secondary",
                        r#type: "button",
                        onclick: move |_| on_close.call(()),
                        "Batal"
                    }
                    button {
                        class: "btn btn-primary",
                        r#type: "submit",
                        disabled: name().trim().is_empty(),
                        "Simpan"
                    }
                }
            }
        }
    }
}

/// Form milestone / sub-milestone. `initial: None` = milestone baru.
#[component]
pub fn MilestoneForm(
    initial: Option<Milestone>,
    on_save: EventHandler<Milestone>,
    on_close: EventHandler<()>,
) -> Element {
    let editing = initial.is_some();
    let base = initial.clone();
    let init = initial.unwrap_or_default();

    let mut title = use_signal(|| init.title.clone());
    let mut description = use_signal(|| init.description.clone());
    let mut status = use_signal(|| {
        if init.status.trim().is_empty() {
            "Belum mulai".to_string()
        } else {
            init.status.clone()
        }
    });
    let mut target_date = use_signal(|| init.target_date.clone());
    let mut error = use_signal(|| None::<String>);

    let onsubmit = move |evt: FormEvent| {
        evt.prevent_default();
        let title_value = title().trim().to_string();
        if title_value.is_empty() {
            error.set(Some("Judul tahapan wajib diisi.".to_string()));
            return;
        }
        let target_value = target_date().trim().to_string();
        if !target_value.is_empty() && !valid_ymd(&target_value) {
            error.set(Some("Tanggal target harus berformat YYYY-MM-DD.".to_string()));
            return;
        }
        error.set(None);
        let mut m = base.clone().unwrap_or_default();
        m.title = title_value;
        m.description = description().trim().to_string();
        m.status = status();
        m.target_date = target_value;
        on_save.call(m);
    };

    let heading = if editing { "Edit Tahapan" } else { "Tahapan Baru" };

    rsx! {
        div {
            class: "modal-backdrop",
            onclick: move |_| on_close.call(()),
            form {
                class: "modal",
                onclick: move |evt| evt.stop_propagation(),
                onsubmit,
                div { class: "modal-header",
                    h2 { class: "modal-title", "{heading}" }
                    ModalCloseButton { on_close }
                }
                div { class: "modal-body",
                    label { class: "field",
                        span { class: "field-label", "Judul tahapan *" }
                        input {
                            class: "input",
                            r#type: "text",
                            value: "{title}",
                            placeholder: "Contoh: Riset pengguna",
                            oninput: move |evt| title.set(evt.value()),
                            onkeydown: move |evt| evt.stop_propagation(),
                        }
                    }
                    label { class: "field",
                        span { class: "field-label", "Deskripsi" }
                        textarea {
                            class: "textarea",
                            value: "{description}",
                            placeholder: "Keterangan singkat tahapan",
                            oninput: move |evt| description.set(evt.value()),
                            onkeydown: move |evt| evt.stop_propagation(),
                        }
                    }
                    div { class: "field-row",
                        label { class: "field",
                            span { class: "field-label", "Status" }
                            select {
                                class: "select",
                                value: "{status}",
                                oninput: move |evt| status.set(evt.value()),
                                onkeydown: move |evt| evt.stop_propagation(),
                                for s in MILESTONE_STATUSES {
                                    option { value: "{s}", selected: status() == s, "{s}" }
                                }
                            }
                        }
                        label { class: "field",
                            span { class: "field-label", "Tanggal target" }
                            input {
                                class: "input",
                                r#type: "date",
                                value: "{target_date}",
                                oninput: move |evt| target_date.set(evt.value()),
                                onkeydown: move |evt| evt.stop_propagation(),
                            }
                        }
                    }
                    {error().map(|msg| rsx! {
                        div { class: "field-error", role: "alert", "{msg}" }
                    })}
                }
                div { class: "modal-footer",
                    button {
                        class: "btn btn-secondary",
                        r#type: "button",
                        onclick: move |_| on_close.call(()),
                        "Batal"
                    }
                    button {
                        class: "btn btn-primary",
                        r#type: "submit",
                        disabled: title().trim().is_empty(),
                        "Simpan"
                    }
                }
            }
        }
    }
}

/// Form item checklist. `initial: None` = item baru.
#[component]
pub fn ChecklistForm(
    initial: Option<ChecklistItem>,
    on_save: EventHandler<ChecklistItem>,
    on_close: EventHandler<()>,
) -> Element {
    let editing = initial.is_some();
    let base = initial.clone();
    let init = initial.unwrap_or_default();

    let mut title = use_signal(|| init.title.clone());
    let mut notes = use_signal(|| init.notes.clone());
    let mut is_completed = use_signal(|| init.is_completed);
    let mut error = use_signal(|| None::<String>);

    let onsubmit = move |evt: FormEvent| {
        evt.prevent_default();
        let title_value = title().trim().to_string();
        if title_value.is_empty() {
            error.set(Some("Judul item wajib diisi.".to_string()));
            return;
        }
        error.set(None);
        let mut item = base.clone().unwrap_or_default();
        item.title = title_value;
        item.notes = notes().trim().to_string();
        item.is_completed = is_completed();
        on_save.call(item);
    };

    let heading = if editing { "Edit Item Checklist" } else { "Item Checklist Baru" };

    rsx! {
        div {
            class: "modal-backdrop",
            onclick: move |_| on_close.call(()),
            form {
                class: "modal",
                onclick: move |evt| evt.stop_propagation(),
                onsubmit,
                div { class: "modal-header",
                    h2 { class: "modal-title", "{heading}" }
                    ModalCloseButton { on_close }
                }
                div { class: "modal-body",
                    label { class: "field",
                        span { class: "field-label", "Judul item *" }
                        input {
                            class: "input",
                            r#type: "text",
                            value: "{title}",
                            placeholder: "Contoh: Survey 50 calon pengguna",
                            oninput: move |evt| title.set(evt.value()),
                            onkeydown: move |evt| evt.stop_propagation(),
                        }
                    }
                    label { class: "field",
                        span { class: "field-label", "Catatan" }
                        textarea {
                            class: "textarea",
                            value: "{notes}",
                            placeholder: "Catatan tambahan",
                            oninput: move |evt| notes.set(evt.value()),
                            onkeydown: move |evt| evt.stop_propagation(),
                        }
                    }
                    label { class: "checkbox-row",
                        input {
                            r#type: "checkbox",
                            checked: is_completed(),
                            onchange: move |evt| is_completed.set(evt.checked()),
                            onkeydown: move |evt| evt.stop_propagation(),
                        }
                        "Tandai selesai"
                    }
                    {error().map(|msg| rsx! {
                        div { class: "field-error", role: "alert", "{msg}" }
                    })}
                }
                div { class: "modal-footer",
                    button {
                        class: "btn btn-secondary",
                        r#type: "button",
                        onclick: move |_| on_close.call(()),
                        "Batal"
                    }
                    button {
                        class: "btn btn-primary",
                        r#type: "submit",
                        disabled: title().trim().is_empty(),
                        "Simpan"
                    }
                }
            }
        }
    }
}

/// Dialog konfirmasi hapus (pengganti `confirm()` bawaan).
#[component]
pub fn ConfirmDialog(
    title: String,
    message: String,
    confirm_label: String,
    on_confirm: EventHandler<()>,
    on_cancel: EventHandler<()>,
) -> Element {
    rsx! {
        div {
            class: "modal-backdrop",
            onclick: move |_| on_cancel.call(()),
            div {
                class: "modal modal-sm",
                role: "dialog",
                "aria-modal": "true",
                onclick: move |evt| evt.stop_propagation(),
                div { class: "modal-header",
                    h2 { class: "modal-title", "{title}" }
                    ModalCloseButton { on_close: on_cancel }
                }
                div { class: "modal-body",
                    p { class: "modal-message", "{message}" }
                }
                div { class: "modal-footer",
                    button {
                        class: "btn btn-secondary",
                        r#type: "button",
                        onclick: move |_| on_cancel.call(()),
                        "Batal"
                    }
                    button {
                        class: "btn btn-danger",
                        r#type: "button",
                        onclick: move |_| on_confirm.call(()),
                        "{confirm_label}"
                    }
                }
            }
        }
    }
}
