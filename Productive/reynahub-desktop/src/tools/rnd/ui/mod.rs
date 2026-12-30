pub mod dashboard;
pub mod detail;
pub mod forms;
pub mod timeline_view;

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use dioxus::prelude::*;

use crate::core::http::http_client;
use crate::tools::rnd::api;
use crate::tools::rnd::model::Project;
use crate::tools::rnd::state::{
    project_add, project_update_fields, AutoSaveState, SaveQueue, SaveStatus, MAX_SAVE_RETRIES,
    SAVE_DEBOUNCE_MS, SAVE_RETRY_DELAY_MS, SAVED_VISIBLE_MS,
};
use dashboard::Dashboard;
use detail::Detail;
use forms::ProjectForm;

#[derive(Clone, Debug, PartialEq)]
pub enum LoadStatus {
    Loading,
    Ready,
    Failed(String),
}

/// Kirim batch dirty satu per satu sampai antrean bersih atau retry habis (3× jeda 2,5 dtk).
async fn perform_save_cycle(
    projects: Signal<Vec<Project>>,
    mut save_queue: Signal<SaveQueue>,
    mut save_state: Signal<AutoSaveState>,
) -> Result<(), String> {
    let client = match http_client() {
        Ok(client) => client,
        Err(message) => {
            save_state.write().record_fatal_failure(message.clone());
            return Err(message);
        }
    };
    loop {
        let batch = {
            let list = projects.peek().clone();
            let mut queue = save_queue.write();
            queue.take_batch(&list)
        };
        let Some(batch) = batch else {
            // Id dirty yang belum ada di daftar proyek tidak dikirim dan tidak boleh memicu retry/spin.
            save_state.write().stop_saving();
            return Ok(());
        };
        save_state.write().begin_save();
        match api::sync(&client, &batch.rows, &batch.deletes).await {
            Ok(()) => {
                save_state.write().mark_saved();
                if !save_queue.peek().is_dirty() {
                    return Ok(());
                }
                // Perubahan baru selama menyimpan: kirim batch berikutnya.
            }
            Err(message) => {
                save_queue.write().requeue_failed(batch);
                if !save_state.write().record_failure(message.clone()) {
                    return Err(message);
                }
                tokio::time::sleep(Duration::from_millis(SAVE_RETRY_DELAY_MS)).await;
            }
        }
    }
}

/// Mulai satu siklus simpan (single-flight). Menghilangkan status "Tersimpan" setelah 3 detik.
fn start_save_cycle(
    projects: Signal<Vec<Project>>,
    save_queue: Signal<SaveQueue>,
    save_state: Signal<AutoSaveState>,
    mut save_inflight: Signal<bool>,
    saved_token: Rc<Cell<u64>>,
) {
    if *save_inflight.peek() {
        return;
    }
    save_inflight.set(true);
    spawn(async move {
        let result = perform_save_cycle(projects, save_queue, save_state).await;
        save_inflight.set(false);
        if result.is_ok() && !save_queue.peek().is_dirty() {
            let token = saved_token.get().wrapping_add(1);
            saved_token.set(token);
            let mut state_for_timer = save_state;
            spawn(async move {
                tokio::time::sleep(Duration::from_millis(SAVED_VISIBLE_MS)).await;
                if saved_token.get() == token {
                    state_for_timer.write().clear_saved();
                }
            });
        }
    });
}

