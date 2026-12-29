pub mod dashboard;
pub mod detail;
pub mod forms;
pub mod timeline_view;

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use dioxus::desktop::tao::event::Event;
use dioxus::desktop::use_asset_handler;
use dioxus::desktop::use_window;
use dioxus::desktop::use_wry_event_handler;
use dioxus::desktop::wry::http::Response;
use dioxus::desktop::{DesktopContext, WindowCloseBehaviour, WindowEvent};
use dioxus::prelude::*;

use crate::model::Project;
use crate::state::{
    project_add, project_update_fields, AutoSaveState, CloseChoice, CloseGuard, CloseOutcome,
    SaveQueue, SaveStatus, MAX_SAVE_RETRIES, SAVE_DEBOUNCE_MS, SAVE_RETRY_DELAY_MS, SAVED_VISIBLE_MS,
};
use dashboard::Dashboard;
use detail::Detail;
use forms::ProjectForm;

const MAIN_CSS: &str = include_str!("../../assets/main.css");
const INTER_FONT: &[u8] = include_bytes!("../../assets/fonts/inter-var.woff2");

#[derive(Clone, Debug, PartialEq)]
pub enum LoadStatus {
    Loading,
    Ready,
    Failed(String),
}

fn flip_theme(mut theme: Signal<String>) {
    let next = if theme() == "dark" { "light" } else { "dark" };
    theme.set(next.to_string());
}

/// Aset CSS & font disajikan dari biner agar `cargo run`/`cargo build` bekerja tanpa `dx`.
fn serve_assets(request: dioxus::desktop::AssetRequest, responder: dioxus::desktop::RequestAsyncResponder) {
    let response = match request.uri().path() {
        "/assets/main.css" => Response::builder()
            .header("Content-Type", "text/css; charset=utf-8")
            .header("Access-Control-Allow-Origin", "*")
            .body(MAIN_CSS.as_bytes().to_vec()),
        "/assets/fonts/inter-var.woff2" => Response::builder()
            .header("Content-Type", "font/woff2")
            .header("Access-Control-Allow-Origin", "*")
            .body(INTER_FONT.to_vec()),
        _ => Response::builder()
            .status(404)
            .body(b"Tidak ditemukan".to_vec()),
    };
    match response {
        Ok(res) => responder.respond(res),
        Err(err) => warn!("Gagal membuat respons aset: {err}"),
    }
}

fn close_window(desktop: &DesktopContext) {
    desktop.set_close_behavior(WindowCloseBehaviour::WindowCloses);
    desktop.close();
}

