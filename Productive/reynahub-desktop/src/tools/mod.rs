pub mod activity;
pub mod analytic;
pub mod dak;
pub mod faktur;
pub mod latch;
pub mod meta_insight;
pub mod nwb;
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
        desc: "Rekap omzet, laba, produk, dan tren dari Supabase untuk rentang tanggal pilihan. Read-only.",
        search: "analytic dashboard sales penjualan biaya",
    },
    ToolInfo {
        id: ToolId::MetaInsight,
        group: Group::Analitik,
        title: "Meta Insight Dashboard",
        desc: "Analisis CSV konten Facebook/Instagram: KPI, temuan, grafik, dan tabel. Data diproses lokal.",
        search: "meta insight dashboard facebook instagram csv konten analisis engagement reach views likes",
    },
    ToolInfo {
        id: ToolId::Nwb,
        group: Group::Analitik,
        title: "NWB Analytics",
        desc: "Ringkasan pesanan, produk, HPP, dan alur pesanan TikTok & Shopee. Read-only, berpassword.",
        search: "nwb analytics analisis penjualan marketplace tiktok shopee hpp",
    },
    ToolInfo {
        id: ToolId::ResiGenerator,
        group: Group::Operasional,
        title: "Resi Generator",
        desc: "Buat label resi 100 x 150 mm untuk JNE, POS, J&T, Baraka, dan Ojol, lalu cetak lewat browser.",
        search: "resi generator pembuatan resi operasional otomatis",
    },
    ToolInfo {
        id: ToolId::PendataanPaket,
        group: Group::Operasional,
        title: "Pendataan Paket",
        desc: "Scan resi paket keluar, cek duplikat sesi dan database, simpan via GAS, lalu cetak surat jalan.",
        search: "pendataan paket sistem pencatatan masuk keluar scan",
    },
    ToolInfo {
        id: ToolId::ReturTracker,
        group: Group::Operasional,
        title: "Retur Tracker",
        desc: "Scan resi retur, deteksi ekspedisi otomatis, kirim batch ke Supabase, dan tandai status Valid/Error.",
        search: "retur tracker pencatatan data barang retur",
    },
    ToolInfo {
        id: ToolId::Sppd,
        group: Group::Dokumen,
        title: "SPPD Toolbox",
        desc: "Kelola event perjalanan dinas, budget, pengeluaran, dan checklist secara lokal. Ekspor HTML.",
        search: "sppd perjalanan dinas budget transport produk laporan arsip",
    },
    ToolInfo {
        id: ToolId::Faktur,
        group: Group::Dokumen,
        title: "Faktur Penjualan",
        desc: "Buat faktur A4 dengan katalog produk Supabase, hitung PPN dan ongkir, lalu cetak lewat browser.",
        search: "faktur penjualan invoice tagihan pdf harga produk",
    },
    ToolInfo {
        id: ToolId::PdfMerger,
        group: Group::Dokumen,
        title: "PDFM Merger",
        desc: "Gabungkan beberapa file PDF lokal sesuai urutan daftar tanpa mengubah halaman.",
        search: "pdfm merger satukan semua resi pdf gabung",
    },
    ToolInfo {
        id: ToolId::Dak,
        group: Group::Dokumen,
        title: "Form Pengajuan DAK",
        desc: "Isi formulir pengajuan DAK (Qardh atau Murabahah), hitung cicilan, lalu cetak sebagai A4.",
        search: "form pengajuan dak dana amanah karyawan pembuatan dokumen",
    },
    ToolInfo {
        id: ToolId::Latch,
        group: Group::Dokumen,
        title: "LATCH Web Link",
        desc: "Kumpulan tautan operasional per kategori; tambah, edit, dan hapus lewat Mode Admin dengan PIN.",
        search: "latch web link kumpulan link penting kegiatan",
    },
    ToolInfo {
        id: ToolId::Panduan,
        group: Group::Dokumen,
        title: "Panduan Pengoperasian",
        desc: "Panduan singkat pemakaian tool ReynaHub dan alur Pendataan Paket.",
        search: "panduan pengoperasian cara pakai manual webtools pendataan paket scan",
    },
    ToolInfo {
        id: ToolId::TaskSpace,
        group: Group::Tim,
        title: "TaskSpace",
        desc: "Agenda tim dari Google Sheets: kalender, timeline, filter, serta tambah, ubah, dan hapus task.",
        search: "taskspace team planner manajemen tugas tim real-time",
    },
    ToolInfo {
        id: ToolId::RndRoadmap,
        group: Group::Tim,
        title: "RND Roadmap Tracker",
        desc: "Dashboard roadmap produk baru R&D: proyek, milestone, checklist, dan timeline, tersimpan otomatis.",
        search: "rnd roadmap tracker produk baru riset pengembangan tahapan evaluasi",
    },
    ToolInfo {
        id: ToolId::ActivityTracker,
        group: Group::Tim,
        title: "Activity Tracker",
        desc: "Catat aktivitas harian tim, lihat riwayat, lalu koreksi atau hapus entri lewat login GAS.",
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
                | ToolId::Analytic
                | ToolId::Nwb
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
        ToolId::Analytic => rsx! { analytic::Analytic {} },
        ToolId::Nwb => rsx! { nwb::Nwb {} },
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
    fn tool_descriptions_are_short_and_specific() {
        let mut descs: Vec<String> = Vec::new();
        for tool in TOOLS.iter() {
            assert!(!tool.desc.trim().is_empty(), "{} tanpa deskripsi", tool.title);
            assert!(
                tool.desc.chars().count() <= 110,
                "{} deskripsi terlalu panjang: {}",
                tool.title,
                tool.desc
            );
            let lower = tool.desc.to_lowercase();
            assert!(!lower.contains("real-time"), "{} masih mengklaim real-time", tool.title);
            assert!(!descs.contains(&lower), "deskripsi ganda: {}", tool.title);
            descs.push(lower);
        }
    }

    #[test]
    fn all_fifteen_tools_are_implemented() {
        let done: Vec<ToolId> = TOOLS
            .iter()
            .filter(|t| t.id.is_implemented())
            .map(|t| t.id)
            .collect();
        assert_eq!(done.len(), 15);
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
        assert!(done.contains(&ToolId::Analytic));
        assert!(done.contains(&ToolId::Nwb));
    }
}
