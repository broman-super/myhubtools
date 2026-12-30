pub mod activity;
pub mod dak;
pub mod faktur;
pub mod latch;
pub mod meta_insight;
pub mod outbound;
pub mod panduan;
pub mod pdf_merger;
pub mod planner;
pub mod resi;
pub mod retur;
pub mod rnd;
pub mod sppd;

use dioxus::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ToolId {
    Analytic,
    MetaInsight,
    Nwb,
    ResiGenerator,
    PendataanPaket,
    ReturTracker,
    Sppd,
    Faktur,
    PdfMerger,
    Dak,
    Latch,
    Panduan,
    TaskSpace,
    RndRoadmap,
    ActivityTracker,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Analitik,
    Operasional,
    Dokumen,
    Tim,
}

impl Group {
    pub const ALL: [Group; 4] = [Group::Analitik, Group::Operasional, Group::Dokumen, Group::Tim];

    pub fn key(self) -> &'static str {
        match self {
            Group::Analitik => "analitik",
            Group::Operasional => "operasional",
            Group::Dokumen => "dokumen",
            Group::Tim => "tim",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Group::Analitik => "Analitik & Insight",
            Group::Operasional => "Operasional & Logistik",
            Group::Dokumen => "Dokumen & Arsip",
            Group::Tim => "Perencanaan & Tim",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ToolInfo {
    pub id: ToolId,
    pub group: Group,
    pub title: &'static str,
    pub desc: &'static str,
    pub search: &'static str,
}

pub const TOOLS: [ToolInfo; 15] = [
    ToolInfo {
        id: ToolId::Analytic,
        group: Group::Analitik,
        title: "Analytic Dashboard",
        desc: "Dashboard analisis penjualan & biaya: grafik interaktif, target, impor Excel, laporan cetak/PDF.",
        search: "analytic dashboard sales penjualan biaya",
    },
    ToolInfo {
        id: ToolId::MetaInsight,
        group: Group::Analitik,
        title: "Meta Insight Dashboard",
        desc: "Analisis insight konten Meta (Facebook/Instagram): unggah CSV, dapatkan KPI, grafik, dan temuan otomatis.",
        search: "meta insight dashboard facebook instagram csv konten analisis engagement reach views likes",
    },
    ToolInfo {
        id: ToolId::Nwb,
        group: Group::Analitik,
        title: "NWB Analytics",
        desc: "Analisis penjualan TikTok & Shopee: alur pesanan, produk, laba & HPP, COD/retur, pengiriman, wilayah, kanal, laporan.",
        search: "nwb analytics analisis penjualan marketplace tiktok shopee hpp",
    },
    ToolInfo {
        id: ToolId::ResiGenerator,
        group: Group::Operasional,
        title: "Resi Generator",
        desc: "Pembuatan resi logistik otomatis yang terintegrasi secara dinamis.",
        search: "resi generator pembuatan resi operasional otomatis",
    },
    ToolInfo {
        id: ToolId::PendataanPaket,
        group: Group::Operasional,
        title: "Pendataan Paket",
        desc: "Sistem logging dan scanning barcode untuk pencatatan paket masuk/keluar.",
        search: "pendataan paket sistem pencatatan masuk keluar scan",
    },
    ToolInfo {
        id: ToolId::ReturTracker,
        group: Group::Operasional,
        title: "Retur Tracker",
        desc: "Sistem pencatatan terpusat untuk pelacakan, status, dan riwayat barang retur.",
        search: "retur tracker pencatatan data barang retur",
    },
    ToolInfo {
        id: ToolId::Sppd,
        group: Group::Dokumen,
        title: "SPPD Toolbox",
        desc: "Kelola perjalanan dinas (SPPD): budget, transport, produk, penjualan, checklist, dan laporan.",
        search: "sppd perjalanan dinas budget transport produk laporan arsip",
    },
    ToolInfo {
        id: ToolId::Faktur,
        group: Group::Dokumen,
        title: "Faktur Penjualan",
        desc: "Pembuatan faktur penjualan format resmi A4, siap disimpan sebagai PDF.",
        search: "faktur penjualan invoice tagihan pdf harga produk",
    },
    ToolInfo {
        id: ToolId::PdfMerger,
        group: Group::Dokumen,
        title: "PDFM Merger",
        desc: "Penyatuan berkas resi terpisah menjadi satu dokumen PDF tanpa memburamkan barcode/QR.",
        search: "pdfm merger satukan semua resi pdf gabung",
    },
    ToolInfo {
        id: ToolId::Dak,
        group: Group::Dokumen,
        title: "Form Pengajuan DAK",
        desc: "Pembuatan dokumen pengajuan sistematis untuk program Dana Amanah Karyawan.",
        search: "form pengajuan dak dana amanah karyawan pembuatan dokumen",
    },
    ToolInfo {
        id: ToolId::Latch,
        group: Group::Dokumen,
        title: "LATCH Web Link",
        desc: "Portal pengumpul dan manajemen tautan/link berkas penting kebutuhan operasional.",
        search: "latch web link kumpulan link penting kegiatan",
    },
    ToolInfo {
        id: ToolId::Panduan,
        group: Group::Dokumen,
        title: "Panduan Pengoperasian",
        desc: "Panduan langkah pengoperasian webtools REYNAHUB, termasuk alur Pendataan Paket.",
        search: "panduan pengoperasian cara pakai manual webtools pendataan paket scan",
    },
    ToolInfo {
        id: ToolId::TaskSpace,
        group: Group::Tim,
        title: "TaskSpace",
        desc: "Manajemen perencanaan tugas tim dan sinkronisasi log harian secara real-time.",
        search: "taskspace team planner manajemen tugas tim real-time",
    },
    ToolInfo {
        id: ToolId::RndRoadmap,
        group: Group::Tim,
        title: "RND Roadmap Tracker",
        desc: "Pelacakan roadmap produk baru Divisi R&D: tahapan, checklist, dan evaluasi kelayakan.",
        search: "rnd roadmap tracker produk baru riset pengembangan tahapan evaluasi",
    },
    ToolInfo {
        id: ToolId::ActivityTracker,
        group: Group::Tim,
        title: "Activity Tracker",
        desc: "Pencatatan dan pemantauan performa progres kerja harian seluruh anggota tim.",
        search: "activity tracker pencatatan aktivitas pekerjaan tim",
    },
];

impl ToolId {
    pub fn info(self) -> &'static ToolInfo {
        TOOLS
            .iter()
            .find(|tool| tool.id == self)
            .unwrap_or(&TOOLS[0])
    }

    pub fn title(self) -> &'static str {
        self.info().title
    }

