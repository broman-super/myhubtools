# RND Roadmap Desktop (Rust/Dioxus) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Aplikasi desktop Windows Rust/Dioxus untuk RND Roadmap Tracker (Core CRUD) yang berbagi data Supabase `rnd_roadmap` dengan web tanpa mengubah web/backend.

**Architecture:** Crate terpisah `Productive/rnd-roadmap-desktop/` (Dioxus desktop + reqwest). Model JSON mempertahankan field tak dikenal lewat `#[serde(flatten)]`; operasi pohon/timeline/status/antrean simpan berupa fungsi murni yang diuji `cargo test`; UI Dioxus memanggil Supabase REST (baca) dan bridge GAS `action:"sync"` (tulis hanya baris berubah).

**Tech Stack:** Rust 1.100, Dioxus desktop 0.7.x, serde/serde_json, reqwest (rustls), tokio (time), chrono.

**Spec:** `docs/superpowers/specs/2026-12-29-rnd-roadmap-desktop-rust-design.md`

## Global Constraints

- Web `Productive/Project_develop` dan `desktop/` Electron tidak diubah; tool web tetap lulus `node --test "tests/*.test.js"` (41 tes).
- Backend tidak diubah: Supabase project `iyraamxkrygtzsqkvnqz`, tabel `rnd_roadmap`; bridge GAS `src/config.js`; kredensial disalin dari `Productive/Project_develop/src/config.js` + `src/supabase.js` (token tulis sama), jangan cetak/commit secret baru.
- Hapus proyek = soft-delete (`trashedAt` diisi); proyek ber-`trashedAt` disembunyikan dari daftar/angka/pencarian; tidak ada hard-delete/hapus Storage di desktop.
- Sync hanya mengirim baris proyek yang berubah (`rows`), `deletes` kosong untuk desktop v1; debounce 400 ms, retry max 3× jeda 2,5 dtk.
- `autoStatus: true` → status tampilan = `effectiveStatus()` web (`Done` bila semua milestone `Selesai` & ada milestone; `At Risk` bila ada milestone lewat `targetDate` hari ini WIB dan belum `Selesai`; selain itu status tersimpan). Tidak menulis balik `status`.
- Guard tutup jendela saat ada perubahan belum tersimpan: dialog Simpan & Keluar / Buang Perubahan / Batal.
- UI bahasa Indonesia tanpa emoji; tanggal `YYYY-MM-DD` lokal (WIB); palet mist (biru) meniru web; tidak pakai `alert/confirm` bawaan.
- Jangan `unwrap()` pada input/JSON/jaringan eksternal.

## Review Focus

- JSON server dengan nilai `null`/boolean-string/tak dikenal (mis. `archived:"false"`, `tags:null`, `data` array 1 elemen) harus tetap terbaca dan round-trip tanpa menghilangkan field asing.
- Edit proyek A saat request save berjalan sementara proyek B juga diedit: batch berikutnya tidak boleh kehilangan edit A/B dan tidak boleh mengirim proyek C yang tidak berubah.
- Milestone tanpa `targetDate`, tanggal tidak valid, atau pohon kosong di Timeline/status efektif tidak boleh panic; Timeline menampilkan empty state.
- Koneksi Supabase/GAS gagal/timeout: aplikasi menampilkan pesan ramah + bisa coba lagi, tidak blank/crash.
- Klik ganda simpan/hapus atau menutup jendela saat status `Menyimpan…`/`Gagal simpan` tidak boleh mengirim dobel atau membuang edit tanpa konfirmasi.

---

### Task 1: Scaffold crate + config + model JSON toleran

**Files:**
- Create: `Productive/rnd-roadmap-desktop/Cargo.toml`, `src/main.rs`, `src/config.rs`, `src/model.rs`
- Modify: `.gitignore` (abaikan `Productive/rnd-roadmap-desktop/target/`)
- Test: unit test di `src/model.rs`

**Interfaces:**
- Produces: `Project`, `Milestone`, `ChecklistItem` (Serialize/Deserialize/Clone/Debug/PartialEq), `new_id() -> String`, `Project::is_trashed() -> bool`, `Project::is_archived() -> bool`, `CONFIG` constants (`SUPABASE_URL`, `SUPABASE_ANON_KEY`, `GAS_URL`, `WRITE_TOKEN`).

