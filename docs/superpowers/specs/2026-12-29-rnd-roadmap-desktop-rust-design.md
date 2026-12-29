# RND Roadmap Desktop (Rust/Dioxus) — Design

Tanggal: 2026-12-29
Status: menunggu persetujuan user

## 1. Intent & alasan

User ingin **dua ekosistem** untuk RND Roadmap Tracker yang berbagi data yang sama:

1. **Web** — `Productive/Project_develop` (React/Vite, satu file `dist/index.html`, rute hub `#productive/rnd-roadmap`) **tetap seperti sekarang, tidak disentuh**.
2. **Aplikasi desktop PC (Windows)** — UI dan logika ditulis ulang di **Rust** dengan **Dioxus desktop**, bukan membungkus webview berisi React.

Alasan: punya aplikasi desktop Rust sungguhan yang hidup berdampingan dengan web, memakai backend yang sama tanpa migrasi data.

## 2. Goals & non-goals

**Goals (versi pertama = Core CRUD):**
- Baca proyek dari Supabase `rnd_roadmap` (anon, read-only) — urutan `updated_at desc`.
- Dashboard sederhana: daftar proyek + ringkasan status/total milestone/checklist selesai; pencarian nama/kode; filter status/arsip.
- Detail proyek: info proyek, daftar milestone bertingkat (sub-milestone) + checklist, timeline read-only (bar per milestone bertanggal + garis "Hari ini").
- CRUD proyek: tambah, edit (nama, kode, kategori, deskripsi, status, prioritas, tag, tanggal mulai, target rilis, arsip), **hapus = soft-delete** (`trashedAt` diisi; proyek hilang dari daftar/angka/pencarian desktop dan bisa dipulihkan lewat Trash di web). Tidak ada hard-delete di desktop; proyek ber-`trashedAt` disembunyikan tapi datanya tetap utuh.
- CRUD milestone: tambah/edit/hapus (judul, deskripsi, status, target date), termasuk sub-milestone.
- CRUD checklist item: tambah/edit/hapus, toggle selesai (`isCompleted`, `completedAt`).
- Tulis lewat bridge GAS yang sama (`POST text/plain` body `{action:"sync", token, payload:{rows, deletes}}`), auto-save debounce ±400 ms + status (`Menyimpan…`/`Tersimpan`/`Gagal simpan` + retry 3×), tanpa klik ganda. **Hanya baris proyek yang berubah** yang dikirim di `rows` (bukan seluruh tabel) + `deletes` terkait dalam batch yang sama; ID yang berubah diakumulasi selama debounce/retry. Ini mencegah edit desktop ke proyek A menimpa edit web ke proyek B; konflik pada proyek yang sama tetap "simpanan terakhir menang".
- **Status tampilan menghormati `autoStatus`**: bila `autoStatus: true`, badge/filter/ringkasan memakai status efektif yang dihitung dari milestone seperti `effectiveStatus()` web (tanpa menulis balik ke data). Pengaturan auto-status di form tetap non-goal.
- **Guard tutup jendela**: bila ada perubahan belum tersimpan (debounce/`saving`/`error`), tutup jendela memunculkan dialog **Simpan & Keluar / Buang Perubahan / Batal**. `Simpan & Keluar` menunggu sync selesai; kalau jaringan gagal, dialog menjelaskan dan pengguna bisa memilih tetap di aplikasi atau buang eksplisit.
- **Kompatibilitas data 100%**: field JSON yang tidak diedit desktop (mis. `evaluations`, `photoUrl`, `history`, `effectiveStatus` flag, `children` dalam, dsb.) harus dipertahankan utuh saat round-trip.

**Non-goals (ditunda ke iterasi berikutnya):**
- Template, duplikasi proyek, salin checklist, UI pengaturan auto-status, notifikasi/badge, log aktivitas/komentar, ringkasan mingguan, ekspor CSV/PDF, cetak, upload/kompres foto, editor evaluasi Go/No-Go, UI arsip/trash (pulihkan proyek terhapus lewat web; arsip hanya field yang bisa diedit), share link, import/export, hard-delete/hapus foto Storage.
- Mode offline-first, multi-device conflict resolution (tetap "simpanan terakhir menang" seperti web), lintas OS (target Windows dulu), mengganti/menyentuh `desktop/` Electron yang sudah ada.

## 3. Constraints

