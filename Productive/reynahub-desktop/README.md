# ReynaHub Desktop (Rust + Dioxus 0.7)

Aplikasi desktop Windows untuk seluruh ReynaHub: satu hub dengan 15 tool (sidebar 4 grup +
kartu beranda + pencarian) yang dibangun bertahap. Web `Productive/Project_develop` tetap
React/Vite dan tidak diubah; data/endpoint tetap sama.

## Status tool (Gelombang 1a + 1b + 2a + 2b + 3a + 3b — 15/15 selesai)

| Tool | Grup | Status |
|---|---|---|
| Panduan Pengoperasian | Dokumen | Selesai (UI native statis) |
| Meta Insight Dashboard | Analitik | Selesai (impor CSV, KPI, temuan, grafik, tabel, simpan lokal) |
| LATCH Web Link | Dokumen | Selesai (baca/tambah/edit/hapus link & kategori via Supabase + PIN admin) |
| Faktur Penjualan | Dokumen | Selesai (katalog Supabase read-only, hitung PPN/diskon/ongkir, preview & cetak HTML A4) |
| Form Pengajuan DAK | Dokumen | Selesai (form Qardh/Murabahah, kalkulasi cicilan, preview & cetak HTML A4) |
| Resi Generator | Operasional | Selesai (katalog produk tertanam, label 100x150mm, multi-halaman, preview & cetak HTML) |
| Retur Tracker | Operasional | Selesai (scan + auto-deteksi ekspedisi, staging, kirim batch Supabase, riwayat + status Valid/Error) |
| Pendataan Paket | Operasional | Selesai (scan + pengenal resi, cek dobel sesi/database, simpan via GAS, riwayat + detail + cetak HTML) |
| RND Roadmap Tracker | Tim | Selesai (dashboard, detail milestone/checklist, timeline, CRUD proyek, auto-save GAS) |
| Analytic Dashboard | Analitik | Selesai (RPC `rekap_dashboard` read-only: rentang tanggal + pembanding, KPI, produk, kategori, tren; tanpa impor/AI/ekspor/cetak) |
| NWB Analytics | Analitik | Selesai (gerbang password + GET Edge Function `nwb-api`, ringkasan KPI/alur/produk/marketplace read-only; tanpa impor/ubah HPP/simpan cloud) |
| SPPD Toolbox | Dokumen | Selesai (lokal `sppd.json`: event, SPPD, budget, pengeluaran, transport read-only, checklist, ekspor ringkasan HTML; tanpa sinkron cloud) |
| PDFM Merger | Dokumen | Selesai (gabung PDF lokal via `lopdf`: pilih file, urutkan, simpan; tanpa split/stamp/crop/N-up/annotate/compress/Office/parser label) |
| TaskSpace | Tim | Selesai (baca kalender GAS, agenda task/campaign/event/reminder, filter/cari/rentang tanggal, CRUD task; event/reminder baca + hapus; tanpa bulan/timeline/share/cetak/undo/repeat) |
| Activity Tracker | Tim | Selesai (login GAS, input aktivitas, riwayat + koreksi/hapus, ringkasan; tanpa AI Auditor/Gemini) |

Semua 15 tool sudah diimplementasikan; tidak ada placeholder tersisa.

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

## Tools gelombang 2a

### Retur Tracker
- Backend sama dengan web `Productive/retur-track/retur-track.html`: REST Supabase langsung
  (`retur_expeditions` untuk daftar ekspedisi tambahan, `retur_tracking` untuk riwayat),
  baca dengan anon key dan tulis (POST batch / PATCH status) dengan header
  `x-write-token` (RLS `public.has_write_key()`).
- Daftar ekspedisi default (`EXP_DEFAULTS`) selalu menang; tabel hanya menambah ekspedisi
  baru. Auto-deteksi memakai regex (regex invalid dilewati aman), lalu fallback exact match /
  prefix-learning dari riwayat seperti web.