    pub fn desc(self) -> &'static str {
        self.info().desc
    }

    pub fn is_implemented(self) -> bool {
        matches!(
            self,
            ToolId::Panduan
                | ToolId::MetaInsight
                | ToolId::Latch
                | ToolId::Faktur
                | ToolId::Dak
                | ToolId::ResiGenerator
                | ToolId::ReturTracker
                | ToolId::PendataanPaket
                | ToolId::RndRoadmap
                | ToolId::Sppd
                | ToolId::ActivityTracker
                | ToolId::TaskSpace
                | ToolId::PdfMerger
        )
    }
}

/// Filter kartu beranda berdasarkan kata kunci (judul, deskripsi, grup, kata kunci cari).
pub fn filter_tools(query: &str) -> Vec<&'static ToolInfo> {
    let q = query.trim().to_lowercase();
    TOOLS
        .iter()
        .filter(|tool| {
            if q.is_empty() {
                return true;
            }
            tool.title.to_lowercase().contains(&q)
                || tool.desc.to_lowercase().contains(&q)
                || tool.search.to_lowercase().contains(&q)
                || tool.group.label().to_lowercase().contains(&q)
        })
        .collect()
}

pub fn tools_in_group(group: Group) -> impl Iterator<Item = &'static ToolInfo> {
    TOOLS.iter().filter(move |tool| tool.group == group)
}

pub fn render(tool: ToolId) -> Element {
    match tool {
        ToolId::Panduan => rsx! { panduan::Panduan {} },
        ToolId::MetaInsight => rsx! { meta_insight::MetaInsight {} },
        ToolId::Latch => rsx! { latch::Latch {} },
        ToolId::Faktur => rsx! { faktur::Faktur {} },
        ToolId::Dak => rsx! { dak::Dak {} },
        ToolId::ResiGenerator => rsx! { resi::Resi {} },
        ToolId::ReturTracker => rsx! { retur::Retur {} },
        ToolId::PendataanPaket => rsx! { outbound::Outbound {} },
        ToolId::RndRoadmap => rsx! { rnd::Rnd {} },
        ToolId::Sppd => rsx! { sppd::SppdToolbox {} },
        ToolId::ActivityTracker => rsx! { activity::Activity {} },
        ToolId::TaskSpace => rsx! { planner::TaskSpace {} },
        ToolId::PdfMerger => rsx! { pdf_merger::PdfMerger {} },
        other => rsx! { Placeholder { tool: other } },
    }
}

#[component]
fn Placeholder(tool: ToolId) -> Element {
    rsx! {
        div { class: "state-panel placeholder-panel",
            div { class: "placeholder-mark", "..." }
            h2 { class: "state-title", "{tool.title()}" }
            p { "Tool ini belum diimplementasikan di gelombang ini." }
            p { class: "placeholder-desc", "{tool.desc()}" }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_fifteen_tools_are_listed_once() {
        assert_eq!(TOOLS.len(), 15);
        let mut ids: Vec<&ToolId> = TOOLS.iter().map(|t| &t.id).collect();
        ids.sort_by_key(|id| format!("{id:?}"));
        ids.dedup();
        assert_eq!(ids.len(), 15);
        assert_eq!(tools_in_group(Group::Analitik).count(), 3);
        assert_eq!(tools_in_group(Group::Operasional).count(), 3);
        assert_eq!(tools_in_group(Group::Dokumen).count(), 6);
        assert_eq!(tools_in_group(Group::Tim).count(), 3);
    }

    #[test]
    fn search_matches_title_and_group() {
        assert_eq!(filter_tools("latch").len(), 1);
        assert_eq!(filter_tools("latch")[0].id, ToolId::Latch);
        assert!(filter_tools("").len() == 15);
        assert!(filter_tools("tidak-ada-tool-ini").is_empty());
        assert!(filter_tools("dokumen").len() >= 6);
    }

    #[test]
    fn implemented_tools_include_waves_one_to_three_a() {
        let done: Vec<ToolId> = TOOLS
            .iter()
            .filter(|t| t.id.is_implemented())
            .map(|t| t.id)
            .collect();
        assert_eq!(done.len(), 13);
        assert!(done.contains(&ToolId::Panduan));
        assert!(done.contains(&ToolId::MetaInsight));
        assert!(done.contains(&ToolId::Latch));
        assert!(done.contains(&ToolId::Faktur));
        assert!(done.contains(&ToolId::Dak));
        assert!(done.contains(&ToolId::ResiGenerator));
        assert!(done.contains(&ToolId::ReturTracker));
        assert!(done.contains(&ToolId::PendataanPaket));
        assert!(done.contains(&ToolId::RndRoadmap));
        assert!(done.contains(&ToolId::Sppd));
        assert!(done.contains(&ToolId::ActivityTracker));
        assert!(done.contains(&ToolId::TaskSpace));
        assert!(done.contains(&ToolId::PdfMerger));
    }
}
