use std::collections::HashSet;
use std::path::{Path, PathBuf};

use dioxus::prelude::*;
use lopdf::{dictionary, Dictionary, Document, Error as PdfError, Object, ObjectId};

// ---------------------------------------------------------------------------
// Logika murni (diuji unit test)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub struct MergedPdf {
    pub bytes: Vec<u8>,
    pub pages: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PdfEntry {
    pub path: String,
    pub name: String,
    pub pages: usize,
}

pub fn pdf_error_message(err: &PdfError) -> String {
    match err {
        PdfError::InvalidPassword
        | PdfError::Decryption(_)
        | PdfError::UnsupportedSecurityHandler(_)
        | PdfError::NotEncrypted => "PDF terenkripsi atau terkunci password tidak didukung.".to_string(),
        PdfError::Parse(_) | PdfError::Xref(_) | PdfError::Syntax(_) | PdfError::InvalidOffset(_) => {
            "Bukan file PDF yang valid atau file rusak.".to_string()
        }
        PdfError::IO(e) => format!("Gagal membaca file: {e}"),
        other => format!("Gagal memproses PDF: {other}"),
    }
}

fn load_document(bytes: &[u8], label: &str) -> Result<Document, String> {
    if bytes.is_empty() {
        return Err(format!("{label}: file kosong."));
    }
    let doc = Document::load_mem(bytes).map_err(|e| format!("{label}: {}", pdf_error_message(&e)))?;
    if doc.is_encrypted() || doc.was_encrypted() {
        return Err(format!(
            "{label}: PDF terenkripsi atau terkunci password tidak didukung."
        ));
    }
    if doc.get_pages().is_empty() {
        return Err(format!("{label}: PDF tidak memiliki halaman."));
    }
    Ok(doc)
}

fn inherited_page_attribute(
    doc: &Document,
    page_id: ObjectId,
    key: &[u8],
) -> Result<Option<Object>, PdfError> {
    let mut current = page_id;
    let mut visited = HashSet::new();
    loop {
        if !visited.insert(current) {
            return Err(PdfError::ReferenceCycle(current));
        }
        let node = doc.get_dictionary(current)?;
        if let Ok(value) = node.get(key) {
            match doc.dereference(value) {
                Ok((_, Object::Null)) | Err(PdfError::ObjectNotFound(_)) => {}
                Ok(_) => return Ok(Some(value.clone())),
                Err(error) => return Err(error),
            }
        }
        match node.get(b"Parent") {
            Err(_) | Ok(Object::Null) => return Ok(None),
            Ok(parent) => current = parent.as_reference()?,
        }
    }
}

fn materialize_page_attributes(doc: &Document, page_id: ObjectId) -> Result<Dictionary, PdfError> {
    let mut page = doc.get_dictionary(page_id)?.clone();
    let media_box = inherited_page_attribute(doc, page_id, b"MediaBox")?
        .ok_or_else(|| PdfError::DictKey("MediaBox".to_string()))?;
    let crop_box = inherited_page_attribute(doc, page_id, b"CropBox")?.unwrap_or_else(|| media_box.clone());
    let resources = inherited_page_attribute(doc, page_id, b"Resources")?
        .unwrap_or_else(|| Object::Dictionary(Dictionary::new()));
    let rotation = inherited_page_attribute(doc, page_id, b"Rotate")?.unwrap_or(Object::Integer(0));
    page.set("MediaBox", media_box);
    page.set("CropBox", crop_box);
    page.set("Resources", resources);
    page.set("Rotate", rotation);
    Ok(page)
}