- Scan/input resi (huruf besar, duplikat staging ditolak), pilih operator Salsa/Nesa, ubah
  ekspedisi per baris atau ketik manual untuk UNKNOWN, filter staging, hapus baris, konfirmasi
  kirim batch inline (tanpa `alert`/`confirm` browser).
- Riwayat dikelompokkan per tanggal (label Indonesia) dengan filter Semua/Hari Ini/7 Hari/
  30 Hari, pencarian resi/ekspedisi/operator, hitungan Pending, dan tombol Valid/Error
  (klik ulang mengembalikan ke Pending; update lewat PATCH by `id`).
- Tanggal/jam scan dan payload batch memakai zona WIB.
- Simplifikasi: suara blip/flash baris dan toast bawaan web tidak dibawa; pemuatan riwayat
  menampilkan state loading/error dengan tombol "Coba lagi"/"Muat ulang", bukan badge koneksi
  terpisah; salin resi ke clipboard belum ada (teks resi tetap bisa diseleksi).

### Pendataan Paket (Outbound)
- Baca riwayat/detail dari Supabase `outbond_paket` (anon, read-only) dengan paginasi 1000
  baris; tulis batch `simpanDataGudang` lewat bridge GAS khusus outbound (`OUTBOUND_GAS_URL`
  di `src/config.rs`, `POST text/plain;charset=utf-8`, payload
  `[waktu, id_penginputan, resi, kurir]`, tanpa token tambahan seperti web).
- Scanner: input resi (huruf besar), setelan **Pengenal Resi** (kode A-Z/0-9 maks 5, posisi
  depan/akhir, aktif/nonaktif, pratinjau) disimpan per perangkat di
  `%APPDATA%\ReynaHub\outbound-pengenal.json`; ejaan mengikuti `terapkanPengenal_` web
  (tidak memotong bila kode tidak cocok, hasil kosong, atau nonaktif).
- Deteksi kurir sama dengan web (POS Indonesia, Shopee Express, JNE, ID Express, J&T,
  SiCepat, Lainnya). Resi dobel di sesi tidak ditambahkan ke rekap, dihitung di panel
  "Resi Double", dan dapat dihapus dari sesi/diabaikan; cek dobel database tanpa batas hari
  dilakukan per 100 resi lewat filter PostgREST `resi=in.(...)`.
- Rekap sesi per kurir, detail resi per kurir dengan pencarian dan hapus (konfirmasi inline),
  simpan & reset dengan konfirmasi normal atau konfirmasi duplikat (Periksa Kembali / Hapus
  Duplikat Sesi / Lanjut Double), serta peringatan eksplisit bila cek database gagal.