- [ ] **Step 1: Buat `Cargo.toml`** (`dioxus = { version = "0.7", features = ["desktop"] }`, `serde`, `serde_json`, `reqwest` rustls+json, `tokio` time, `chrono`; `[lib]` + `[[bin]] name="rnd-roadmap-desktop"`) dan `.gitignore` target.
- [ ] **Step 2: Tulis test model (failing):** JSON dengan `archived:"false"`, `tags:null`, `milestones:[{...,"children":null}]`, field asing `evaluations`/`photoUrl`/`history` → deserialize lalu serialize; assert `is_archived()==false`, field asing masih ada, `trashedAt` terbaca, `is_trashed()`.
- [ ] **Step 3: Jalankan `cargo test model`** — pastikan gagal karena tipe belum ada.
- [ ] **Step 4: Implementasikan `model.rs`** dengan rename camelCase, `#[serde(default)]`, helper `null_to_default` + `boolish` untuk null/"true"/"false", dan `#[serde(flatten)] extra: Map<String, Value>` pada ketiga struct. Field: Project `id,name,code,category,description,status,priority,tags,startDate,targetReleaseDate,archived,trashedAt,milestones`; Milestone `id,title,description,status,targetDate,completedAt,checklist,children`; Checklist `id,title,notes,isCompleted,completedAt,photoUrl,hasPhoto`. `config.rs` berisi konstanta dari web. `main.rs` minimal `fn main() {}` sementara.
- [ ] **Step 5: `cargo test model`** → PASS.
- [ ] **Step 6: Commit** (`feat(desktop): scaffold crate, config, model JSON toleran`).

### Task 2: Operasi pohon, soft-delete, status efektif, checklist

**Files:**
- Create: `src/tree.rs`; Modify `src/main.rs` (tambah `mod tree;`)
- Test: unit test di `src/tree.rs`

**Interfaces:**
- Produces: `flatten(nodes: &[Milestone]) -> Vec<(usize, &Milestone)>`; `update_milestone(nodes: &mut [Milestone], id: &str, f: impl FnOnce(&mut Milestone)) -> bool`; `remove_milestone(nodes: &mut Vec<Milestone>, id: &str) -> bool`; `find_milestone_mut<'a>(nodes: &'a mut [Milestone], id: &str) -> Option<&'a mut Milestone>`; `toggle_checklist(m: &mut Milestone, item_id: &str, today: &str) -> bool`; `soft_delete(p: &mut Project, now_iso: &str)`; `visible_projects(projects: &[Project]) -> Vec<&Project>`; `effective_status(p: &Project, today: &str) -> &str` (atau `String`); `checklist_progress(p: &Project) -> (usize, usize)`.

- [ ] **Step 1: Tulis test failing:** update milestone anak (depth 2) via id; remove milestone beserta anak-anaknya; insert child; toggle checklist `false→true` mengisi `completedAt=today` dan `true→false` mengosongkan; `soft_delete` mengisi `trashed_at` (format ISO) dan `visible_projects` menyaring trashed; `effective_status` dengan `autoStatus:true` + semua milestone Done (termasuk sub) → `"Done"`, ada overdue → `"At Risk"`, tanpa `autoStatus` → status tersimpan; `checklist_progress` menghitung item selesai/total.
- [ ] **Step 2: `cargo test tree`** → FAIL (belum ada fungsi).
- [ ] **Step 3: Implementasikan `tree.rs`** sesuai test; `autoStatus` dibaca dari `p.extra.get("autoStatus")` boolish; `today` selalu parameter (tidak memanggil jam langsung di fungsi inti) agar testable.
- [ ] **Step 4: `cargo test`** → PASS.
- [ ] **Step 5: Commit** (`feat(desktop): tree ops, soft-delete, effective status`).

### Task 3: API Supabase/GAS + payload sync

**Files:**
- Create: `src/api.rs`; Modify `src/main.rs` (`mod api;`)
- Test: unit test di `src/api.rs`

**Interfaces:**
- Produces: `parse_project_rows(v: Value) -> Result<Vec<Project>, String>`; `sync_payload(rows: &[(String, Project)], deletes: &[String], token: &str) -> Value`; `async fn load_projects(client: &reqwest::Client) -> Result<Vec<Project>, String>`; `async fn sync(client: &reqwest::Client, rows: &[(String, Project)], deletes: &[String]) -> Result<(), String>`.

- [ ] **Step 1: Tulis test failing:** `parse_project_rows` dari array `{id,data:{...},updated_at}` → `Project` pakai `r.id` menang atas `data.id`, `data` berupa array 1 elemen juga terbaca; `sync_payload` menghasilkan `{action:"sync", token:"x", payload:{rows:[{id,data}], deletes:[]}}`; respons `{success:false,error:"..."}` dari sync dianggap error.
- [ ] **Step 2: `cargo test api`** → FAIL.
- [ ] **Step 3: Implementasikan `api.rs`** dengan header `apikey`/`Authorization`, URL `select=id,data,updated_at&order=updated_at.desc`; sync `Content-Type: text/plain;charset=utf-8`, body JSON, status 2xx + cek `success != false`; semua error jadi `String` pesan Indonesia (tanpa `unwrap`).
- [ ] **Step 4: `cargo test`** → PASS.
- [ ] **Step 5: Commit** (`feat(desktop): API Supabase/GAS dan payload sync`).