- Backend tidak diubah: Supabase project `iyraamxkrygtzsqkvnqz`, tabel `rnd_roadmap` (`id text`, `data jsonb`, `updated_at`), GAS bridge `gas/rndtracker.gs` (write token sama dengan web, ditanam di config client seperti web).
- Data shape mengikuti `data` blob web (lihat `seedData()` di `App.jsx`): proyek `{id,name,code,category,description,status,priority,tags,startDate,targetReleaseDate,archived,milestones[]}`; milestone `{id,title,description,status,targetDate,completedAt,checklist[],evaluations[],children[]}`; checklist `{id,title,notes,isCompleted,completedAt,photoUrl,hasPhoto}`.
- Lokasi kode baru: `Productive/rnd-roadmap-desktop/` (kebab-case), terpisah dari `Productive/Project_develop/`.
- Tanpa menambah beban build ke hub: GitHub Pages tetap menyajikan tool web; crate Rust tidak ikut di-deploy ke hub.
- Tanggal `YYYY-MM-DD`, penilaian tanggal lokal WIB (`chrono::Local`), teks UI Indonesia tanpa emoji.
- Semua teks UI Indonesia; tidak pakai data produksi untuk menulis saat development (uji tulis hanya ke data uji yang disetujui/dimock).
- Jangan hardcode secret baru; token tulis mengikuti nilai yang sudah publik di web (`src/supabase.js`).

## 4. Approaches yang dipertimbangkan & dipilih

- **A. Tauri membungkus React yang sudah ada** — cepat, tetapi UI tetap React/HTML; bukan ekosistem Rust. Ditolak user.
- **B. Pure Rust UI dengan Dioxus desktop** — UI/komponen/state di Rust, tampilan mirip web (token mist: biru, Inter, radius 10px) memakai CSS custom properties; backend sama. **Dipilih user.**
- **C. egui/iced native widgets** — paling native, tapi harus menulis ulang semua layout/tabel/timeline/dialog tanpa CSS; risiko tampilan jauh dari web. Tidak dipilih.

Cakupan: **Core CRUD** dipilih user (bukan read-only, bukan paritas penuh).

## 5. Desain

### 5.1 Struktur crate
```
Productive/rnd-roadmap-desktop/
├── Cargo.toml
├── Dioxus.toml (jika diperlukan Dioxus CLI)
├── README.md
├── assets/
│   ├── main.css        # token mist + komponen (tombol, kartu, input, dialog, badge, timeline)
│   └── fonts/          # Inter variable (disalin dari @fontsource-variable/inter di Project_develop)
└── src/
    ├── main.rs         # entry Dioxus desktop, launch window
    ├── config.rs       # URL Supabase, anon key, GAS URL, write token (default sama dengan web)
    ├── model.rs        # structs serde (Project, Milestone, ChecklistItem) + field passthrough
    ├── tree.rs         # operasi pohon murni: map/find/remove/flatten/insert
    ├── api.rs          # load_projects (GET) + sync (POST GAS text/plain)
    ├── state.rs        # state app, antrean simpan (debounce/retry), operasi CRUD
    ├── timeline.rs     # kalkulasi posisi bar timeline (murni, bisa diuji)
    └── ui/
        ├── mod.rs      # App shell, routing view Dashboard/Detail, toast/status simpan
        ├── dashboard.rs
        ├── detail.rs
        ├── milestone_form.rs  # dialog form milestone/checklist
        └── timeline.rs
```
Nama crate/bin: `rnd-roadmap-desktop`.

### 5.2 Data & serde
- `Project`/`Milestone`/`ChecklistItem` memakai `#[serde(default)]` + `#[serde(flatten)] extra: serde_json::Map<String, Value>` agar field yang tidak dikenal tidak hilang saat serialize balik.
- Field yang tidak diedit desktop tetap dibawa di `extra` (mis. `evaluations`, `photoUrl`, `history`, `autoStatus`, `children` ditangani struct Milestone sendiri).
- ID baru: `id-<millis>-<n>` (atau UUID v4 tanpa dependency tambahan; pilih `uuid` crate bila sudah dependency Dioxus? jika tidak, pakai timestamp+counter). Unik terhadap data server.
- `completedAt`: saat status milestone/checklist diubah menjadi selesai isi `YYYY-MM-DD`, saat dibuka kembali `null`.

### 5.3 Backend (api.rs)
- `load_projects()`: GET `<SUPABASE_URL>/rest/v1/rnd_roadmap?select=id,data,updated_at&order=updated_at.desc` header `apikey` + `Authorization: Bearer <anon>`; mapping `{data,updated_at}` → Project; error → pesan UI "Gagal memuat data roadmap (status)". Respons `Array` atau `data` bisa array 1 elemen (seperti `supabase.js`).
- `sync(rows, deletes)`: POST `<GAS_URL>` `Content-Type: text/plain;charset=utf-8` body JSON `{ action: "sync", token: <token>, payload: { rows: [{id, data}], deletes } }`; anggap sukses bila HTTP 2xx dan JSON tidak `success:false`.
- HTTP client: `reqwest` (features json, rustls-tls agar tidak butuh OpenSSL di Windows) + `tokio` (Dioxus desktop sudah async runtime; gunakan spawn).
- Simpan: debounce 400 ms setelah perubahan, status `saving` → `saved`/`error`; jika gagal retry maksimal 3× jeda 2,5 dtk; perubahan baru selama simpan masuk antrean berikutnya; saat sukses status disimpan hilang setelah 3 dtk. Tidak ada double-submit.
- Antrean simpan melacak `dirty_ids: HashSet<String>` dan `pending_deletes: Vec<String>`; batch `rows` hanya berisi proyek dengan id di `dirty_ids` (data terbaru dari state), lalu keduanya dikosongkan setelah sukses. Jika perubahan terjadi saat request berjalan, id baru masuk antrean berikutnya (tidak hilang).

