use dioxus::desktop::use_asset_handler;
use dioxus::desktop::wry::http::Response;
use dioxus::prelude::*;

use crate::tools::{self, filter_tools, tools_in_group, Group, ToolId};

const MAIN_CSS: &str = include_str!("../../assets/main.css");
const INTER_FONT: &[u8] = include_bytes!("../../assets/fonts/inter-var.woff2");

fn flip_theme(mut theme: Signal<String>) {
    let next = if theme() == "dark" { "light" } else { "dark" };
    theme.set(next.to_string());
}

/// Aset CSS & font disajikan dari biner agar `cargo run`/`cargo build` bekerja tanpa `dx`.
fn serve_assets(
    request: dioxus::desktop::AssetRequest,
    responder: dioxus::desktop::RequestAsyncResponder,
) {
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
    let theme = use_signal(|| "light".to_string());
    let mut selected = use_signal(|| None::<ToolId>);
    let mut query = use_signal(String::new);

    use_effect(move || {
        let _ = document::eval("document.getElementById('app-root')?.focus();");
    });

    let filtered = filter_tools(&query());
    let active_tool = selected();
    let empty_search = filtered.is_empty();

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
                    "ReynaHub"
                }
                div { class: "topbar-actions",
                    span { class: "topbar-note", "Desktop" }
                    button {
                        class: "btn btn-secondary btn-sm",
                        r#type: "button",
                        title: "Ganti tema (tombol d)",
                        onclick: move |_| flip_theme(theme),
                        if theme() == "dark" { "Tema terang" } else { "Tema gelap" }
                    }
                }
            }
            div { class: "shell",
                aside { class: "sidebar",
                    button {
                        class: if active_tool.is_none() { "side-home active" } else { "side-home" },
                        r#type: "button",
                        onclick: move |_| selected.set(None),
                        "Beranda"
                    }
                    for group in Group::ALL {
                        div { key: "{group.key()}", class: "side-group",
                            div { class: "side-group-title", "{group.label()}" }
                            for tool in tools_in_group(group) {
                                button {
                                    key: "{tool.id:?}",
                                    class: if active_tool == Some(tool.id) { "side-link active" } else { "side-link" },
                                    r#type: "button",
                                    onclick: move |_| selected.set(Some(tool.id)),
                                    span { class: "side-dot" }
                                    span { "{tool.title}" }
                                }
                            }
                        }
                    }
                    div { class: "side-foot", "15 tool · 4 grup" }
                }
                main { class: "shell-main",
                    if let Some(tool) = active_tool {
                        div { class: "tool-view",
                            div { class: "tool-header",
                                button {
                                    class: "btn btn-ghost btn-sm tool-back",
                                    r#type: "button",
                                    onclick: move |_| selected.set(None),
                                    "Kembali ke Beranda"
                                }
                                div { class: "tool-title-row",
                                    h1 { class: "tool-title", "{tool.title()}" }
                                    span { class: "badge badge-info", "{tool.info().group.label()}" }
                                    if !tool.is_implemented() {
                                        span { class: "badge badge-neutral", "Belum tersedia" }
                                    }
                                }
                                p { class: "tool-desc", "{tool.desc()}" }
                            }
                            {tools::render(tool)}
                        }
                    } else {
                        div { class: "home",
                            div { class: "home-head",
                                div {
                                    h1 { class: "dashboard-title", "Semua Tool" }
                                    p { class: "dashboard-subtitle",
                                        "Pilih salah satu dari 15 tool ReynaHub. Ketik di kolom pencarian untuk menyaring."
                                    }
                                }
                                input {
                                    class: "input search-input home-search",
                                    r#type: "text",
                                    value: "{query}",
                                    placeholder: "Cari tool, misalnya: meta, resi, faktur...",
                                    oninput: move |evt| query.set(evt.value()),
                                    onkeydown: move |evt| evt.stop_propagation(),
                                }
                            }
                            if empty_search {
                                div { class: "state-panel", "Tidak ada tool yang cocok dengan pencarian." }
                            } else {
                                div { class: "tool-grid",
                                    for tool in filtered {
                                        button {
                                            key: "{tool.id:?}",
                                            class: "tool-card",
                                            r#type: "button",
                                            onclick: move |_| selected.set(Some(tool.id)),
                                            div { class: "tool-card-top",
                                                span { class: "badge badge-info", "{tool.group.label()}" }
                                                span {
                                                    class: if tool.id.is_implemented() { "tool-card-status ready" } else { "tool-card-status" },
                                                    if tool.id.is_implemented() { "Tersedia" } else { "Gelombang berikutnya" }
                                                }
                                            }
                                            h3 { class: "tool-card-title", "{tool.title}" }
                                            p { class: "tool-card-desc", "{tool.desc}" }
                                            div { class: "tool-card-action", "Buka Modul" }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