### Task 4: Antrean simpan (dirty ids + batch + retry state)

**Files:**
- Create: `src/state.rs`; Modify `src/main.rs` (`mod state;`)
- Test: unit test di `src/state.rs`

**Interfaces:**
- Produces: `SaveQueue { dirty: BTreeSet<String>, ... }` dengan `mark_dirty(id: &str)`, `take_batch(&mut self, projects: &[Project]) -> Option<SyncBatch>`, `requeue_failed(&mut self, batch: SyncBatch)`, `is_dirty() -> bool`; `SyncBatch { rows: Vec<(String, Project)>, deletes: Vec<String> }`; `dashboard_summary(projects: &[Project], today: &str) -> Summary { total, active, done, at_risk }`; `filter_projects<'a>(projects: &'a [Project], query: &str, status: &str, show_archived: bool, today: &str) -> Vec<&'a Project>`.
- - [ ] **Step 1: Tulis test failing:** mark A,B → take_batch berisi A,B; tandai A lagi saat batch berjalan → setelah sukses A tetap dirty untuk batch berikutnya; C tidak pernah ikut; `requeue_failed` mengembalikan rows/deletes yang gagal tanpa duplikat; filter proyek trashed selalu tersembunyi; filter status memakai `effective_status`; pencarian case-insensitive nama/kode.
- [ ] **Step 2: `cargo test state`** → FAIL.
- [ ] **Step 3: Implementasikan** queue + summary/filter murni di `state.rs`.
- [ ] **Step 4: `cargo test`** → PASS.
- [ ] **Step 5: Commit** (`feat(desktop): antrean simpan per-baris dan filter/summary`).

### Task 5: Timeline murni + CSS mist + shell aplikasi & Dashboard

**Files:**
- Create: `src/timeline.rs`, `assets/main.css`, `assets/fonts/inter-var.woff2` (salin dari `Productive/Project_develop/node_modules/@fontsource-variable/inter/files/*latin-wght-normal.woff2`), `src/ui/mod.rs`, `src/ui/dashboard.rs`
- Modify: `src/main.rs` (launch Dioxus desktop dengan `document::Link`/asset CSS), `src/state.rs` (jika perlu helper), `Cargo.toml` jika asset Dioxus butuh konfigurasi.
- Test: unit test di `src/timeline.rs`

**Interfaces:**
- Produces: `timeline_bars(project: &Project, today: &str) -> TimelineData { lo_ts, hi_ts, today_pct, bars: Vec<TimelineBar { title, left_pct, width_pct, status }> }` + `empty` saat tidak ada tanggal; `App` root Dioxus; `Dashboard` menampilkan ringkasan, tombol "Proyek Baru", input cari, filter status, toggle arsip, kartu proyek, state loading/error + "Coba lagi".
- - [ ] **Step 1: Tulis test timeline failing:** milestone bertanggal 3 status tersebar → 3 bar, `left_pct`/`width_pct` 0..=100, rentang mencakup `today`; milestone tanpa tanggal diabaikan; tanggal invalid tidak panic; tanpa tanggal → bars kosong.
- [ ] **Step 2: `cargo test timeline`** → FAIL.
- [ ] **Step 3: Implementasikan `timeline.rs`** (pakai `chrono::NaiveDate`, hari ini dari argumen `today`).
- [ ] **Step 4: `cargo test`** → PASS.
- [ ] **Step 5: Implementasikan `assets/main.css`** (token mist: `--background #fff`, `--foreground`, `--card`, `--primary` biru, `--border`, radius 10px, Inter; dark `[data-theme="dark"]`; kelas tombol/kartu/input/badge/modal/timeline) dan UI shell+dashboard Dioxus: spawn `api::load_projects`, tampilkan loading/error/retry, simpan state `Vec<Project>` + `dirty` queue, buka detail saat kartu diklik, tombol "Proyek Baru" membuka form proyek (dipakai juga Task 6), tombol tema + hotkey `d` mengganti `data-theme` di root (preferensi in-memory untuk v1).
- [ ] **Step 6: `cargo check` dan `cargo build`** → sukses tanpa error; jalankan `cargo test` → semua pass.
- [ ] **Step 7: Commit** (`feat(desktop): timeline, tema mist, shell dashboard`).