- Cetak memakai ekspor HTML ke `%APPDATA%\ReynaHub\print\` lalu buka browser default: Surat
  Jalan A3 (semua atau per kurir) dan Rekap Harian termal 100x150mm; semua teks pengguna
  di-escape.
- Riwayat grouped per `id_penginputan` (paginasi 50 sesi), pencarian global resi/ekspedisi/ID
  sesi, detail per sesi dengan pencarian, dan tombol Muat ulang/Coba lagi.
- Simplifikasi: bunyi dobel WebAudio dan auto-fokus paksa kolom scan tidak dibawa (fokus
  memakai atribut autofocus); pencetakan rekap riwayat sesi lama belum ada (cetak tersedia
  untuk sesi scanner aktif); penghapusan/reset baris database tidak didukung karena kontrak
  backend hanya insert (tanpa policy delete client).

### RND Roadmap Tracker
- Logika dan UI RND dipindahkan dari implementasi awal (dulu crate standalone, kini dihapus) ke
  `src/tools/rnd/` (model, tree, api, state, timeline, ui) tanpa mengubah backend:
  baca Supabase `rnd_roadmap`, tulis baris dirty lewat bridge GAS `action: "sync"` dengan
  token tim; field asing (`evaluations`, `photoUrl`, `history`, `autoStatus`, dll.) tetap
  dibawa lewat `extra` agar round-trip utuh.
- Fitur: dashboard ringkasan (total/aktif/selesai/at-risk), daftar proyek + pencarian
  nama/kode + filter status + toggle arsip, form proyek baru/edit, detail proyek, milestone
  bertingkat (tambah/edit/hapus/sub-tahapan), checklist (tambah/edit/toggle/hapus), timeline,
  soft-delete proyek ke sampah, status efektif + WIB.
- Auto-save: debounce 400 ms, kirim hanya baris dirty, status `Menyimpan…` → `Tersimpan`
  (3 detik) atau `Gagal simpan` + tombol Coba lagi; retry otomatis maksimal 3× jeda 2,5 detik.
- Simplifikasi di dalam hub: guard tutup jendela standalone (dialog Simpan & Keluar /
  Buang Perubahan) tidak dipasang karena jendela dimiliki shell hub; perubahan tetap
  tersimpan otomatis selama aplikasi terbuka dan status simpan tampil di atas modul. Bila
  aplikasi ditutup sebelum antrean selesai, perubahan yang belum terkirim tidak dipulihkan.
  Tema gelap/terang memakai toggle shell hub, bukan hotkey `d` milik standalone.

## Tools gelombang 2b

### Activity Tracker
- Endpoint GAS Activity Tracker sama dengan web `Productive/activity-tracker/assets/config.js`
  (`ACTIVITY_GAS_URL` di `src/config.rs`; berbeda dari `GAS_URL` bersama), kontrak
  `POST text/plain;charset=utf-8` berisi JSON `{ action, ... }` dengan redirect diikuti dan
  timeout 30 detik.
- Layar login: username (dengan saran daftar karyawan dari `getUsersList`, tetap bisa diketik
  manual bila daftar gagal dimuat) + password; verifikasi lewat `checkLogin`. Sesi hanya di
  memori (hilang saat keluar/aplikasi ditutup); password tidak disimpan ke disk, tidak dicatat,
  dan dikosongkan dari form setelah percobaan login. Tombol Keluar tersedia di header.
- Form input mengikuti field web: tanggal (WIB, wajib, tidak boleh masa depan, maksimal 30 hari
  ke belakang), bidang/divisi (`Manajemen`, `Sales/CS`, `Marketing/Kreatif`, `Operasional`,
  `Keuangan/Admin`, `R&D`, dengan keterangan di bawah pilihan), tipe (`Utama (Core)`,
  `Rutin (Support)`, `Ad-hoc (Mendadak)`, `Luar Divisi (Cross)`), beban (`Ringan`, `Sedang`,
  `Tinggi`), deskripsi, mulai/selesai (`HH:MM`, selesai harus lebih lambat), output. Payload
  `submitActivity` sama dengan web (`data.name`, `tanggal`, `kategori`, `tipe`, `beban`,
  `deskripsi`, `mulai`, `selesai`, `output`).
- Riwayat memakai `getUserActivities` per rentang tanggal (default hari ini) dengan state
  memuat/gagal + Coba lagi, menampilkan durasi (`HH:MM - HH:MM`), output, serta koreksi
  (`editActivity`) dan hapus (`deleteActivity`) dengan konfirmasi di dalam aplikasi. Ringkasan
  lokal menghitung jumlah aktivitas, total durasi, dan kategori terbanyak dari data riwayat.
- Simplifikasi jujur: **tanpa AI Auditor/Gemini** (tidak ada input API key), tanpa tab SPV
  (beban kerja/audit), tanpa template aktivitas, salin dari kemarin, pengingat harian, ekspor
  CSV, `getDayDuration` server, atau deteksi overlap lintas user. Daftar pengguna hanya saran;
  nama pengguna tetap dikirim apa adanya ke `checkLogin`.

### SPPD Toolbox
- Penyimpanan **lokal saja**: `%APPDATA%\ReynaHub\sppd.json` (bukan GAS/Supabase; tidak ada
  sinkron cloud atau upload bukti Drive). Struktur JSON mengikuti store web
  `sppd_toolbox_db_v2` / hasil "Backup ke File": kunci `events`, `sppd`, `transports`,
  `products`, `eventProducts`, `sales`, `expenses`, `milestones`, `kasAdj`, `danaCair`,
  `prepItems`, `checklistTemplates`, `checklistItems`, `itemCats`, `itemTemplates`, `settings`.
  Tabel yang belum diedit desktop (`transports`, `products`, `eventProducts`, `sales`,
  `milestones`, `kasAdj`, `danaCair`, `prepItems`, `itemCats`, `itemTemplates`, `settings`,
  field asing seperti `sppdWizard`) dipertahankan apa adanya saat round-trip. File rusak tidak
  ditimpa: tampil pesan error dan tombol Muat ulang. Template checklist bawaan 24 item sama
  dengan `builtinChecklist()` web, dan item checklist dilengkapi otomatis per event seperti
  `load()` web.
- Daftar event: buat/edit/hapus event (nama, kota/lokasi, jenis tugas, peran PIC, tanggal
  berangkat/mulai, tanggal pulang/selesai, status Draft/Diajukan/Berjalan/Disetujui/Selesai/
  Dibatalkan, catatan). Hapus event ikut menghapus data turunannya seperti `deleteEvent` web.
  Kartu event menampilkan status, checklist selesai/total, total pengeluaran, dan saldo.
- Detail event: header + ekspor **Ringkasan HTML** (semua teks pengguna di-escape) lewat
  `core::print::print_html` ke `%APPDATA%\ReynaHub\print\Ringkasan-SPPD-*.html` lalu dibuka di
  browser. Ringkasan: identitas event & SPPD, kartu Dana Awal/Alokasi Budget/Penjualan/
  Penyesuaian Kas/Transport/Pengeluaran/Saldo, rincian budget, transport, pengeluaran, dan
  checklist. Saldo mengikuti rumus web: `danaAwal + penjualan + kasAdj - transport -
  pengeluaran` (penjualan/kasAdj dibaca dari data web yang dipertahankan).
- SPPD & Perjalanan: No. Surat SPPD, status SPPD (Draft/Diajukan/Disetujui/Selesai), Dana Awal.
  Rincian Alokasi Budget: tambah/hapus baris komponen `BUDGET_POS` (8 komponen), alokasi, dan
  wallet (`Bank`, `QRIS`, `Kas`, `E-Money`; komponen `E-Money` otomatis ke wallet E-Money).
  Transport hanya ringkasan read-only (dari `transports` yang ada; tanggal, leg, rute, mode,
  biaya) dan ikut dijumlahkan ke total/saldo.
- Pengeluaran: tambah/edit/hapus (kategori `Penginapan`, `Konsumsi`, `Operasional`, `Uang Saku`,
  `Kas Kecil`, `BBM & Tol`, `Lainnya`; tanggal; deskripsi; jumlah; wallet) dengan validasi
  jumlah > 0 dan tanggal valid; field `buktiDriveId`/`buktiLink` dipertahankan saat edit tapi
  belum ada unggah bukti. Total manual dan total gabungan transport otomatis.
- Checklist: centang/batal per event (status `todo`/`selesai` + `updatedAt`), tambah item,
  ubah nama, dan hapus item. Mengikuti model web, nama item adalah `checklistTemplates`
  bersama semua event dan status disimpan di `checklistItems` per event; menambah item membuat
  template baru + item untuk semua event, mengubah nama mengubah template bersama, dan
  menghapus item menghapus template + seluruh item terkait (dijelaskan di dialog konfirmasi).
- Simplifikasi jujur: tanpa sinkron GAS/Supabase, tanpa form Master Produk/penjualan/produk
  dibawa/item persiapan/milestone/penyesuaian kas/dana cair (data tersebut tetap dibawa di JSON
  bila berasal dari web), tanpa form transport baru, tanpa wizard 6 langkah SPPD atau cetak form
  resmi "Pengajuan Biaya Perjalanan Dinas", tanpa unggah bukti foto/Drive, dan tanpa rekap
  global lintas event selain ringkasan per event.

## Tools gelombang 3a

### TaskSpace (Planner)
- Backend GAS sama dengan web `Productive/planner/taskschedule.html` (`PLANNER_GAS_URL` di
  `src/config.rs`, berbeda dari `GAS_URL` bersama); baca utama `POST text/plain` JSON
  `{action:"getCalendarData"}` (tanpa token, seperti web) dengan fallback `GET ?action=getTasks`
  bila gagal. Tulis memakai `POST text/plain` `{action, data, token: WRITE_TOKEN}` (`saveTask`,
  `deleteTask`, `deleteCalendarItem`), sama dengan `KEY_WRITE_VALUE` web.
- Normalisasi baris sheet mengikuti web: judul dari `title`/`nama`, tanggal dari
  `date`/`mulai`/`tanggal`, akhir dari `enddate`/`endDate`/`selesai`, deskripsi dari
  `deskripsi`/`description`, warna dari `color`/`warna` (alias `var(--platform-*)`), dan
  deteksi campaign (`type`/`tipe`/`tag` channel/prefix `IG |`, `WA |`, dst.). Tanggal ISO
  dikonversi ke `YYYY-MM-DD` WIB. Event/campaign/reminder yang tanggal akhirnya lewat
  otomatis dianggap Selesai saat dimuat (tidak menulis balik ke sheet), sama seperti web.
- UI: ringkasan jumlah Task/Campaign/Event/Reminder/Tertunda/Selesai/Terlambat, daftar agenda
  gabungan terurut tanggal dengan badge tipe/prioritas/status/tag, pencarian (judul, deskripsi,
  tag), filter tipe, filter status (Semua/Tertunda/Selesai), filter rentang tanggal
  Dari/Sampai, muat ulang, state memuat/gagal + Coba lagi.
- CRUD task: tambah task (judul, tanggal mulai, tanggal berakhir, prioritas, tag, deskripsi,
  selesai), ubah task/campaign, tandai selesai/buka kembali (optimistis dengan rollback bila
  gagal), hapus task/campaign/event/reminder dengan konfirmasi di dalam aplikasi. Payload
  `saveTask` mengirim pasangan field Inggris & Indonesia seperti web (`title`/`nama`,
  `date`/`mulai`, `enddate`/`selesai`, `description`/`deskripsi`, `color`/`warna`,
  `type`/`tipe`) dan mempertahankan `subtasks`/`urutan` yang ada.
- Simplifikasi jujur: **tanpa** tampilan kalender bulanan/mingguan/timeline, share link,
  cetak, undo, aksi massal, tunda overdue/hari libur, ulangi, subtask editor, atau rangkaian
  campaign otomatis; **tidak ada tambah/ubah Event atau Reminder** (hanya baca + hapus);
  komentar/prioritas/warna tidak bisa diubah untuk Event/Reminder. Cache offline localStorage
  web tidak dibawa. Bila `getCalendarData` gagal dan fallback `getTasks` berhasil, event dan
  reminder tidak ikut termuat (hanya task) sampai koneksi pulih.

### PDFM Merger
- Penggabungan PDF lokal murni Rust dengan crate `lopdf` (`src/tools/pdf_merger.rs`):
  pilih beberapa file lewat dialog native (`rfd`) atau ketik path, daftar urut dengan
  Naik/Turun/Hapus/Kosongkan, validasi tiap file saat ditambahkan (PDF rusak, kosong,
  terenkripsi, atau tanpa halaman ditolak dengan pesan Indonesia), lalu "Gabung & Simpan PDF"
  memilih lokasi lewat dialog Simpan dan menulis hasil via `std::fs::write`.
- Halaman disalin berurutan apa adanya (konten, resource, MediaBox/CropBox/Rotate
  diwariskan ke halaman bila perlu), metadata Info dokumen pertama dipertahankan dengan
  `Producer` diperbarui. Hasil menampilkan jumlah halaman, ukuran file, dan path simpan.
- Non-goal: tanpa split, stamp, crop, N-up, anotasi, kompresi, parser label/resi, deteksi
  duplikat, merge per kurir, ekspor CSV, dan tanpa konversi Office ↔ PDF (LibreOffice WASM);
  hanya penggabungan inti.

## Tools gelombang 3b

### Analytic Dashboard
- Backend sama dengan web `Productive/analytic/Analytic.html`: project Supabase Analytic
  terpisah (`ANALYTIC_SUPABASE_URL` / `ANALYTIC_SUPABASE_ANON_KEY` di `src/config.rs`, anon
  read-only) dan RPC `POST /rest/v1/rpc/rekap_dashboard` dengan header `apikey` +
  `Authorization: Bearer` + `Content-Type: application/json`. Payload persis web:
  `p_start`, `p_end`, `p_start_lalu`, `p_end_lalu`, `p_kat_filter`, `p_pel_filter`.
- Filter: tanggal mulai/akhir (default bulan berjalan penuh WIB, validasi `YYYY-MM-DD` dan
  mulai ≤ akhir), mode pembanding Rolling N hari / Bulan sebelumnya (clamp akhir bulan, mis.
  31 Mar → 28/29 Feb; rolling N hari tepat sebelum rentang), serta filter kategori teks
  (kosong = `ALL`, di-uppercase seperti data backend). Tombol "Tampilkan Rekap" dan "Bulan
  Berjalan"; state memuat/gagal + "Coba lagi".
- Tampilan dari respons RPC dinormalisasi (`{...}`, `[ {...} ]`, atau
  `[ {"rekap_dashboard": {...}} ]`) lalu dipetakan seperti `terapkanRekapSupabase`: KPI
  omzet bersih/kotor, transaksi, laba bersih + margin, retur + loss rate, HPP/gross profit,
  biaya operasional + rasio, target + pencapaian, beserta pembanding periode lalu dan
  delta; peringatan HPP kosong (`sales > 0`, `qty > 0`, `cogs = 0`); tabel Top Produk
  (qty, omzet, retur qty/nilai, laba kotor); bar Omzet per Kategori + pembanding bila ada;
  tabel Tren Penjualan (maks 31 titik terakhir); bar hari terkuat (`rekapHari`) dan Top
  Kontributor; info order terakhir, omzet baru/lama.
- Non-goal jujur: **read-only tanpa impor Excel, edit tabel biaya/HPP, upload data,
  AI/Gemini, ekspor Excel/CSV, cetak/PDF, target edit, chart interaktif penuh/DataTables,
  modal detail pelanggan/basket/RFM, atau cache offline localStorage**. Data selalu diambil
  langsung dari RPC saat rentang diterapkan.

### NWB Analytics
- Gerbang password: pengguna memasukkan password akses workspace. Password hanya dikirim
  lewat HTTPS pada header `x-nwb-password` ke Edge Function `nwb-api`
  (`NWB_FUNCTION_URL` + `/nwb-api`, plus `apikey` dan `Authorization: Bearer
  NWB_PUBLISHABLE_KEY` dari `cloud-config.js` web); password tidak ditulis ke disk/log,
  dikosongkan dari form setelah permintaan, dan tidak disimpan lintas sesi. Password
  salah (HTTP 401/403) menampilkan pesan jelas; error jaringan/HTTP/JSON ditampilkan dengan
  tombol coba lagi lewat form; tombol "Kunci / Keluar" mengosongkan workspace dan kembali
  ke gerbang.
- Parsing & validasi respons mengikuti `cloud.js` web (`ok !== false`, workspace V2:
  `version === 2`, `orders` array valid dengan `key`/`id`/`created.day`/`items`/`amount`
  finite, key unik, `config.hpp` & `config.mapping` ada) dengan pesan
  "Isi ruang kerja tidak sesuai format V2". Metadata: `updated_at`, `bytes`, `origin`,
  jumlah riwayat impor & diagnostik, jumlah pesanan, rentang tanggal order.
- Ringkasan read-only diport dari mesin `engine.js` V2: metrik pesanan unik, aktif,
  selesai, batal, dibayar, retur aktif, pembayaran semua status/tidak batal/net,
  pengembalian dana (aktif vs batal), unit bersih, pendapatan penjual (harga awal − diskon
  penjual − voucher − refund, min 0), HPP (fixed atau riwayat tanggal efektif), biaya
  layanan per platform, kemasan & biaya lain, perkiraan laba + kelengkapan HPP; funnel
  pesanan (batal awal/pengiriman, retur, pending, berhasil); ringkasan produk per SKU
  dengan mapping SKU mana pun (`mapping`), qty/retur/pendapatan/cakupan HPP/laba; bar
  marketplace dan tabel status pesanan.
- Non-goal jujur: **tanpa impor XLSX/CSV, ganti/gabung data, edit HPP/pengaturan/SKU
  mapping, simpan cloud (PUT), cadangan/restore JSON, ekspor XLSX/CSV, pencarian/filter
  tanggal/SKU/metode pembayaran lanjutan, 14 halaman penuh web (pelanggan, pengiriman,
  wilayah, kanal, laporan cetak), chart SVG interaktif, atau cache IndexedDB/localStorage
  password**. Desktop hanya menampilkan ringkasan core dari snapshot workspace terakhir.

## Catatan token & kredensial

`src/config.rs` menyalin nilai publik dari `Productive/Project_develop/src/config.js` dan
`src/supabase.js`: URL project Supabase, anon key (publik, read-only untuk tabel lain; LATCH
dan Retur Tracker memakai RLS-nya sendiri), URL GAS bersama, URL bridge GAS khusus Pendataan
Paket (`OUTBOUND_GAS_URL`), URL Web App GAS Activity Tracker (`ACTIVITY_GAS_URL`, dari
`assets/config.js` Activity Tracker), URL Web App GAS TaskSpace/Planner
(`PLANNER_GAS_URL`, dari `taskschedule.html`), project Supabase Analytic terpisah
(`ANALYTIC_SUPABASE_URL` + `ANALYTIC_SUPABASE_ANON_KEY` dari `Analytic.html`), Edge Function
NWB Analytics (`NWB_FUNCTION_URL` + `NWB_PUBLISHABLE_KEY` publishable dari
`nwb-analytics/js/cloud-config.js`; data tetap dilindungi password akses), dan token tulis
bersama tim. Token bersama ini tertanam di klien
web publik dan bukan rahasia keamanan; risikonya setara tool web. Jangan menambah secret baru
atau menganggap token ini kontrol akses.

## Non-goal gelombang ini

Semua 15 tool sudah tersedia dalam cakupan Core. Di luar cakupan: impor/ekspor/ubah data di Analytic & NWB (keduanya read-only), sinkron cloud SPPD Toolbox, AI Auditor Activity Tracker, upload foto/Storage, riwayat faktur cloud, upload logo/lampiran, template, share link publik, notifikasi OS, multi-window, auto-update, konversi Office, fitur PDF lanjutan (split/stamp/crop/N-up/annotate/compress/parser label), kalender/timeline/share/cetak/undo/repeat TaskSpace, dan cetak PDF native (tool yang butuh cetak memakai `core::print::print_html` untuk ekspor HTML lalu buka di browser default).
