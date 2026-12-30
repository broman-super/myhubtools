# ReynaHub Desktop (Rust + Dioxus 0.7)

Aplikasi desktop Windows untuk seluruh ReynaHub: satu hub dengan 15 tool (sidebar 4 grup +
kartu beranda + pencarian) yang dibangun bertahap. Web `Productive/Project_develop` tetap
React/Vite dan tidak diubah; data/endpoint tetap sama.

## Status tool (Gelombang 1a + 1b)

| Tool | Grup | Status |
|---|---|---|
| Panduan Pengoperasian | Dokumen | Selesai (UI native statis) |
| Meta Insight Dashboard | Analitik | Selesai (impor CSV, KPI, temuan, grafik, tabel, simpan lokal) |
| LATCH Web Link | Dokumen | Selesai (baca/tambah/edit/hapus link & kategori via Supabase + PIN admin) |
| Faktur Penjualan | Dokumen | Selesai (katalog Supabase read-only, hitung PPN/diskon/ongkir, preview & cetak HTML A4) |
| Form Pengajuan DAK | Dokumen | Selesai (form Qardh/Murabahah, kalkulasi cicilan, preview & cetak HTML A4) |
| Resi Generator | Operasional | Selesai (katalog produk tertanam, label 100x150mm, multi-halaman, preview & cetak HTML) |
| Analytic Dashboard | Analitik | Belum (gelombang berikutnya) |
| NWB Analytics | Analitik | Belum (gelombang berikutnya) |
| Pendataan Paket | Operasional | Belum (gelombang berikutnya) |
| Retur Tracker | Operasional | Belum (gelombang berikutnya) |
| SPPD Toolbox | Dokumen | Belum (gelombang berikutnya) |
| PDFM Merger | Dokumen | Belum (gelombang berikutnya) |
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

## Tools gelombang 1b

### Faktur Penjualan
- Form data penjual (default Supersub: nama/alamat/HP, NPWP opsional), data pembeli, nomor faktur otomatis `INV-YYYYMMDD-NNNN` (tanggal WIB + counter harian di `%APPDATA%\ReynaHub\faktur-seq-<YYYYMMDD>.txt`, bisa diedit/Auto), status Terbit/Dibayar, tanggal, jatuh tempo (+14 hari), catatan, ongkir.
- Katalog produk & harga dibaca **read-only** dari Supabase `faktur_produk?select=*&harga=gt.0` memakai URL/anon key yang sama dengan web; saat loading/error tampil status + tombol "Coba lagi", dan item tetap bisa diketik manual (katalog kosong). Tidak ada penulisan ke Supabase.
- Item: produk (datalist katalog atau nama bebas), qty, satuan, harga (otomatis dari katalog; `harga_asli` mengisi diskon %), diskon % (bisa diubah), jumlah; tambah/hapus baris.
- Rumus sama dengan web: `jumlah = round(qty * harga * (1 - diskon/100))`, `subtotal = Σ jumlah`, `PPN 11% = round(subtotal * 11%)`, `total = subtotal + ppn + ongkir` (ongkir negatif jadi 0; diskon 0–100). Diskon otomatis = `(harga_asli - harga) / harga_asli * 100` 1 desimal (5.1% / 14.9%).
- Preview A4 di panel kanan, validasi nomor faktur/pembeli/minimal 1 item/harga > 0, tombol "Simpan PDF / Cetak" mengekspor HTML A4 (semua teks pengguna di-escape) ke `%APPDATA%\ReynaHub\print\Faktur-<no>.html` lalu membuka browser default.
- Simplifikasi: riwayat faktur lokal/cloud (`invoiceHistory`, `faktur_penjualan`), draft otomatis, upload/preset logo kop, bulk edit, dan modal kelola harga belum dibawa. Cetak PDF memakai dialog cetak browser.

### Form Pengajuan DAK
- Form Data Diri Pemohon (nama, entitas, jabatan, no. telp format `08XX-XXXX-XXXX`, alamat), pilihan jenis Qardh / Murabahah, rincian Qardh (nominal, tenor maks 3 bulan, estimasi cicilan) dan Murabahah (nama barang, spesifikasi, harga, margin 8%, total pembiayaan, tenor maks 6 bulan, estimasi cicilan), bagian verifikasi pengelola (rasio Aman/Tidak Aman, rekomendasi Disetujui/Ditolak/Ditunda, catatan), tanggal pengajuan, dan nama penanda tangan.
- Rumus: Qardh `cicilan = nominal / tenor` (maks 3); Murabahah `margin = harga * 8%`, `total = harga + margin`, `cicilan = total / tenor` (maks 6). Tenor kosong/0 dianggap 1; validasi menolak nominal/harga ≤ 0, tenor di luar batas, dan data wajib kosong.
- Preview A4 dan "Cetak / Simpan PDF" mengekspor dokumen HTML A4 (teks pengguna di-escape, kedua bagian Qardh/Murabahah tercetak dengan bagian terpilih terisi) ke `%APPDATA%\ReynaHub\print\Form-DAK-<nama>.html` lalu membuka browser default.
- Simplifikasi: unggah lampiran foto/gambar belum ada (dokumen dicetak tanpa lampiran); `alert` bawaan diganti pesan di dalam aplikasi.

### Resi Generator
- Ekspedisi JNE/POS/J&T/J&T Cargo/Baraka/Ojol dan layanan Reguler/Instant/Next Day/Cargo/Eco. Mode pengirim default terkunci (Supersub) atau reseller manual (nama, HP, alamat).
- Data penerima (nama, HP, alamat, berat), catatan tambahan, dan baris produk dengan datalist pencarian dari katalog `Productive/resi-generator/products.json` yang ditanam di biner (`include_str!`, 390 produk); memilih nama mengisi SKU otomatis, qty bisa diubah, tambah/hapus baris.
- Validasi: nama/alamat penerima wajib, nama/alamat pengirim wajib di mode reseller, minimal 1 produk; nomor HP disaring ke angka, `+`, `-` saat diketik.
- Label HTML 100x150mm mengikuti `buildResiHTML`/`pageHtml` web: potongan halaman pertama 7 produk dan lanjutan 15 produk, header pengirim/penerima/tanggal/berat, tabel produk, catatan, footer; semua teks pengguna di-escape. Preview di panel kanan dan tombol "Preview & Cetak" mengekspor HTML ke `%APPDATA%\ReynaHub\print\Resi-<ekspedisi>-<tanggal>.html` lalu membuka browser.
- Simplifikasi: logo gambar perusahaan/ekspedisi tidak ditanam (memakai teks "SUPERSUB" dan nama ekspedisi seperti fallback web; mode reseller memakai ikon paket SVG); persistensi draft `resiFormState`/tombol "Isi Lagi" belum ada.

## Catatan token & kredensial

`src/config.rs` menyalin nilai publik dari `Productive/Project_develop/src/config.js` dan
`src/supabase.js`: URL project Supabase, anon key (publik, read-only untuk tabel lain; LATCH
memakai RLS-nya sendiri), URL GAS, dan token tulis bersama tim. Token bersama ini tertanam di
klien web publik dan bukan rahasia keamanan; risikonya setara tool web. Jangan menambah secret
baru atau menganggap token ini kontrol akses.

## Non-goal gelombang ini

Tool selain 6 di atas, upload foto/Storage, riwayat faktur cloud, upload logo/lampiran,
template, share link publik, notifikasi OS, multi-window, auto-update, konversi Office, dan
cetak PDF native (tool yang butuh cetak memakai `core::print::print_html` untuk ekspor HTML
lalu buka di browser default).
