# ReynaHub Desktop (Rust + Dioxus 0.7)

Aplikasi desktop Windows untuk seluruh ReynaHub: satu hub dengan 15 tool (sidebar 4 grup +
kartu beranda + pencarian) yang dibangun bertahap. Web `Productive/Project_develop` tetap
React/Vite dan tidak diubah; data/endpoint tetap sama.

## Status tool (Gelombang 1a)

| Tool | Grup | Status |
|---|---|---|
| Panduan Pengoperasian | Dokumen | Selesai (UI native statis) |
| Meta Insight Dashboard | Analitik | Selesai (impor CSV, KPI, temuan, grafik, tabel, simpan lokal) |
| LATCH Web Link | Dokumen | Selesai (baca/tambah/edit/hapus link & kategori via Supabase + PIN admin) |
| Analytic Dashboard | Analitik | Belum (gelombang berikutnya) |
| NWB Analytics | Analitik | Belum (gelombang berikutnya) |
| Resi Generator | Operasional | Belum (gelombang berikutnya) |
| Pendataan Paket | Operasional | Belum (gelombang berikutnya) |
| Retur Tracker | Operasional | Belum (gelombang berikutnya) |
| SPPD Toolbox | Dokumen | Belum (gelombang berikutnya) |
| Faktur Penjualan | Dokumen | Belum (gelombang berikutnya) |
| PDFM Merger | Dokumen | Belum (gelombang berikutnya) |
| Form Pengajuan DAK | Dokumen | Belum (gelombang berikutnya) |
| TaskSpace | Tim | Belum (gelombang berikutnya) |
| RND Roadmap Tracker | Tim | Belum (gelombang berikutnya) |
| Activity Tracker | Tim | Belum (gelombang berikutnya) |

Tool yang belum selesai menampilkan panel "Tool ini belum diimplementasikan di gelombang ini."

## Prasyarat

- Windows 10/11 dengan **WebView2 Runtime** (Microsoft Edge WebView2 Runtime).
- Rust toolchain stable (diuji dengan `rustc 1.100.0`, edition 2021).
- Tidak butuh Dioxus CLI (`dx`); CSS dan font Inter di-embed ke biner lewat asset handler.

## Menjalankan & build

Jalankan dari folder ini:

```powershell
cd Productive/reynahub-desktop
cargo run
```

Catatan toolchain GNU (`x86_64-pc-windows-gnu`): `cargo run` dan exe release membutuhkan
`WebView2Loader.dll` di folder yang sama dengan exe. Bila belum ada, salin dari output build
dependency:

```powershell
# untuk debug (cargo run)
$dll = Get-ChildItem target\debug\build\webview2-com-sys -Recurse -Filter WebView2Loader.dll |
  Where-Object { $_.FullName -match '\\x64\\' } | Select-Object -First 1
Copy-Item $dll.FullName target\debug\

# untuk release
$dll = Get-ChildItem target\release\build\webview2-com-sys -Recurse -Filter WebView2Loader.dll |
  Where-Object { $_.FullName -match '\\x64\\' } | Select-Object -First 1
Copy-Item $dll.FullName target\release\
```

Build release:

```powershell
cargo build --release
```

Hasil build: `Productive/reynahub-desktop/target/release/reynahub-desktop.exe`.
Saat mendistribusikan, salin **exe dan `WebView2Loader.dll`** dalam satu folder (pada toolchain
MSVC DLL ini di-link statis; kombinasi MSVC belum diuji di repo ini). Mesin target tetap
membutuhkan WebView2 Runtime.

Tes:

```powershell
cd Productive/reynahub-desktop
cargo test
cargo check
```

Tes web dari akar repo (memastikan web tidak berubah): `node --test "tests/*.test.js"`.
Unit test desktop tidak melakukan panggilan jaringan dan tidak menulis ke Supabase/GAS produksi.

## Shell & tema

- Jendela "ReynaHub" 1280x820, palet mist (token diselaraskan dengan web), font Inter.
- Toggle tema gelap/terang lewat tombol kanan atas atau hotkey `d`. Pilihan tema hanya
  disimpan di state sesi (reset saat aplikasi dibuka ulang).
- Sidebar 4 grup (Analitik & Insight, Operasional & Logistik, Dokumen & Arsip, Perencanaan &
  Tim) berisi 15 tool; beranda menampilkan pencarian + kartu semua tool.
- `src/tools/mod.rs`: enum `ToolId`, metadata `TOOLS`, `render(tool)` dispatch; tool selesai di
  `src/tools/<tool>.rs`, sisanya placeholder.