/// Kirim batch dirty satu per satu sampai antrean bersih atau retry habis (3× jeda 2,5 dtk).
async fn perform_save_cycle(
    projects: Signal<Vec<Project>>,
    mut save_queue: Signal<SaveQueue>,
    mut save_state: Signal<AutoSaveState>,
) -> Result<(), String> {
    let client = match crate::api::http_client() {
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
        match crate::api::sync(&client, &batch.rows, &batch.deletes).await {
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

/// Mulai satu siklus simpan (single-flight). Menangani hasil untuk guard tutup jendela dan
/// menghilangkan status "Tersimpan" setelah 3 detik.
fn start_save_cycle(
    desktop: DesktopContext,
    projects: Signal<Vec<Project>>,
    save_queue: Signal<SaveQueue>,
    save_state: Signal<AutoSaveState>,
    mut save_inflight: Signal<bool>,
    mut close_guard: Signal<CloseGuard>,
    saved_token: Rc<Cell<u64>>,
) {
    if *save_inflight.peek() {
        return;
    }
    save_inflight.set(true);
    spawn(async move {
        let result = perform_save_cycle(projects, save_queue, save_state).await;
        save_inflight.set(false);
        match result {
            Ok(()) => {
                if matches!(*close_guard.peek(), CloseGuard::Saving) {
                    let outcome = if save_queue.peek().is_dirty() {
                        let message = "Masih ada perubahan yang belum terkirim.".to_string();
                        close_guard.write().finish_save(Err(message))
                    } else {
                        close_guard.write().finish_save(Ok(()))
                    };
                    if matches!(outcome, CloseOutcome::CloseNow) {
                        close_window(&desktop);
                        return;
                    }
                    return;
                }
                if !save_queue.peek().is_dirty() {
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
            }
            Err(message) => {
                if matches!(*close_guard.peek(), CloseGuard::Saving) {
                    close_guard.write().finish_save(Err(message));
                }
            }
        }
    });
}

#[component]
pub fn App() -> Element {
    use_asset_handler("assets", serve_assets);
    let desktop = use_window();

    let mut projects = use_signal(Vec::<Project>::new);
    let mut load_status = use_signal(|| LoadStatus::Loading);
    let mut save_queue = use_signal(SaveQueue::new);
    let mut save_state = use_signal(AutoSaveState::new);
    let save_inflight = use_signal(|| false);
    let mut close_guard = use_signal(CloseGuard::new);
    let mut close_attempt = use_signal(|| 0u32);
    let mut reload = use_signal(|| 0u32);
    let theme = use_signal(|| "light".to_string());
    let mut form_open = use_signal(|| false);
    let mut editing_project = use_signal(|| None::<Project>);
    let mut selected = use_signal(|| None::<String>);
    let debounce_gen = use_hook(|| Rc::new(Cell::new(0u64)));
    let saved_token = use_hook(|| Rc::new(Cell::new(0u64)));

    // Dioxus 0.7 tidak punya API "prevent close"; perilaku WindowHides menahan jendela
    // (tidak dihancurkan) saat CloseRequested, lalu efek di bawah menampilkannya lagi.
    let desktop_init = desktop.clone();
    use_hook(move || desktop_init.set_close_behavior(WindowCloseBehaviour::WindowHides));

    let desktop_close_event = desktop.clone();
    use_wry_event_handler({
        move |event, _| {
            if let Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } = event
            {
                let unsaved = {
                    let state = save_state.peek();
                    let queue = save_queue.peek();
                    state.has_unsaved(&queue)
                };
                if unsaved {
                    let mut guard = close_guard.write();
                    if matches!(*guard, CloseGuard::Idle) {
                        *guard = CloseGuard::Confirm;
                    }
                    drop(guard);
                    let next = *close_attempt.peek() + 1;
                    close_attempt.set(next);
                } else {
                    desktop_close_event.set_close_behavior(WindowCloseBehaviour::WindowCloses);
                }
            }
        }
    });

    // Bila close ter-intercept, Dioxus menyembunyikan jendela; tampilkan lagi dengan dialog.
    use_effect({
        let desktop = desktop.clone();
        move || {
            let _attempt = close_attempt();
            if close_guard().is_active() && !desktop.window.is_visible() {
                desktop.window.set_visible(true);
                desktop.window.set_focus();
            }
        }
    });

    use_effect(move || {
        let _ = reload();
        load_status.set(LoadStatus::Loading);
        spawn(async move {
            let client = match crate::api::http_client() {
                Ok(client) => client,
                Err(err) => {
                    load_status.set(LoadStatus::Failed(err));
                    return;
                }
            };
            match crate::api::load_projects(&client).await {
                Ok(list) => {
                    projects.set(list);
                    load_status.set(LoadStatus::Ready);
                }
                Err(err) => load_status.set(LoadStatus::Failed(err)),
            }
        });
    });

    use_effect(move || {
        let _ = document::eval("document.getElementById('app-root')?.focus();");
    });

    // Auto-save: debounce 400 ms setelah ada dirty, lalu kirim hanya baris dirty.
    let debounce_effect = debounce_gen.clone();
    let saved_effect = saved_token.clone();
    let desktop_effect = desktop.clone();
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
        let desktop = desktop_effect.clone();
        let saved = saved_effect.clone();
        spawn(async move {
            tokio::time::sleep(Duration::from_millis(SAVE_DEBOUNCE_MS)).await;
            if gen_rc.get() != gen || *save_inflight.peek() {
                return;
            }
            start_save_cycle(
                desktop,
                projects,
                save_queue,
                save_state,
                save_inflight,
                close_guard,
                saved,
            );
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

    let dialog_guard = close_guard();
    let on_close_cancel = move |_| {
        close_guard.write().choose(CloseChoice::Cancel);
    };
    let on_close_stay = move |_| {
        close_guard.write().stay_after_failure();
    };
    let on_close_cancel_saving = move |_| {
        close_guard.write().cancel_saving();
    };
    let on_close_discard = {
        let desktop = desktop.clone();
        let debounce_gen = debounce_gen.clone();
        move |_| {
            let mut guard = close_guard.write();
            match *guard {
                CloseGuard::Failed(_) => {
                    guard.discard_after_failure();
                }
                _ => {
                    guard.choose(CloseChoice::DiscardChanges);
                }
            }
            drop(guard);
            debounce_gen.set(debounce_gen.get().wrapping_add(1));
            save_queue.write().discard_all();
            save_state.write().discard();
            close_window(&desktop);
        }
    };
    let on_close_save = {
        let desktop = desktop.clone();
        let debounce_gen = debounce_gen.clone();
        let saved_token = saved_token.clone();
        move |_| {
            let outcome = close_guard.write().choose(CloseChoice::SaveAndExit);
            if matches!(outcome, CloseOutcome::StartSave) {
                debounce_gen.set(debounce_gen.get().wrapping_add(1));
                if !*save_inflight.peek() {
                    save_state.write().request_retry();
                }
                start_save_cycle(
                    desktop.clone(),
                    projects,
                    save_queue,
                    save_state,
                    save_inflight,
                    close_guard,
                    saved_token.clone(),
                );
            }
        }
    };

    rsx! {
        document::Link { rel: "stylesheet", href: "/assets/main.css" }
        div {
            id: "app-root",
            class: "app-root",
            "data-theme": "{theme}",
            tabindex: "0",
            onkeydown: move |evt: KeyboardEvent| {
                if let Key::Character(c) = evt.key() {
                    let mods = evt.modifiers();
                    if c.eq_ignore_ascii_case("d") && !mods.ctrl() && !mods.alt() && !mods.meta() {
                        flip_theme(theme);
                    }
                }
            },
            header { class: "topbar",
                div { class: "brand",
                    span { class: "brand-mark" }
                    "RND Roadmap"
                }
                div { class: "topbar-actions",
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
                    button {
                        class: "btn btn-secondary btn-sm",
                        r#type: "button",
                        title: "Ganti tema (tombol d)",
                        onclick: move |_| flip_theme(theme),
                        if theme() == "dark" { "Tema terang" } else { "Tema gelap" }
                    }
                }
            }
            main { class: "app-main", {body} }
            {project_form_el}
            if !matches!(dialog_guard, CloseGuard::Idle) {
                CloseGuardDialog {
                    guard: dialog_guard,
                    on_cancel: on_close_cancel,
                    on_discard: on_close_discard,
                    on_save: on_close_save,
                    on_stay: on_close_stay,
                    on_cancel_saving: on_close_cancel_saving,
                }
            }
        }
    }
}

#[component]
fn CloseGuardDialog(
    guard: CloseGuard,
    on_cancel: EventHandler<()>,
    on_discard: EventHandler<()>,
    on_save: EventHandler<()>,
    on_stay: EventHandler<()>,
    on_cancel_saving: EventHandler<()>,
) -> Element {
    match guard {
        CloseGuard::Idle => rsx! {},
        CloseGuard::Confirm => rsx! {
            div {
                class: "modal-backdrop",
                role: "dialog",
                "aria-modal": "true",
                onclick: move |_| on_cancel.call(()),
                div {
                    class: "modal modal-sm",
                    onclick: move |evt| evt.stop_propagation(),
                    div { class: "modal-header",
                        h2 { class: "modal-title", "Perubahan belum tersimpan" }
                    }
                    div { class: "modal-body",
                        p { class: "modal-message",
                            "Ada perubahan yang belum tersimpan. Simpan perubahan sebelum keluar?"
                        }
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
                            onclick: move |_| on_discard.call(()),
                            "Buang Perubahan"
                        }
                        button {
                            class: "btn btn-primary",
                            r#type: "button",
                            onclick: move |_| on_save.call(()),
                            "Simpan & Keluar"
                        }
                    }
                }
            }
        },
        CloseGuard::Saving => rsx! {
            div {
                class: "modal-backdrop",
                role: "dialog",
                "aria-modal": "true",
                div {
                    class: "modal modal-sm",
                    div { class: "modal-header",
                        h2 { class: "modal-title", "Menyimpan perubahan" }
                    }
                    div { class: "modal-body",
                        div { class: "modal-saving-row",
                            div { class: "spinner" }
                            p { class: "modal-message", "Menunggu perubahan tersimpan sebelum keluar..." }
                        }
                    }
                    div { class: "modal-footer",
                        button {
                            class: "btn btn-secondary",
                            r#type: "button",
                            onclick: move |_| on_cancel_saving.call(()),
                            "Batal / Tetap di aplikasi"
                        }
                    }
                }
            }
        },
        CloseGuard::Failed(message) => rsx! {
            div {
                class: "modal-backdrop",
                role: "dialog",
                "aria-modal": "true",
                div {
                    class: "modal modal-sm",
                    div { class: "modal-header",
                        h2 { class: "modal-title", "Gagal menyimpan perubahan" }
                    }
                    div { class: "modal-body",
                        p { class: "modal-message", "Perubahan belum tersimpan: {message}" }
                        p { class: "modal-message",
                            "Tetap di aplikasi untuk mencoba lagi, atau buang perubahan secara eksplisit dan keluar."
                        }
                    }
                    div { class: "modal-footer",
                        button {
                            class: "btn btn-secondary",
                            r#type: "button",
                            onclick: move |_| on_stay.call(()),
                            "Tetap di aplikasi"
                        }
                        button {
                            class: "btn btn-danger",
                            r#type: "button",
                            onclick: move |_| on_discard.call(()),
                            "Buang Perubahan & Keluar"
                        }
                    }
                }
            }
        },
    }
}