### 5.4 UI
- Tema mist meniru web: token `--background`, `--foreground`, `--card`, `--primary` (biru), `--destructive`, `--success`, `--warning`, `--border`, radius; dark mode default light + toggle (hotkey `d`) disimpan di localStorage? Dioxus desktop webview mendukung localStorage via `web_sys`/`dioxus-sdk`; minimal: tema disimpan di `%APPDATA%/rnd-roadmap-desktop` lewat file JSON atau `localStorage` jika tersedia. Pilih localStorage via `web-sys` (sudah ada di stack webview) atau state saja; keputusan builder: simpan preferensi tema di file config bila mudah.
- Dashboard: header dengan judul + tombol "Proyek Baru", ringkasan angka (total proyek, aktif, selesai, at-risk), kotak pencarian + filter status + toggle arsip; grid kartu proyek (nama, kode, kategori, badge status/prioritas, progress bar checklist, target rilis); klik kartu → Detail.
- Detail: tombol kembali, judul + kode + badge, tombol Edit/Hapus proyek, ringkasan progress, tab/segmen "Roadmap" dan "Timeline"; daftar milestone bertingkat dengan indikator status, target date, checklist (checkbox toggle, tambah/edit/hapus item), tombol tambah milestone/sub-milestone/edit/hapus; dialog konfirmasi hapus.
- Timeline: bar per milestone bertanggal + label, garis "Hari ini", rentang awal/akhir, empty state "Belum ada tanggal target..." seperti web; hanya milestone bertanggal; warna status (selesai hijau, berjalan biru, belum mulai muted, overdue oranye).
- Aksesibilitas dasar: tombol punya label/title, fokus terlihat, ukuran klik nyaman, konfirmasi sebelum hapus.
- Dialog/form memakai komponen Dioxus sendiri (modal overlay + kartu), bukan `alert/confirm` bawaan; validasi nama proyek/milestone wajib, tanggal format valid.

### 5.5 Error handling
- Gagal load: tampilkan layar error + tombol "Coba lagi" (tidak blank).
- Gagal simpan: indikator error persisten + retry; data lokal di memori tidak hilang; pengguna bisa coba lagi.
- Tutup jendela saat ada perubahan belum tersimpan: intercept close di `main.rs`/hook Dioxus → emit event ke UI → dialog Simpan & Keluar / Buang Perubahan / Batal; batalkan close sampai pilihan; saat `Simpan & Keluar` gagal jaringan, tawarkan tetap di aplikasi atau buang eksplisit.
- Proyek ber-`trashedAt` disaring dari semua daftar, hitungan dashboard, pencarian, dan filter; data tetap dibawa saat load agar `sync` tidak menghapusnya.
- Input tidak valid: pesan inline di form; tombol simpan disabled bila wajib kosong.
- Jangan `unwrap()` pada respons jaringan/JSON yang berasal dari luar; error dikonversi ke pesan UI.

### 5.6 Verifikasi
- `cargo test` unit: serde round-trip mempertahankan field tak dikenal (`evaluations`, `photoUrl`, extra), operasi tree (tambah/edit/hapus milestone & sub, toggle checklist), kalkulasi timeline (posisi/rentang/overdue), payload sync berbentuk benar (`rows` hanya id berubah, `deletes`), soft-delete mengisi `trashedAt` dan menyaring daftar, status efektif `autoStatus`, antrean dirty saat perubahan terjadi selama save berjalan.
- `cargo check` / `cargo clippy` (jika tersedia) dan build release Windows (`cargo build --release` atau `dx build --release` sesuai kebutuhan Dioxus).
- Smoke test manual/headless bila memungkinkan: app membuka, data mock/tanpa jaringan menampilkan error ramah; jangan menulis ke Supabase produksi saat uji.
- Tidak mengubah tool web; `node --test "tests/*.test.js"` tetap 41 pass tidak terpengaruh.

## 6. Yang diserahkan ke builder
- Versi crate/framework Dioxus yang kompatibel dengan Rust 1.100 di mesin user, cara build (`cargo` vs `dx`), dan dependency minimum.
- Detail komponen/dialog dan styling CSS konkret selama setia pada palet mist/Inter dan perilaku di atas.
- Strategi penyimpanan preferensi tema lokal dan mekanisme async yang paling bersih di Dioxus versi terpilih.
- Penanganan format `data` lama (mis. `data` berupa array 1 elemen) agar tidak crash.
