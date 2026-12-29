pub mod dashboard;
pub mod detail;
pub mod forms;
pub mod timeline_view;

use dioxus::desktop::use_asset_handler;
use dioxus::desktop::wry::http::Response;
use dioxus::prelude::*;

use crate::model::Project;
use crate::state::{project_add, project_update_fields, SaveQueue};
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

#[component]
pub fn App() -> Element {
    use_asset_handler("assets", serve_assets);

    let mut projects = use_signal(Vec::<Project>::new);
    let mut load_status = use_signal(|| LoadStatus::Loading);
    let mut save_queue = use_signal(SaveQueue::new);
    let mut reload = use_signal(|| 0u32);
    let theme = use_signal(|| "light".to_string());
    let mut form_open = use_signal(|| false);
    let mut editing_project = use_signal(|| None::<Project>);
    let mut selected = use_signal(|| None::<String>);

    use_effect(move || {
        let _ = reload();
        load_status.set(LoadStatus::Loading);
        spawn(async move {
            let client = reqwest::Client::new();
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
                    if save_queue().is_dirty() {
                        span { class: "save-status", "Perubahan belum tersimpan" }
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
        }
    }
}
