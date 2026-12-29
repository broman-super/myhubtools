pub mod dashboard;

use dioxus::desktop::use_asset_handler;
use dioxus::desktop::wry::http::Response;
use dioxus::prelude::*;

use crate::model::Project;
use crate::state::SaveQueue;
use dashboard::{Dashboard, ProjectForm};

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
        let project = projects().into_iter().find(|p| p.id == id);
        rsx! {
            div { class: "card", style: "padding: 20px;",
                button {
                    class: "btn btn-secondary btn-sm",
                    r#type: "button",
                    onclick: move |_| selected.set(None),
                    "Kembali"
                }
                if let Some(project) = project {
                    h1 { class: "dashboard-title", style: "margin-top: 14px;", "{project.name}" }
                    p { class: "dashboard-subtitle", "Detail proyek akan tersedia pada tahap berikutnya." }
                } else {
                    p { class: "dashboard-subtitle", style: "margin-top: 14px;", "Proyek tidak ditemukan." }
                }
            }
        }
    } else {
        rsx! {
            Dashboard {
                projects: projects(),
                status: load_status(),
                on_open_project: move |id: String| selected.set(Some(id)),
                on_new_project: move |_| form_open.set(true),
                on_retry: move |_| reload.set(reload() + 1),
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
            if form_open() {
                ProjectForm {
                    project: Option::<Project>::None,
                    on_close: move |_| form_open.set(false),
                    on_save: move |project: Project| {
                        let id = project.id.clone();
                        {
                            let mut list = projects.write();
                            if let Some(existing) = list.iter_mut().find(|p| p.id == id) {
                                *existing = project;
                            } else {
                                list.push(project);
                            }
                        }
                        save_queue.write().mark_dirty(&id);
                        form_open.set(false);
                    },
                }
            }
        }
    }
}