fn merge_loaded(docs: &[(String, Document)]) -> Result<MergedPdf, String> {
    if docs.is_empty() {
        return Err("Pilih minimal satu file PDF untuk digabung.".to_string());
    }
    for (label, doc) in docs {
        if doc.is_encrypted() || doc.was_encrypted() {
            return Err(format!(
                "{label}: PDF terenkripsi atau terkunci password tidak didukung."
            ));
        }
        if doc.get_pages().is_empty() {
            return Err(format!("{label}: PDF tidak memiliki halaman."));
        }
    }

    let mut merged = Document::with_version("1.5");
    let pages_root_id = merged
        .try_new_object_id()
        .map_err(|e| format!("Gagal menyiapkan dokumen hasil: {}", pdf_error_message(&e)))?;
    let mut next_id = merged.max_id + 1;
    let mut page_ids: Vec<ObjectId> = Vec::new();
    let mut first_info: Option<Dictionary> = None;

    for (index, (label, source)) in docs.iter().enumerate() {
        let mut doc = source.clone();
        if index == 0 {
            if let Ok(info_obj) = doc.trailer.get(b"Info") {
                if let Ok((_, Object::Dictionary(info))) = doc.dereference(info_obj) {
                    first_info = Some(info.clone());
                }
            }
        }
        let original_pages = doc.get_pages();
        for page_id in original_pages.values() {
            let page = materialize_page_attributes(&doc, *page_id).map_err(|e| {
                format!("{label}: gagal membaca atribut halaman: {}", pdf_error_message(&e))
            })?;
            doc.objects.insert(*page_id, Object::Dictionary(page));
        }
        doc.renumber_objects_with(next_id);
        next_id = doc.max_id + 1;
        let ordered_pages: Vec<ObjectId> = doc.get_pages().into_values().collect();
        for (oid, object) in doc.objects {
            let type_name = object.type_name().unwrap_or(b"");
            if matches!(type_name, b"Catalog" | b"Pages" | b"Outlines" | b"Outline") {
                continue;
            }
            merged.objects.insert(oid, object);
        }
        for page_id in ordered_pages {
            let mut page = merged
                .get_dictionary(page_id)
                .map_err(|e| format!("{label}: halaman hasil tidak ditemukan: {e}"))?
                .clone();
            page.set("Parent", Object::Reference(pages_root_id));
            page.set("Type", "Page");
            merged.objects.insert(page_id, Object::Dictionary(page));
            page_ids.push(page_id);
        }
    }

    let mut pages_dict = Dictionary::new();
    pages_dict.set("Type", "Pages");
    pages_dict.set(
        "Kids",
        page_ids.iter().map(|id| Object::Reference(*id)).collect::<Vec<_>>(),
    );
    pages_dict.set("Count", page_ids.len() as i64);
    merged.objects.insert(pages_root_id, Object::Dictionary(pages_dict));

    merged.max_id = next_id.saturating_sub(1).max(pages_root_id.0);

    let mut info = first_info.unwrap_or_default();
    info.set("Producer", Object::string_literal("ReynaHub PDFM Merger"));
    let info_id = merged
        .try_add_object(Object::Dictionary(info))
        .map_err(|e| format!("Gagal menyimpan metadata hasil: {}", pdf_error_message(&e)))?;
    let catalog_id = merged
        .try_add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => pages_root_id,
        })
        .map_err(|e| format!("Gagal menyusun katalog hasil: {}", pdf_error_message(&e)))?;
    merged.trailer.set("Root", catalog_id);
    merged.trailer.set("Info", info_id);

    let mut bytes = Vec::new();
    merged
        .save_to(&mut bytes)
        .map_err(|e| format!("Gagal menyusun PDF hasil: {e}"))?;
    Ok(MergedPdf {
        bytes,
        pages: page_ids.len(),
    })
}

/// Gabungkan PDF dari byte mentah sesuai urutan input.
pub fn merge_pdf_bytes(inputs: &[&[u8]]) -> Result<MergedPdf, String> {
    if inputs.is_empty() {
        return Err("Pilih minimal satu file PDF untuk digabung.".to_string());
    }
    let mut docs = Vec::new();
    for (idx, bytes) in inputs.iter().enumerate() {
        let label = format!("File ke-{}", idx + 1);
        let doc = load_document(bytes, &label)?;
        docs.push((label, doc));
    }
    merge_loaded(&docs)
}

/// Baca dan validasi satu file PDF; mengembalikan jumlah halaman.
pub fn validate_pdf_file(path: &Path) -> Result<usize, String> {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| path.display().to_string());
    let bytes = std::fs::read(path).map_err(|e| format!("Gagal membaca \"{name}\": {e}"))?;
    let doc = load_document(&bytes, &name)?;
    Ok(doc.get_pages().len())
}

/// Baca semua file lalu gabungkan sesuai urutan daftar.
pub fn merge_pdf_files(paths: &[PathBuf]) -> Result<MergedPdf, String> {
    if paths.is_empty() {
        return Err("Pilih minimal satu file PDF untuk digabung.".to_string());
    }
    let mut docs = Vec::new();
    for path in paths {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| path.display().to_string());
        let bytes = std::fs::read(path).map_err(|e| format!("Gagal membaca \"{name}\": {e}"))?;
        let doc = load_document(&bytes, &name)?;
        docs.push((name, doc));
    }
    merge_loaded(&docs)
}