#[component]
pub fn Rnd() -> Element {
    let mut projects = use_signal(Vec::<Project>::new);
    let mut load_status = use_signal(|| LoadStatus::Loading);
    let mut save_queue = use_signal(SaveQueue::new);
    let mut save_state = use_signal(AutoSaveState::new);
    let save_inflight = use_signal(|| false);
    let mut reload = use_signal(|| 0u32);
    let mut form_open = use_signal(|| false);
    let mut editing_project = use_signal(|| None::<Project>);
    let mut selected = use_signal(|| None::<String>);
    let debounce_gen = use_hook(|| Rc::new(Cell::new(0u64)));
    let saved_token = use_hook(|| Rc::new(Cell::new(0u64)));

    use_effect(move || {
        let _ = reload();
        load_status.set(LoadStatus::Loading);
        spawn(async move {
            let client = match http_client() {
                Ok(client) => client,
                Err(err) => {
                    load_status.set(LoadStatus::Failed(err));
                    return;
                }
            };
            match api::load_projects(&client).await {
                Ok(list) => {
                    projects.set(list);
                    load_status.set(LoadStatus::Ready);
                }
                Err(err) => load_status.set(LoadStatus::Failed(err)),
            }
        });
    });

    // Auto-save: debounce 400 ms setelah ada dirty, lalu kirim hanya baris dirty.
    let debounce_effect = debounce_gen.clone();
    let saved_effect = saved_token.clone();
    use_effect(move || {
        let dirty = save_queue().is_dirty();
        let status = save_state().status().clone();
        let inflight = save_inflight();
        let list = projects();
        if !dirty || inflight || matches!(status, SaveStatus::Error(_)) {
            return;
        }
        if !save_queue.peek().has_sendable(&list) {
            return;
        }
        let gen = debounce_effect.get().wrapping_add(1);
        debounce_effect.set(gen);
        let gen_rc = debounce_effect.clone();
        let saved = saved_effect.clone();
        spawn(async move {
            tokio::time::sleep(Duration::from_millis(SAVE_DEBOUNCE_MS)).await;
            if gen_rc.get() != gen || *save_inflight.peek() {
                return;
            }
            start_save_cycle(projects, save_queue, save_state, save_inflight, saved);
        });
    });

    let body: Element = if let Some(id) = selected() {
        rsx! {
            Detail {
                project_id: id,
                projects,
                save_queue,
                on_back: move |_| selected.set(None),
                on_edit_project: move |p: Project| {
                    editing_project.set(Some(p));
                    form_open.set(true);
                },
                on_deleted: move |_| selected.set(None),
            }
        }
    } else {
        rsx! {
            Dashboard {
                projects: projects(),
                status: load_status(),
                on_open_project: move |id: String| selected.set(Some(id)),
                on_new_project: move |_| {
                    if !matches!(load_status(), LoadStatus::Ready) {
                        return;
                    }
                    editing_project.set(None);
                    form_open.set(true);
                },
                on_retry: move |_| reload.set(reload() + 1),
            }
        }
    };

    let project_form_el: Option<Element> = if form_open() {
        let editing = editing_project();
        let form_key = editing
            .as_ref()
            .map(|p| p.id.clone())
            .unwrap_or_else(|| "new".to_string());
        Some(rsx! {
            ProjectForm {
                key: "{form_key}",
                project: editing,
                on_close: move |_| {
                    editing_project.set(None);
                    form_open.set(false);
                },
                on_save: move |fields: Project| {
                    if !form_open() {
                        return;
                    }
                    let editing_id = editing_project().map(|p| p.id);
                    {
                        let mut list = projects.write();
                        let mut queue = save_queue.write();
                        match editing_id {
                            Some(id) => {
                                project_update_fields(&mut list, &mut queue, &id, fields);
                            }
                            None => {
                                project_add(&mut list, &mut queue, fields);
                            }
                        }
                    }
                    editing_project.set(None);
                    form_open.set(false);
                },
            }
        })
    } else {
        None
    };

    let now_state = save_state();
    let save_dirty = save_queue().is_dirty();
    let (save_label, save_class, save_title, show_save_retry): (Option<String>, &str, String, bool) =
        match now_state.status() {
            SaveStatus::Saving => (
                Some("Menyimpan…".to_string()),
                "save-status saving",
                String::new(),
                false,
            ),
            SaveStatus::Saved if save_dirty => (
                Some("Perubahan belum tersimpan".to_string()),
                "save-status",
                String::new(),
                false,
            ),
            SaveStatus::Saved => (
                Some("Tersimpan".to_string()),
                "save-status saved",
                String::new(),
                false,
            ),
            SaveStatus::Error(message) if now_state.is_retrying() => (
                Some(format!(
                    "Gagal simpan, mencoba lagi ({}/{})",
                    now_state.failures(),
                    MAX_SAVE_RETRIES
                )),
                "save-status error",
                message.clone(),
                false,
            ),
            SaveStatus::Error(message) => (
                Some("Gagal simpan".to_string()),
                "save-status error",
                message.clone(),
                true,
            ),
            SaveStatus::Idle => (
                save_dirty.then(|| "Perubahan belum tersimpan".to_string()),
                "save-status",
                String::new(),
                false,
            ),
        };

    rsx! {
        div { class: "rnd-tool",
            div { class: "rnd-statusbar",
                span { class: "m-note",
                    "Perubahan disimpan otomatis ke bridge GAS. Guard tutup jendela bawaan standalone tidak dipakai di dalam hub; status simpan tampil di sini."
                }
                if let Some(label) = save_label {
                    span { class: "{save_class}", title: "{save_title}", "{label}" }
                }
                if show_save_retry {
                    button {
                        class: "btn btn-secondary btn-sm",
                        r#type: "button",
                        onclick: move |_| {
                            save_state.write().request_retry();
                        },
                        "Coba lagi"
                    }
                }
            }
            div { class: "rnd-body", {body} }
            {project_form_el}
        }
    }
}
