use dioxus::prelude::*;

const PRINSIP: [(&str, &str, &str); 3] = [
    (
        "1. Buka via Hub",
        "Akses dari REYNAHUB, bukan buka file HTML terpisah.",
        "Buka Beranda lalu pilih modul sesuai kebutuhan. Tampilan desktop memakai satu tema dan satu navbar.",
    ),
    (
        "2. Ikuti Alur Modul",
        "Setiap tool punya urutan logis: input -> proses -> simpan/cetak.",
        "Baca petunjuk singkat di tiap halaman. Jangan lompat langkah saat ada validasi atau konfirmasi.",
    ),
    (
        "3. Periksa Sebelum Simpan",
        "Waspada konfirmasi, terutama duplikat dan simpan.",
        "Baca pesan konfirmasi dengan teliti. Untuk Pendataan Paket, modal Resi Double Terdeteksi sengaja meminta ketelitian.",
    ),
];

const ALUR: [(&str, &str); 6] = [
    (
        "Persiapan",
        "Pastikan koneksi stabil. Untuk tool yang butuh data, biarkan halaman termuat penuh. Cek tema/hub normal.",
    ),
    (
        "Input/Scan",
        "Gunakan scanner/keyboard. Pastikan fokus di kolom input. Perhatikan notifikasi duplikat jika muncul.",
    ),
    (
        "Verifikasi",
        "Cek rekap per ekspedisi. Lihat daftar resi, pastikan jumlah dan kurir sudah sesuai.",
    ),
    (
        "Simpan/Proses",
        "Lakukan simpan hanya setelah verifikasi. Baca konfirmasi duplikat dengan teliti.",
    ),
    (
        "Cetak/Riwayat",
        "Gunakan menu print sesuai kebutuhan. Cek hasil cetak di preview sebelum mencetak fisik.",
    ),
    (
        "Selesai & Tutup",
        "Kembali ke hub bila sudah selesai. Data sesi tetap aman sesuai desain tool.",
    ),
];

struct Modul {
    title: &'static str,
    desc: &'static str,
    items: &'static [&'static str],
}

const MODUL: [Modul; 4] = [
    Modul {
        title: "Analitik & Insight",
        desc: "Analytic Dashboard, Meta Insight Dashboard, NWB Analytics",
        items: &[
            "Impor data sesuai format yang diminta",
            "Gunakan filter periode untuk melihat perbandingan",
            "Fokus ke ringkasan dulu, baru detail per tabel/grafik",
            "Gunakan fitur cetak/ekspor jika butuh laporan",
        ],
    },
    Modul {
        title: "Operasional & Logistik",
        desc: "Resi Generator, Pendataan Paket, Retur Tracker",
        items: &[
            "Pendataan Paket: scan fokus ke input. Perhatikan badge DOBEL dan panel duplikat.",
            "Resi Generator: isi data pengiriman lengkap, cek preview sebelum generate.",
            "Retur Tracker: catat retur dengan alasan jelas agar mudah ditelusuri.",
        ],
    },
    Modul {
        title: "Dokumen & Arsip",
        desc: "SPPD Toolbox, Faktur Penjualan, PDFM Merger, Form Pengajuan DAK, LATCH Web Link, Panduan Pengoperasian",
        items: &[
            "Isi form bertahap, pastikan data wajib terisi",
            "Untuk PDF, cek hasil merge/cetak sebelum disimpan",
            "Simpan file dengan penamaan yang jelas",
        ],
    },
    Modul {
        title: "Perencanaan & Tim",
        desc: "TaskSpace, RND Roadmap Tracker, Activity Tracker",
        items: &[
            "Update status tugas secara berkala",
            "Isi aktivitas harian dengan ringkas dan jelas",
            "Manfaatkan filter untuk fokus per anggota/proyek",
        ],
    },
];

struct Masalah {
    gejala: &'static str,
    penyebab: &'static str,
    solusi: &'static str,
    tag: &'static str,
    catatan: &'static str,
}