pub fn format_file_size(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.2} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}

// ---------------------------------------------------------------------------
// UI
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
struct MergeResultView {
    pages: usize,
    bytes: u64,
    output: String,
}

fn add_paths(mut files: Signal<Vec<PdfEntry>>, mut notice: Signal<Option<(bool, String)>>, paths: &[PathBuf]) {
    if paths.is_empty() {
        return;
    }
    let mut current = files();
    let mut added = 0usize;
    let mut errors: Vec<String> = Vec::new();
    for path in paths {
        let path_str = path.to_string_lossy().to_string();
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| path_str.clone());
        if current.iter().any(|e| e.path.eq_ignore_ascii_case(&path_str)) {
            errors.push(format!("{name}: sudah ada di daftar."));
            continue;
        }
        match validate_pdf_file(path) {
            Ok(pages) => {
                current.push(PdfEntry {
                    path: path_str,
                    name,
                    pages,
                });
                added += 1;
            }
            Err(err) => errors.push(err),
        }
    }
    files.set(current);
    if errors.is_empty() && added > 0 {
        notice.set(Some((true, format!("{added} file PDF ditambahkan."))));
    } else if added > 0 {
        notice.set(Some((
            true,
            format!("{added} file ditambahkan; {} dilewati: {}", errors.len(), errors.join(" ")),
        )));
    } else {
        notice.set(Some((false, errors.join(" "))));
    }
}

