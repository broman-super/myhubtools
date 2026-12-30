use dioxus::desktop::use_asset_handler;
use dioxus::desktop::wry::http::Response;
use dioxus::prelude::*;

use crate::tools::{self, filter_tools, tools_in_group, Group, ToolId};

const MAIN_CSS: &str = include_str!("../../assets/main.css");
const INTER_FONT: &[u8] = include_bytes!("../../assets/fonts/inter-var.woff2");

/// Skrip bersama untuk menskalakan preview dokumen (A4 / label) agar muat lebar kartu.
const PREVIEW_FIT_JS: &str = r#"
(function () {
  function fitPreview(frame) {
    var doc;
    try { doc = frame.contentDocument; } catch (e) { return; }
    if (!doc || !doc.documentElement || !doc.body) return;
    var wrap = frame.parentElement;
    if (!wrap || !wrap.classList.contains('doc-preview-wrap')) return;
    var avail = wrap.clientWidth;
    if (!avail) return;
    if (!doc.getElementById('__reynahub_preview_hide')) {
      var st = doc.createElement('style');
      st.id = '__reynahub_preview_hide';
      st.textContent = '.print-actions,.print-hint{display:none !important}';
      doc.head.appendChild(st);
    }
    var page = doc.querySelector('.document-page');
    var pages = doc.querySelector('.pages');
    var natural;
    if (page) natural = (page.offsetWidth || 794) + 40;
    else if (pages) natural = (pages.offsetWidth || 378) + 16;
    else natural = 794;
    frame.style.width = natural + 'px';
    frame.style.height = '10px';
    var height = Math.max(doc.documentElement.scrollHeight, doc.body.scrollHeight);
    frame.style.height = height + 'px';
    var scale = Math.min(1, avail / natural);
    frame.style.transform = 'translateX(-50%) scale(' + scale + ')';
    wrap.style.height = Math.ceil(height * scale) + 'px';
  }
  function fitAll() {
    var nodes = document.querySelectorAll('iframe.doc-preview');
    for (var i = 0; i < nodes.length; i++) fitPreview(nodes[i]);
  }
  window.reynahubFitPreview = fitAll;
  if (!window.__reynahubPreviewBound) {
    window.__reynahubPreviewBound = true;
    document.addEventListener('load', function (e) {
      var t = e.target;
      if (t && t.tagName === 'IFRAME' && t.classList && t.classList.contains('doc-preview')) {
        fitPreview(t);
        setTimeout(function () { fitPreview(t); }, 80);
      }
    }, true);
    window.addEventListener('resize', fitAll);
  }
})();
"#;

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
        let _ = document::eval(
            "document.getElementById('app-root')?.focus({ preventScroll: true });",
        );
        let _ = document::eval(PREVIEW_FIT_JS);
    });

    // Setiap pindah tool/beranda, konten mulai dari atas (bukan sisa scroll tool sebelumnya).
    use_effect(move || {
        let _ = selected();
        let _ = document::eval(
            "requestAnimationFrame(function () { var m = document.querySelector('.shell-main'); if (m) m.scrollTop = 0; });",
        );
    });

    let filtered = filter_tools(&query());
    let active_tool = selected();
    let empty_search = filtered.is_empty();

    rsx! {
        document::Title { "ReynaHub" }
        document::Link { rel: "stylesheet", href: "/assets/main.css" }
        document::Link {
            rel: "icon",
            href: "data:image/svg+xml,<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 16 16'><rect width='16' height='16' rx='3' fill='%230069a8'/></svg>"
        }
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
                    button {
                        class: "btn btn-secondary btn-sm",
                        r#type: "button",
                        title: "Ganti tema (tombol D)",
                        "aria-label": if theme() == "dark" { "Ganti ke tema terang" } else { "Ganti ke tema gelap" },
                        onclick: move |_| flip_theme(theme),
                        if theme() == "dark" { "Tema terang" } else { "Tema gelap" }
                    }
                }
            }
            div { class: "shell",
                aside { class: "sidebar", "aria-label": "Navigasi tool",
                    button {
                        class: if active_tool.is_none() { "side-home active" } else { "side-home" },
                        r#type: "button",
                        "aria-current": if active_tool.is_none() { "page" } else { "false" },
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
                                    "aria-current": if active_tool == Some(tool.id) { "page" } else { "false" },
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
                                        "Pilih tool untuk mulai bekerja, atau cari berdasarkan nama."
                                    }
                                }
                                input {
                                    class: "input search-input home-search",
                                    r#type: "text",
                                    value: "{query}",
                                    placeholder: "Cari tool...",
                                    "aria-label": "Cari tool",
                                    oninput: move |evt| query.set(evt.value()),
                                    onkeydown: move |evt| evt.stop_propagation(),
                                }
                            }
                            if empty_search {
                                div { class: "state-panel",
                                    p { class: "state-title", "Tidak ada tool yang cocok" }
                                    p { "Tidak ada hasil untuk \"{query}\". Coba kata kunci lain." }
                                    button {
                                        class: "btn btn-secondary",
                                        r#type: "button",
                                        onclick: move |_| query.set(String::new()),
                                        "Hapus pencarian"
                                    }
                                }
                            } else {
                                div { class: "tool-grid",
                                    for tool in filtered {
                                        button {
                                            key: "{tool.id:?}",
                                            class: "tool-card",
                                            r#type: "button",
                                            "aria-label": "Buka tool {tool.title}",
                                            onclick: move |_| selected.set(Some(tool.id)),
                                            div { class: "tool-card-top",
                                                span { class: "badge badge-info", "{tool.group.label()}" }
                                            }
                                            h3 { class: "tool-card-title", "{tool.title}" }
                                            p { class: "tool-card-desc", "{tool.desc}" }
                                            div { class: "tool-card-action", "Buka tool" }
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