const MASALAH: [Masalah; 8] = [
    Masalah {
        gejala: "Resi terdeteksi DOBEL saat scan",
        penyebab: "Resi sama sudah discan di sesi ini atau pernah ada di riwayat database",
        solusi: "1) Baca panel Resi Double Terdeteksi. 2) Pilih Hapus Duplikat di Sesi Ini untuk menghapus salah satu entri. 3) Atau pilih Periksa Kembali Paket lalu hapus manual dari daftar per ekspedisi. 4) Gunakan Lanjut Double hanya jika paket memang dikirim ulang.",
        tag: "Pendataan Paket",
        catatan: "Hapus hanya satu entri, jangan asal tutup. Sistem mencegah keduanya hilang jika keduanya benar-benar ada.",
    },
    Masalah {
        gejala: "Saat scan dobel muncul, pilih hapus tapi keduanya hilang",
        penyebab: "Versi lama / logika salah (sudah diperbaiki)",
        solusi: "Pastikan memakai versi terbaru. Gunakan opsi hapus salah satu dari modal/konfirmasi. Jika masih terjadi, lapor beserta nama resi dan ekspedisi yang terlihat.",
        tag: "Penting",
        catatan: "Sudah diperbaiki agar hanya menghapus satu entri per aksi.",
    },
    Masalah {
        gejala: "Tidak bisa menghapus salah satu saat duplikat",
        penyebab: "Duplikat hanya tanda, bukan dua baris terpisah, atau masih di mode konfirmasi",
        solusi: "Buka daftar per ekspedisi (klik baris kurir), cari resi, lalu hapus dari detail. Atau pakai modal konfirmasi simpan yang baru dengan tombol Hapus Duplikat di Sesi Ini.",
        tag: "Pendataan Paket",
        catatan: "",
    },
    Masalah {
        gejala: "Halaman blank / tidak muncul",
        penyebab: "Cache lama / koneksi / tampilan tertahan",
        solusi: "1) Kembali ke Beranda lalu buka ulang modul. 2) Tutup dan buka kembali aplikasi. 3) Pastikan koneksi jaringan normal.",
        tag: "Umum",
        catatan: "",
    },
    Masalah {
        gejala: "Tema tidak ikut hub",
        penyebab: "Tema diubah manual di modul lain",
        solusi: "Ganti tema lewat tombol tema di kanan atas atau hotkey D. Semua modul mengikuti tema aplikasi.",
        tag: "Umum",
        catatan: "",
    },
    Masalah {
        gejala: "Scan tidak merespon (Enter)",
        penyebab: "Fokus hilang / input tidak aktif",
        solusi: "Klik kolom input resi agar fokus kembali. Coba scan ulang atau ketik manual lalu Enter.",
        tag: "Pendataan Paket",
        catatan: "",
    },
    Masalah {
        gejala: "Cetak hasil berantakan",
        penyebab: "Ukuran kertas / pengaturan print browser",
        solusi: "Gunakan More settings, pilih kertas sesuai (A4/Thermal), matikan Headers and footers. Cek preview cetak sebelum print fisik.",
        tag: "Print",
        catatan: "Di desktop, cetak dilakukan lewat file HTML yang dibuka di browser default.",
    },
    Masalah {
        gejala: "Simpan gagal / loading lama",
        penyebab: "Koneksi jaringan / URL backend",
        solusi: "Tunggu sebentar, jangan klik simpan berulang. Jika berulang, cek koneksi. Jangan tutup aplikasi saat proses simpan.",
        tag: "Butuh Backend",
        catatan: "",
    },
];

const ALUR_DOBEL: [(&str, &str); 4] = [
    ("1. Scan Resi", "Fokus di input -> Enter"),
    ("2. Cek Sesi/DB", "Apakah resi sudah ada?"),
    ("3a. Jika DOBEL", "Muncul modal konfirmasi + opsi hapus salah satu"),
    ("4a. Putuskan", "Hapus salah satu / Periksa kembali / Lanjut Double"),
];

const ALUR_NORMAL: [(&str, &str); 2] = [
    ("3b. Jika NORMAL", "Masuk ke rekap per ekspedisi"),
    ("4b. Verifikasi & Simpan", "Cek rekap -> Selesai / Cetak"),
];

const JALUR_HAPUS: [(&str, &str, [&str; 4]); 2] = [
    (
        "Jalur 1: Dari Modal Konfirmasi",
        "Paling cepat saat baru terdeteksi",
        [
            "Muncul modal Resi Double Terdeteksi",
            "Klik Hapus Duplikat di Sesi Ini",
            "Konfirmasi hapus salah satu entri",
            "Modal tertutup, sisa entri tetap aman",
        ],
    ),
    (
        "Jalur 2: Dari Daftar Per Ekspedisi",
        "Untuk perbaikan manual",
        [
            "Klik baris kurir di tabel rekap",
            "Buka Daftar Resi di panel detail",
            "Temukan resi yang salah / ingin dihapus",
            "Klik ikon Hapus pada baris tersebut lalu konfirmasi",
        ],
    ),
];