#[component]
pub fn PdfMerger() -> Element {
    let mut files = use_signal(Vec::<PdfEntry>::new);
    let mut path_input = use_signal(String::new);
    let mut notice = use_signal(|| None::<(bool, String)>);
    let mut result = use_signal(|| None::<MergeResultView>);

    let files_now = files();
    let notice_now = notice();
    let result_now = result();

    let pick_files = move |_| {
        if let Some(paths) = rfd::FileDialog::new()
            .add_filter("PDF", &["pdf"])
            .set_title("Pilih file PDF")
            .pick_files()
        {
            add_paths(files, notice, &paths);
        }
    };

    let add_from_input = move |_| {
        let raw = path_input().trim().trim_matches('"').to_string();
        if raw.is_empty() {
            notice.set(Some((false, "Masukkan path file PDF terlebih dahulu.".to_string())));
            return;
        }
        let path = PathBuf::from(&raw);
        if !path.is_file() {
            notice.set(Some((false, format!("File tidak ditemukan: {raw}"))));
            return;
        }
        add_paths(files, notice, &[path]);
        path_input.set(String::new());
    };

    let clear_all = move |_| {
        files.set(Vec::new());
        result.set(None);
        notice.set(None);
    };

    let merge_and_save = move |_| {
        let entries = files();
        if entries.is_empty() {
            notice.set(Some((false, "Belum ada file PDF di daftar.".to_string())));
            return;
        }
        let paths: Vec<PathBuf> = entries.iter().map(|e| PathBuf::from(&e.path)).collect();
        let default_name = entries
            .first()
            .and_then(|e| Path::new(&e.name).file_stem().map(|s| s.to_string_lossy().to_string()))
            .map(|stem| format!("{stem}-gabungan.pdf"))
            .unwrap_or_else(|| "gabungan.pdf".to_string());
        let Some(output) = rfd::FileDialog::new()
            .add_filter("PDF", &["pdf"])
            .set_title("Simpan PDF hasil gabungan")
            .set_file_name(&default_name)
            .save_file()
        else {
            notice.set(Some((false, "Penyimpanan dibatalkan.".to_string())));
            return;
        };
        if paths.iter().any(|p| p == &output) {
            notice.set(Some((
                false,
                "File hasil tidak boleh menimpa salah satu file PDF input.".to_string(),
            )));
            return;
        }
        match merge_pdf_files(&paths) {
            Ok(merged) => match std::fs::write(&output, &merged.bytes) {
                Ok(()) => {
                    let output_text = output.to_string_lossy().to_string();
                    result.set(Some(MergeResultView {
                        pages: merged.pages,
                        bytes: merged.bytes.len() as u64,
                        output: output_text.clone(),
                    }));
                    notice.set(Some((
                        true,
                        format!(
                            "PDF berhasil digabung: {} halaman, {}.",
                            merged.pages,
                            format_file_size(merged.bytes.len() as u64)
                        ),
                    )));
                }
                Err(err) => notice.set(Some((false, format!("Gagal menulis file hasil: {err}")))),
            },
            Err(err) => notice.set(Some((false, err))),
        }
    };

    rsx! {
        div { class: "tool-doc tool-pdf-merger",
            div { class: "card doc-card",
                h3 { class: "doc-card-title", "PDFM Merger" }
                p { class: "m-note",
                    "Gabungkan beberapa file PDF lokal menjadi satu dokumen dengan urutan sesuai daftar. Barcode/QR dan halaman disalin apa adanya."
                }
                p { class: "m-note",
                    "Hanya penggabungan inti: tanpa split, stamp, crop, N-up, anotasi, kompresi, parser label, atau konversi Office."
                }
            }

            if let Some((ok, text)) = notice_now {
                div { class: if ok { "doc-notice ok" } else { "doc-notice err" }, role: if ok { "status" } else { "alert" },
                    span { "{text}" }
                    button { class: "btn btn-ghost btn-sm", r#type: "button", onclick: move |_| notice.set(None), "Tutup" }
                }
            }

            div { class: "card doc-card",
                h3 { class: "doc-card-title", "Daftar PDF" }
                div { class: "doc-actions",
                    button { class: "btn btn-primary", r#type: "button", onclick: pick_files, "Pilih File PDF" }
                    button { class: "btn btn-secondary", r#type: "button", disabled: files_now.is_empty(),
                        onclick: clear_all, "Kosongkan Daftar" }
                }
                div { class: "doc-inline",
                    input { class: "input", r#type: "text", value: "{path_input}",
                        placeholder: "Atau ketik/tempel path file PDF lalu Enter",
                        oninput: move |evt| path_input.set(evt.value()),
                        onkeydown: move |evt: KeyboardEvent| {
                            evt.stop_propagation();
                            if evt.key() == Key::Enter {
                                let raw = path_input().trim().trim_matches('"').to_string();
                                if !raw.is_empty() {
                                    let path = PathBuf::from(&raw);
                                    add_paths(files, notice, &[path]);
                                    path_input.set(String::new());
                                }
                            }
                        }
                    }
                    button { class: "btn btn-secondary", r#type: "button", onclick: add_from_input, "Tambah" }
                }
                if files_now.is_empty() {
                    div { class: "m-empty", "Belum ada file PDF. Pilih file lewat dialog atau masukkan path." }
                } else {
                    p { class: "m-note", "{files_now.len()} file · total {files_now.iter().map(|f| f.pages).sum::<usize>()} halaman. Gunakan Naik/Turun untuk mengubah urutan." }
                    div { class: "sppd-list",
                        for (idx, file) in files_now.iter().enumerate() {
                            {
                                let file = file.clone();
                                let total = files_now.len();
                                let move_up = file.path.clone();
                                let move_down = file.path.clone();
                                let remove_path = file.path.clone();
                                rsx! {
                                    div { key: "{file.path}", class: "sppd-row",
                                        div { class: "sppd-row-main",
                                            div { class: "sppd-row-title",
                                                span { class: "badge badge-neutral", "{idx + 1}" }
                                                span { class: "activity-date", "{file.name}" }
                                                span { class: "badge badge-info", "{file.pages} halaman" }
                                            }
                                            div { class: "m-note", "{file.path}" }
                                        }
                                        div { class: "sppd-row-side",
                                            button { class: "btn btn-ghost btn-sm", r#type: "button", disabled: idx == 0,
                                                onclick: move |_| {
                                                    let mut list = files();
                                                    if let Some(pos) = list.iter().position(|x| x.path == move_up) {
                                                        if pos > 0 {
                                                            list.swap(pos - 1, pos);
                                                            files.set(list);
                                                            result.set(None);
                                                        }
                                                    }
                                                }, "Naik" }
                                            button { class: "btn btn-ghost btn-sm", r#type: "button", disabled: idx + 1 >= total,
                                                onclick: move |_| {
                                                    let mut list = files();
                                                    if let Some(pos) = list.iter().position(|x| x.path == move_down) {
                                                        if pos + 1 < list.len() {
                                                            list.swap(pos, pos + 1);
                                                            files.set(list);
                                                            result.set(None);
                                                        }
                                                    }
                                                }, "Turun" }
                                            button { class: "btn btn-ghost btn-sm danger-text", r#type: "button",
                                                onclick: move |_| {
                                                    let mut list = files();
                                                    list.retain(|x| x.path != remove_path);
                                                    files.set(list);
                                                    result.set(None);
                                                    notice.set(None);
                                                }, "Hapus" }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    div { class: "doc-actions",
                        button { class: "btn btn-primary", r#type: "button", onclick: merge_and_save,
                            "Gabung & Simpan PDF" }
                        span { class: "m-note", "File hasil disimpan lewat dialog Simpan." }
                    }
                }
            }

            if let Some(res) = result_now {
                div { class: "card doc-card",
                    h3 { class: "doc-card-title", "Hasil" }
                    div { class: "summary-grid",
                        div { class: "card summary-card",
                            div { class: "summary-label", "Jumlah Halaman" }
                            div { class: "summary-value", "{res.pages}" }
                        }
                        div { class: "card summary-card",
                            div { class: "summary-label", "Ukuran File" }
                            div { class: "summary-value", "{format_file_size(res.bytes)}" }
                        }
                    }
                    p { class: "m-note", "Disimpan ke: {res.output}" }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lopdf::content::{Content, Operation};
    use lopdf::Stream;

    fn make_pdf(pages: &[&str], title: Option<&str>) -> Vec<u8> {
        let mut doc = Document::with_version("1.5");
        let pages_id = doc.new_object_id();
        let font_id = doc.add_object(dictionary! {
            "Type" => "Font",
            "Subtype" => "Type1",
            "BaseFont" => "Helvetica",
        });
        let resources_id = doc.add_object(dictionary! {
            "Font" => dictionary! { "F1" => font_id },
        });
        let mut kids = Vec::new();
        for label in pages {
            let content = Content {
                operations: vec![
                    Operation::new("BT", vec![]),
                    Operation::new("Tf", vec!["F1".into(), 24.into()]),
                    Operation::new("Td", vec![72.into(), 720.into()]),
                    Operation::new("Tj", vec![Object::string_literal(*label)]),
                    Operation::new("ET", vec![]),
                ],
            };
            let content_id = doc.add_object(Stream::new(dictionary! {}, content.encode().expect("konten")));
            let page_id = doc.add_object(dictionary! {
                "Type" => "Page",
                "Parent" => pages_id,
                "Contents" => content_id,
                "Resources" => resources_id,
                "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
            });
            kids.push(Object::Reference(page_id));
        }
        let pages = dictionary! {
            "Type" => "Pages",
            "Kids" => kids,
            "Count" => pages.len() as i64,
        };
        doc.objects.insert(pages_id, Object::Dictionary(pages));
        let catalog_id = doc.add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => pages_id,
        });
        doc.trailer.set("Root", catalog_id);
        if let Some(title) = title {
            let info_id = doc.add_object(dictionary! {
                "Title" => Object::string_literal(title),
                "Author" => Object::string_literal("Tim"),
            });
            doc.trailer.set("Info", info_id);
        }
        let mut out = Vec::new();
        doc.save_to(&mut out).expect("simpan fixture");
        out
    }

    fn page_texts(bytes: &[u8]) -> Vec<String> {
        let doc = Document::load_mem(bytes).expect("baca hasil");
        doc.get_pages()
            .values()
            .map(|id| {
                let content = doc.get_page_content(*id);
                String::from_utf8_lossy(&content).to_string()
            })
            .collect()
    }

    #[test]
    fn merges_pages_in_order_and_counts_pages() {
        let a = make_pdf(&["Halaman A1", "Halaman A2"], Some("Dokumen A"));
        let b = make_pdf(&["Halaman B1"], None);
        let c = make_pdf(&["Halaman C1", "Halaman C2", "Halaman C3"], None);
        let merged = merge_pdf_bytes(&[a.as_slice(), b.as_slice(), c.as_slice()]).expect("merge sukses");
        assert_eq!(merged.pages, 6);
        assert!(merged.bytes.starts_with(b"%PDF-"));
        let texts = page_texts(&merged.bytes);
        assert_eq!(texts.len(), 6);
        assert!(texts[0].contains("Halaman A1"));
        assert!(texts[1].contains("Halaman A2"));
        assert!(texts[2].contains("Halaman B1"));
        assert!(texts[3].contains("Halaman C1"));
        assert!(texts[4].contains("Halaman C2"));
        assert!(texts[5].contains("Halaman C3"));

        let out = Document::load_mem(&merged.bytes).expect("dokumen hasil valid");
        let info = out
            .trailer
            .get(b"Info")
            .ok()
            .and_then(|v| out.dereference(v).ok())
            .and_then(|(_, obj)| obj.as_dict().ok())
            .cloned()
            .expect("info ada");
        let text_field = |key: &[u8]| {
            info.get(key)
                .ok()
                .and_then(|v| v.as_str().ok())
                .map(|b| String::from_utf8_lossy(b).to_string())
                .unwrap_or_default()
        };
        assert_eq!(text_field(b"Title"), "Dokumen A");
        assert_eq!(text_field(b"Producer"), "ReynaHub PDFM Merger");
    }

    #[test]
    fn merging_single_pdf_keeps_content() {
        let a = make_pdf(&["Satu"], None);
        let merged = merge_pdf_bytes(&[a.as_slice()]).expect("merge satu file");
        assert_eq!(merged.pages, 1);
        assert!(page_texts(&merged.bytes)[0].contains("Satu"));
    }

    #[test]
    fn rejects_empty_list_invalid_bytes_and_empty_doc() {
        assert!(merge_pdf_bytes(&[]).is_err());
        assert!(merge_pdf_files(&[]).is_err());
        let err = merge_pdf_bytes(&[b"bukan file pdf sama sekali"]).unwrap_err();
        assert!(err.contains("Bukan file PDF yang valid"), "pesan: {err}");
        let err = merge_pdf_bytes(&[b""]).unwrap_err();
        assert!(err.contains("kosong"), "pesan: {err}");
        let valid = make_pdf(&["Valid"], None);
        assert!(merge_pdf_bytes(&[valid.as_slice(), b"%PDF-1.4 rusak"]).is_err());
        let valid_again = make_pdf(&["Valid"], None);
        assert!(merge_pdf_bytes(&[valid_again.as_slice()]).is_ok());
    }

    #[test]
    fn encrypted_and_corrupt_errors_are_clear_indonesian() {
        let enc = pdf_error_message(&PdfError::InvalidPassword);
        assert_eq!(enc, "PDF terenkripsi atau terkunci password tidak didukung.");
        assert_eq!(
            pdf_error_message(&PdfError::UnsupportedSecurityHandler(b"x".to_vec())),
            "PDF terenkripsi atau terkunci password tidak didukung."
        );
        let corrupt = pdf_error_message(&PdfError::Syntax("rusak".to_string()));
        assert_eq!(corrupt, "Bukan file PDF yang valid atau file rusak.");
        let err = load_document(b"%PDF-1.4\nbukan dokumen", "rusak.pdf").unwrap_err();
        assert!(err.starts_with("rusak.pdf:"), "pesan: {err}");
        assert!(err.contains("valid") || err.contains("rusak"), "pesan: {err}");
    }

    #[test]
    fn validates_files_from_disk_and_writes_merge() {
        let dir = std::env::temp_dir().join(format!(
            "reynahub-pdf-test-{}-{}",
            std::process::id(),
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).expect("buat temp");
        let p1 = dir.join("a.pdf");
        let p2 = dir.join("b.pdf");
        let bad = dir.join("salah.pdf");
        let out = dir.join("hasil.pdf");
        std::fs::write(&p1, make_pdf(&["P1"], None)).expect("tulis");
        std::fs::write(&p2, make_pdf(&["P2-1", "P2-2"], None)).expect("tulis");
        std::fs::write(&bad, b"tidak valid").expect("tulis");
        assert_eq!(validate_pdf_file(&p1), Ok(1));
        assert_eq!(validate_pdf_file(&p2), Ok(2));
        assert!(validate_pdf_file(&bad).is_err());
        assert!(validate_pdf_file(&dir.join("tidak-ada.pdf")).is_err());
        let merged = merge_pdf_files(&[p1, p2]).expect("merge file");
        assert_eq!(merged.pages, 3);
        std::fs::write(&out, &merged.bytes).expect("tulis hasil");
        let reread = Document::load(&out).expect("baca hasil dari disk");
        assert_eq!(reread.get_pages().len(), 3);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn formats_file_sizes() {
        assert_eq!(format_file_size(512), "512 B");
        assert_eq!(format_file_size(1536), "1.5 KB");
        assert_eq!(format_file_size(2 * 1024 * 1024), "2.00 MB");
    }
}