### Task 6: Detail proyek, CRUD milestone/checklist, form proyek, Timeline UI

**Files:**
- Create: `src/ui/detail.rs`, `src/ui/forms.rs`, `src/ui/timeline_view.rs`; Modify `src/ui/mod.rs`, `src/state.rs` (operasi mutasi projects + tandai dirty), `assets/main.css`
- Test: unit test di `src/state.rs` untuk mutasi CRUD (bisa di atas `Project`/`Vec<Project>` murni)

**Interfaces:**
- Produces di `state.rs`: `project_add`, `project_update_fields`, `project_soft_delete`, `milestone_add`, `milestone_update`, `milestone_delete`, `milestone_add_child`, `checklist_add`, `checklist_toggle`, `checklist_update`, `checklist_delete` (semua menandai dirty lewat queue; ID via `new_id()`; tanggal selesai via `today` parameter); komponen `Detail`, `ProjectForm`, `MilestoneForm`, `ChecklistForm`, modal konfirmasi. Fungsi pohon di `tree.rs` tetap `update_milestone`/`remove_milestone` (tidak diberi nama sama dengan mutasi state).

- [ ] **Step 1: Tulis test state failing:** tambah proyek (field default: status `"Ideation"`, archived false, milestones kosong), edit field, soft-delete menandai dirty; tambah milestone & sub; update status `"Selesai"` mengisi `completedAt=today`, ubah dari Selesai mengosongkan; checklist add/toggle/edit/delete; field `evaluations`/`history` proyek tetap ada setelah mutasi.
- [ ] **Step 2: `cargo test state`** → FAIL.
- [ ] **Step 3: Implementasikan mutasi state** sampai test PASS.
- [ ] **Step 4: Implementasikan UI Detail + form + Timeline** sesuai desain (roadmap tree bertingkat, checkbox, tombol tambah/edit/hapus, modal konfirmasi hapus, tab/segmen Roadmap/Timeline, tombol kembali; validasi nama wajib; tanggal `YYYY-MM-DD`); tombol "Hapus proyek" memakai soft-delete.
- [ ] **Step 5: `cargo check && cargo test`** → sukses/pass.
- [ ] **Step 6: Commit** (`feat(desktop): detail proyek, CRUD milestone/checklist, timeline UI`).

### Task 7: Auto-save ke GAS, guard tutup jendela, README, build release

**Files:**
- Modify: `src/ui/mod.rs`, `src/state.rs`, `src/main.rs`, `assets/main.css`; Create: `Productive/rnd-roadmap-desktop/README.md`
- Test: unit test di `src/state.rs` (debounce/kondisi dirty & close-guard murni) + verifikasi build

**Interfaces:**
- Produces: efek auto-save (debounce 400 ms, `saving`/`saved`/`error` state UI + retry max 3× 2,5 dtk, queue `take_batch`/`requeue_failed`), `CloseGuard` state/event + dialog `Simpan & Keluar / Buang Perubahan / Batal`, indikator status simpan di UI; README cara build/run + batasan non-goal.

- [ ] **Step 1: Tulis test state failing:** status awal `Saved`/idle; mark dirty → `has_unsaved() == true`; setelah batch sukses dan dirty kosong → `false`; batch gagal → `has_unsaved()` tetap true; setelah 3 retry tetap error; mode close-guard saat dirty meminta konfirmasi; buang eksplisit membersihkan dirty.
- [ ] **Step 2: `cargo test state`** → FAIL.
- [ ] **Step 3: Implementasikan logika save/close-guard** → PASS.
- [ ] **Step 4: Sambungkan ke UI:** saat projects berubah dan ada dirty, spawn debounce+sync; tombol "Coba lagi" saat error; intercept close jendela (Dioxus desktop `window`/event close; jika API tidak menyediakan intercept, gunakan hook/plugin yang tersedia dan dokumentasikan) → tampilkan dialog; `Simpan & Keluar` menunggu sync sukses lalu tutup, gagal → tawarkan tetap/buang.
- [ ] **Step 5: Tulis README** (`cargo run`, `cargo build --release`, path exe `target/release/rnd-roadmap-desktop.exe`, data/endpoint sama dengan web, daftar non-goal, peringatan shared token publik).
- [ ] **Step 6: Verifikasi:** `cargo test`, `cargo check`, `cargo build --release` (atau `dx build --release` jika Dioxus 0.7 mewajibkan) → sukses; cek exe ada; `node --test "tests/*.test.js"` tetap 41 pass; jangan menulis ke Supabase produksi saat smoke test.
- [ ] **Step 7: Commit** (`feat(desktop): auto-save GAS, guard tutup jendela, README + build release`).