const CHECKLIST: [&str; 5] = [
    "Semua resi ter-scan dan masuk rekap per ekspedisi",
    "Tidak ada dobel yang belum ditangani",
    "Sudah verifikasi jumlah total",
    "Simpan/Cetak sesuai kebutuhan",
    "Kembali ke hub dengan aman",
];

const TIPS: [&str; 5] = [
    "Fokus selalu di kolom input saat scan massal",
    "Jangan menutup modal duplikat tanpa putusan",
    "Manfaatkan hapus salah satu untuk memperbaiki kesalahan scan",
    "Biasakan memakai Beranda dan tema yang sama agar konsisten",
    "Jika ragu, baca ulang pesan konfirmasi",
];

const CATATAN_DESAIN: [&str; 4] = [
    "Satu navbar, satu tema, satu bahasa desain",
    "Tool patuh dual-mode (tertanam di hub / mandiri)",
    "Warna memakai token, bukan hex hardcoded",
    "Fokus pada kejelasan dan keamanan saat simpan",
];

#[component]
pub fn Panduan() -> Element {
    rsx! {
        div { class: "guide",
            section { class: "guide-hero card",
                span { class: "guide-eyebrow", "Panduan Operasional" }
                h2 { class: "guide-hero-title", "Panduan Pengoperasian Webtools REYNAHUB" }
                p { class: "guide-lead",
                    "Panduan praktis untuk operator: cara pakai modul per kategori, alur kerja harian, penanganan masalah yang sering terjadi, lengkap dengan panduan visual dan langkah perbaikan cepat."
                }
                div { class: "guide-pills",
                    div { class: "guide-pill",
                        span { class: "guide-pill-label", "Fokus" }
                        strong { "Step-by-step & Troubleshooting" }
                    }
                    div { class: "guide-pill",
                        span { class: "guide-pill-label", "Cakupan" }
                        strong { "Semua modul di Workspace" }
                    }
                    div { class: "guide-pill",
                        span { class: "guide-pill-label", "Mode" }
                        strong { "Siap dipakai langsung di hub" }
                    }
                }
            }

            section { class: "guide-section",
                h3 { class: "guide-section-title", "Prinsip Pengoperasian" }
                p { class: "guide-lead",
                    "Semua webtool REYNAHUB dirancang konsisten: satu tampilan, satu cara pakai. Ikuti alur ini agar minim kesalahan."
                }
                div { class: "guide-grid-3",
                    for (title, sub, body) in PRINSIP {
                        article { class: "card guide-card",
                            h4 { "{title}" }
                            div { class: "guide-card-sub", "{sub}" }
                            p { "{body}" }
                        }
                    }
                }
            }

            section { class: "guide-section",
                h3 { class: "guide-section-title", "Alur Kerja Harian Rekomendasi" }
                p { class: "guide-lead", "Urutan aman untuk menghindari error, terutama di modul logistik." }
                div { class: "guide-steps",
                    for (i, (title, text)) in ALUR.iter().enumerate() {
                        article { class: "card guide-step",
                            span { class: "guide-step-no", "{i + 1}" }
                            div {
                                h4 { "{title}" }
                                p { "{text}" }
                            }
                        }
                    }
                }
            }

            section { class: "guide-section",
                h3 { class: "guide-section-title", "Cara Pakai Singkat Per Kategori" }
                p { class: "guide-lead", "Ringkas, fokus ke yang wajib diketahui operator." }
                div { class: "guide-grid-2",
                    for modul in MODUL.iter() {
                        article { class: "card guide-card",
                            h4 { "{modul.title}" }
                            div { class: "guide-card-sub", "{modul.desc}" }
                            ul { class: "guide-list",
                                for item in modul.items.iter() {
                                    li { "{item}" }
                                }
                            }
                        }
                    }
                }
            }

            section { class: "guide-section",
                h3 { class: "guide-section-title", "Penanganan Masalah yang Sering Terjadi" }
                p { class: "guide-lead", "Langkah perbaikan cepat dengan urutan aman. Ikuti dari atas ke bawah." }
                div { class: "guide-problems",
                    for m in MASALAH.iter() {
                        article { class: "card guide-problem",
                            div { class: "guide-problem-head",
                                h4 { "{m.gejala}" }
                                span { class: "badge badge-neutral", "{m.tag}" }
                            }
                            dl { class: "guide-dl",
                                dt { "Penyebab umum" }
                                dd { "{m.penyebab}" }
                                dt { "Solusi langkah" }
                                dd { "{m.solusi}" }
                                if !m.catatan.is_empty() {
                                    dt { "Keterangan" }
                                    dd { "{m.catatan}" }
                                }
                            }
                        }
                    }
                }
                div { class: "guide-callout danger",
                    strong { "Aturan Penting Saat Duplikat" }
                    p {
                        "Saat muncul Resi Double Terdeteksi, baca daftar dengan teliti. Jika resi benar-benar sama dan salah scan, hapus salah satu entri. Jika memang ada dua paket berbeda dengan kondisi unik atau sengaja dicatat ganda, baru pilih Lanjut Double."
                    }
                }
            }

            section { class: "guide-section",
                h3 { class: "guide-section-title", "Panduan Visual Cepat" }
                p { class: "guide-lead", "Ilustrasi alur sederhana untuk mempermudah pemahaman." }
                h4 { class: "guide-subtitle", "A. Alur Scan & Deteksi Dobel (Pendataan Paket)" }
                p { class: "guide-lead", "Urutan visual saat terjadi duplikasi." }
                div { class: "guide-flow",
                    for (label, sub) in ALUR_DOBEL {
                        div { class: "guide-node",
                            strong { "{label}" }
                            span { "{sub}" }
                        }
                        if label != "4a. Putuskan" {
                            span { class: "guide-arrow", "->" }
                        }
                    }
                }
                div { class: "guide-flow",
                    for (label, sub) in ALUR_NORMAL {
                        div { class: "guide-node",
                            strong { "{label}" }
                            span { "{sub}" }
                        }
                        if label != "4b. Verifikasi & Simpan" {
                            span { class: "guide-arrow", "->" }
                        }
                    }
                }
                h4 { class: "guide-subtitle", "B. Cara Hapus Salah Satu Saat Dobel" }
                p { class: "guide-lead", "Ada dua jalur aman yang tersedia." }
                div { class: "guide-grid-2",
                    for (title, sub, steps) in JALUR_HAPUS {
                        article { class: "card guide-card",
                            h4 { "{title}" }
                            div { class: "guide-card-sub", "{sub}" }
                            ol { class: "guide-list",
                                for step in steps {
                                    li { "{step}" }
                                }
                            }
                        }
                    }
                }
            }

            section { class: "guide-section",
                h3 { class: "guide-section-title", "Tips, Checklist & Catatan" }
                div { class: "guide-grid-3",
                    article { class: "card guide-card",
                        h4 { "Checklist Harian" }
                        div { class: "guide-card-sub", "Cek sebelum tutup sesi" }
                        ul { class: "guide-checklist",
                            for item in CHECKLIST {
                                li {
                                    span { class: "guide-box", "" }
                                    "{item}"
                                }
                            }
                        }
                    }
                    article { class: "card guide-card",
                        h4 { "Tips Cepat" }
                        div { class: "guide-card-sub", "Agar kerja lebih efisien" }
                        ul { class: "guide-list",
                            for item in TIPS {
                                li { "{item}" }
                            }
                        }
                    }
                    article { class: "card guide-card",
                        h4 { "Catatan Desain" }
                        div { class: "guide-card-sub", "Konsistensi REYNAHUB" }
                        ul { class: "guide-list",
                            for item in CATATAN_DESAIN {
                                li { "{item}" }
                            }
                        }
                    }
                }
                div { class: "guide-callout success",
                    strong { "Rekomendasi Utama" }
                    p {
                        "Saat ada keraguan di Pendataan Paket, lebih baik perbaiki lewat modal duplikat (hapus salah satu) atau dari daftar per ekspedisi, ketimbang langsung menekan Lanjut Double tanpa verifikasi."
                    }
                }
                p { class: "guide-footer",
                    "Panduan ini membantu pengoperasian webtools REYNAHUB. Versi: 2026-11-05. Desain mengikuti design system REYNAHUB."
                }
            }
        }
    }
}