- `src/core/`: klien HTTP dengan timeout + pesan error Indonesia, helper tanggal WIB
  (`chrono::FixedOffset` +7), penyimpanan data aplikasi, dan helper cetak HTML
  (`print_html` menulis ke `%APPDATA%\ReynaHub\print\*.html` lalu membuka browser default via
  `cmd /C start` di Windows).

## Tools gelombang 1a

### Panduan Pengoperasian
Port UI native dari `Productive/panduan-pengoperasian/panduan-pengoperasian.html`: prinsip,
alur kerja harian, cara pakai per kategori, troubleshooting, panduan visual duplikat, checklist,
tips, dan catatan desain. Tanpa backend.

### Meta Insight Dashboard
- Impor CSV lewat dialog file native (`rfd`), input path file, atau tempel teks CSV.
- Mendukung judul kolom Inggris & Indonesia (`views`/`tayangan`, `reach`/`jangkauan`,
  `likes`/`suka`, `publish time`/`waktu publikasi` dll), kutip CSV RFC-style, BOM, dan deteksi
  tanggal `M/D/Y` vs `D/M/Y` otomatis (jam AM/PM didukung).
- Kolom wajib: views, reach, likes, publish time. Kolom opsional: post type, akun, caption,
  permalink, shares, saves, comments, follows, duration.
- KPI, temuan otomatis, grafik Views/Reach per postingan, rata-rata per tipe & slot jam
  (Pagi 05–10, Siang 11–14, Sore 15–18, Malam 19–04), komposisi interaksi, serta tabel yang
  bisa diurutkan. Filter akun (checkbox banyak akun) dan filter tipe konten.
- CSV terakhir disimpan ke `%APPDATA%\ReynaHub\meta-last.csv`; tombol "Muat ulang data terakhir"
  memuatnya kembali. Tidak ada data yang dikirim ke jaringan.
- Perbedaan kecil dari web: baris minimal 4 kolom wajib tetap diterima (web mensyaratkan >5
  kolom), tanggal tidak valid dilewati, tautan permalink tidak dibuka dari tabel (hanya
  tooltip), dan garis waktu memakai batang CSS dua warna bertumpuk.

### LATCH Web Link
- Backend yang dipakai web LATCH adalah **Supabase REST** (`latch_links`, `latch_categories`,
  `latch_config`) dengan anon key + RLS; bukan endpoint GAS. Desktop memakai kontrak yang sama
  (`src/tools/latch.rs`): GET link/kategori/config, RPC `latch_login` untuk verifikasi PIN
  admin, lalu tulis dengan header `x-write-token: <PIN>` (POST/PATCH/DELETE), serta RPC
  `latch_click` saat link dibuka.
- Daftar link dikelompokkan per kategori (plus "Tanpa kategori"), bisa difilter per kategori
  dan dicari (judul/URL), diurutkan Terbaru/Populer. Buka link lewat browser default.
- Mode Admin: masuk dengan PIN admin (tidak disimpan ke disk; hilang saat keluar aplikasi),
  tambah/edit/hapus link dan kategori dengan dialog konfirmasi di dalam aplikasi. Tidak ada
  `alert`/`confirm` bawaan browser.
- Simplifikasi: cache offline/demo localStorage web tidak dibawa (butuh jaringan); modal PIN
  kunci per-link (`lock_pin`) hanya ditampilkan sebagai badge "Terkunci" (belum ada dialog
  unlock); import/export CSV, reorder drag, dan undo hapus belum ada; ikon kategori dipilih
  dari nama ikon (tanpa Feather CDN).
- Keamanan PIN: PIN admin adalah kontrol tulis RLS di backend (`latch_can_write`), bukan
  rahasia yang tertanam di aplikasi. Sama seperti web, siapa pun yang tahu PIN dapat menulis.

## Catatan token & kredensial

`src/config.rs` menyalin nilai publik dari `Productive/Project_develop/src/config.js` dan
`src/supabase.js`: URL project Supabase, anon key (publik, read-only untuk tabel lain; LATCH
memakai RLS-nya sendiri), URL GAS, dan token tulis bersama tim. Token bersama ini tertanam di
klien web publik dan bukan rahasia keamanan; risikonya setara tool web. Jangan menambah secret
baru atau menganggap token ini kontrol akses.

## Non-goal gelombang ini

Tool selain 3 di atas, upload foto/Storage, template, share link publik, notifikasi OS,
multi-window, auto-update, konversi Office, dan cetak PDF native (tool yang butuh cetak akan
memakai `core::print::print_html` untuk ekspor HTML lalu buka di browser default).
