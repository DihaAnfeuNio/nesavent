# Desain Aplikasi: nesavent — Platform Penjualan Tiket Event Kampus UNESA

- **Tanggal:** 2026-12-08
- **Status:** Draft (Menunggu Persetujuan)
- **Lingkup:** Project Pribadi — Aplikasi Web Full-Stack dengan **Laravel Rust** (`laravel/rust-framework`)

---

## 1. Tujuan & Latar Belakang (Intent & Why)

**nesavent** adalah aplikasi web penjualan tiket event khusus ekosistem kampus **Universitas Negeri Surabaya (UNESA)** yang dibangun sebagai project pribadi untuk mencoba dan mengeksplorasi framework resmi baru **Laravel Rust** (`laravel/rust-framework`, beta Desember 2026).

Alih-alih sekadar aplikasi contoh CRUD, `nesavent` menyelesaikan skenario nyata kehidupan kampus UNESA: banyak UKM, BEM, HIMA, dan panitia fakultas yang masih menjual tiket seminar, konser, lomba, maupun workshop secara manual (Google Form + transfer manual + rekap spreadsheet). `nesavent` menyatukan katalog event kampus UNESA, pengelolaan multi-organizer, pemesanan tiket multi-tier yang aman dari oversell, simulasi pembayaran QRIS, e-ticket QR Code, dan check-in hari-H dalam satu aplikasi full-stack Rust + Inertia/React.

---

## 2. Goals, Non-Goals, & Anti-Goals

### Goals (Target Versi Pertama / v1)
1. **Eksplorasi nyata Laravel Rust:** Memanfaatkan pola idiomatis Laravel Rust (routing, middleware, auth/policies, typed models & eager loading, forward-only migrations, Inertia + React + TypeScript + Tailwind, local storage, testing).
2. **Multi-organizer kampus UNESA:** Organisasi kampus (UKM/BEM/HIMA/Fakultas) dapat mengajukan akun organizer, disetujui oleh Admin, lalu membuat & mengelola event, tier tiket, dan check-in peserta secara mandiri.
3. **Identitas & eksplorasi khas UNESA:** Filter event berdasarkan lokasi kampus (Kampus 1 Ketintang, Kampus 2 Lidah Wetan, Kampus 3 Moestopo, Kampus 5 Magetan, Online), 12 fakultas resmi UNESA + Lintas Fakultas, dan kategori event; dukungan profil mahasiswa UNESA (NIM, fakultas, prodi, kampus) serta aturan akses event (`Khusus Civitas UNESA` vs `Terbuka untuk Umum`).
4. **Transaksi tiket anti-oversell:** Multi-tier tiket (Gratis, Presale, Reguler, VIP) dengan proteksi kuota atomik, batas waktu bayar 15 menit, dan pelepasan kuota kedaluwarsa yang idempoten.
5. **Simulasi checkout QRIS & e-ticket siap pakai:** Alur pembayaran simulasi (QRIS dummy) yang rapi dan terabstraksi, menghasilkan e-ticket dengan QR Code bertanda tangan HMAC serta halaman check-in panitia (scan kamera + input manual).
6. **Pengalaman lokal zero-friction:** Berjalan langsung dengan SQLite tanpa Docker daemon, lengkap dengan seed data event & akun UNESA agar langsung dapat diuji.

### Non-Goals (Tidak Termasuk v1)
- Integrasi payment gateway live / merchant sungguhan (Midtrans/Xendit API & settlement nyata) — arsitektur disiapkan lewat abstraksi provider agar mudah ditambahkan kemudian.
- Integrasi SSO resmi SIAKAD UNESA / verifikasi OTP email kampus sungguhan.
- Denah pemilihan kursi (*seat map* nomor kursi).
- Pengiriman email SMTP sungguhan & dashboard analitik grafik kompleks / ekspor CSV (tidak dipilih di v1).
- Multi-member tim per organisasi (di v1, 1 akun user mengelola 1 organisasi; multi-staf panitia dapat ditambah di iterasi berikutnya).
- Transfer kepemilikan tiket antar pengguna atau sistem refund parsial.

### Anti-Goals (Kegagalan Meski Aplikasi Jalan)
- **Overselling kuota tiket:** Dua permintaan paralel pada sisa kuota terakhir tidak boleh pernah menghasilkan lebih banyak tiket daripada `quota`.
- **Kuota "bocor" atau double-release:** Order yang kedaluwarsa tidak boleh menahan kuota selamanya, dan juga tidak boleh mengurangi `reserved_count` dua kali hingga negatif.
- **QR check-in mudah dipalsukan atau dipakai dua kali:** QR harus ditandatangani secara kriptografis (HMAC) dan check-in harus bersifat atomik (scan kedua selalu ditolak dengan informasi waktu check-in sebelumnya).
- **Kebocoran akses antar organizer:** Organizer A tidak boleh bisa melihat daftar pembeli, mengedit event, atau melakukan check-in event milik Organizer B.
- **Tampilan generik / tidak nyaman di mobile:** Pembeli membuka e-ticket di HP dan panitia melakukan scan di HP/laptop; UI wajib responsif, kontras tinggi, dan terasa khas kampus UNESA.

---

## 3. Batasan Teknis (Constraints)

- **Framework:** Official **Laravel Rust** (`laravel/rust-framework`, beta Desember 2026) — dibangun di atas Tokio, Axum, dan SQLx; menggunakan CLI `laravel new --rust`.
- **Database:** **SQLite** melalui fitur Cargo `database-sqlite`, dengan `PRAGMA journal_mode = WAL` dan `busy_timeout` agar transaksi tulis paralel aman dan tidak cepat terkena `database is locked`.
- **Frontend:** **Inertia.js + React + TypeScript + Tailwind CSS + Vite Plus** (starter kit bawaan Laravel Rust).
- **Migrasi & Query:** Mengikuti aturan Laravel Rust — migrasi bersifat *forward-only* dalam Rust, dan relasi model wajib di-*eager-load* secara eksplisit (tidak ada silent lazy-loading / N+1).
- **Lingkungan Lokal:** `node`, `pnpm`, `bun`, dan `sqlite3` sudah tersedia di mesin lokal; `rustup`/`cargo` dan `laravel` CLI belum terpasang dan akan dipasang pada tahap awal implementasi setelah desain dan rencana disetujui.
- **Adaptasi API Beta:** Karena Laravel Rust baru rilis beta, implementasi wajib membaca built-in agent skills dan struktur aktual yang dihasilkan oleh `laravel new --rust` sebelum menulis kode fitur.

---

## 4. Pendekatan Arsitektur yang Dipertimbangkan (Approaches)

Tiga pendekatan dipertimbangkan di atas satu monolith full-stack Laravel Rust:

| Pendekatan | Ringkasan | Trade-off |
|---|---|---|
| **A. SQLite + Atomic Quota Lock *(Dipilih)*** | Mengaktifkan fitur `database-sqlite`, transaksi tulis atomik (`BEGIN IMMEDIATE` + conditional `UPDATE`) untuk proteksi kuota, dan pelepasan reservasi 15 menit secara lazy + scheduled cleanup. | Paling ringan dan zero-setup (`laravel dev` langsung jalan tanpa Docker), sangat cocok untuk project pribadi. Trade-off: SQLite bersifat *single-writer*, jadi kurang cocok untuk stress-test *war* tiket ratusan request paralel bersamaan. |
| **B. PostgreSQL (Docker) + Row-Level Lock** | Memakai driver default Laravel Rust (`database-postgres`) lewat `docker-compose.yml` dengan *row-level locking* PostgreSQL dan scheduled cleanup. | Siap untuk beban paralel *war* tiket tinggi dan tidak mengubah driver default starter kit. Trade-off: Docker Desktop harus selalu aktif saat development. |
| **C. PostgreSQL (Docker) + Durable Workflows** | Sama seperti B, ditambah memakai **Durable Workflows** bawaan Laravel Rust untuk siklus hold kuota 15 menit → tunggu pembayaran → terbit tiket / auto-release. | Memamerkan fitur paling unik Laravel Rust. Trade-off: butuh Docker dan kompleksitas debugging lebih tinggi pada fitur beta. |

**Pilihan Pengguna:** **Pendekatan A (SQLite + Atomic Quota Lock)** — diprioritaskan karena kenyamanan setup lokal tanpa Docker dan kecepatan iterasi untuk project pribadi, sambil tetap menjamin integritas kuota secara atomik.

---

## 5. Spesifikasi Fungsional & Domain

### 5.1 Referensi Domain Kampus UNESA
- **Lokasi Kampus (`campus_location`):**
  - `ketintang` — Kampus 1 Ketintang (Surabaya)
  - `lidah_wetan` — Kampus 2 Lidah Wetan (Surabaya)
  - `moestopo` — Kampus 3 Moestopo (Surabaya)
  - `magetan` — Kampus 5 Magetan (PSDKU)
  - `online` — Online / Hybrid
- **Daftar Fakultas (`faculty`):**
  - Kampus 1 Ketintang: `FT` (Fakultas Teknik), `FEB` (Fakultas Ekonomika dan Bisnis), `FMIPA` (Fakultas Matematika dan Ilmu Pengetahuan Alam), `FISIPOL` (Fakultas Ilmu Sosial dan Ilmu Politik), `FH` (Fakultas Hukum), `FV` (Fakultas Vokasi)
  - Kampus 2 Lidah Wetan: `FIP` (Fakultas Ilmu Pendidikan), `FBS` (Fakultas Bahasa dan Seni), `FIKK` (Fakultas Ilmu Keolahragaan dan Kesehatan), `FPsi` (Fakultas Psikologi), `FK` (Fakultas Kedokteran)
  - Kampus 3 Moestopo: `FKP` (Fakultas Ketahanan Pangan)
  - Umum kampus: `LINTAS_FAKULTAS` (Lintas Fakultas / Universitas — untuk UKM Universitas, BEM-U, MPM, dll.)
- **Kategori Event (`category`):**
  - `seminar_workshop` (Seminar & Workshop)
  - `konser_hiburan` (Konser & Hiburan)
  - `kompetisi_lomba` (Kompetisi & Lomba)
  - `olahraga_esport` (Olahraga & E-Sport)
  - `seni_budaya` (Seni & Budaya)
  - `organisasi_pelatihan` (Organisasi & Pelatihan)

### 5.2 Peran Pengguna & Hak Akses
1. **Pengunjung (Guest):** Dapat menjelajahi katalog event `published`, memfilter berdasarkan kampus/fakultas/kategori/akses/harga, dan membuka halaman detail event. Wajib login untuk membeli tiket atau mengajukan organizer.
2. **Pembeli / User (`users.role = 'user'`):**
   - Registrasi & login dengan email + password (auth bawaan Laravel Rust).
   - Dapat melengkapi profil UNESA opsional: `nim` (10–12 digit angka), `faculty`, `study_program`, `campus`.
   - Dapat membeli tiket event, melakukan simulasi pembayaran QRIS, melihat riwayat order, dan membuka e-ticket QR Code di halaman **Tiket Saya**.
   - Dapat mengajukan pendaftaran **Organizer** (1 akun user maksimal memiliki 1 organisasi di v1).
3. **Organizer (User yang memiliki record `organizers.status = 'approved'`):**
   - Tetap dapat membeli tiket event lain sebagai peserta biasa.
   - Mendapat akses ke dashboard `/organizer`: membuat, mengedit, mempublikasikan (`published`), menutup (`closed`), atau membatalkan (`cancelled`) event miliknya; mengelola multi-tier tiket; melihat daftar pesanan & peserta event miliknya; serta mengakses halaman **Check-In Scanner** khusus event miliknya.
   - Jika pengajuan sebelumnya berstatus `rejected`, user melihat `rejection_reason` dari Admin dan dapat memperbarui data lalu mengajukan ulang (`pending`).
   - Jika berstatus `suspended`: seluruh event miliknya langsung disembunyikan dari katalog publik, checkout baru & penyelesaian order `pending` diblokir, dan dashboard `/organizer` menjadi mode **read-only** dengan banner pemberitahuan suspensi (tidak dapat membuat/mengedit/mempublikasikan event maupun melakukan check-in). Tiket `valid` yang sudah terbit tetap tampil di halaman **Tiket Saya** milik pembeli disertai info status organizer.
4. **Admin (`users.role = 'admin'`):**
   - Di-seed pada migrasi/seeder awal.
   - Mendapat akses ke dashboard `/admin`: menyetujui (`approved`) atau menolak (`rejected` dengan alasan wajib) pengajuan organizer, menangguhkan (`suspended`) maupun mengaktifkan kembali (`suspended` → `approved`) organizer, memantau daftar seluruh event & statusnya, serta melihat ringkasan angka platform (total event aktif, organizer menunggu persetujuan, total tiket terjual).

### 5.3 Aturan Akses Event (`Khusus Civitas UNESA` vs `Terbuka untuk Umum`)
- **`public`:** Semua akun login (mahasiswa UNESA maupun umum) dapat membeli tiket.
- **`unesa_only`:** Pembeli wajib memenuhi salah satu kondisi:
  1. Email akun berakhiran `@mhs.unesa.ac.id` atau `@unesa.ac.id`, **atau**
  2. Profil akun sudah mengisi `nim` (10–12 digit) dan `faculty` yang valid.
  - Jika belum memenuhi saat mencoba checkout, sistem menampilkan pemberitahuan jelas dan tautan cepat ke halaman profil (atau form lengkapi profil UNESA) agar bisa langsung melanjutkan pembelian.

### 5.4 Manajemen Event & Multi-Tier Tiket
- **Transisi Status Event:**
  - `draft` → `published` (atau dihapus permanen bila belum ada transaksi).
  - `published` → `closed` (penjualan ditutup) atau `cancelled` (acara dibatalkan).
  - `closed` → `published` (dibuka kembali) atau `cancelled`.
  - `cancelled` bersifat final (tidak dapat dipublikasikan kembali).
- **Visibilitas Katalog & URL Detail:**
  - Hanya event berstatus `published` milik organizer berstatus `approved` yang tampil di katalog publik.
  - URL detail event yang berstatus `closed` atau `cancelled` tetap dapat dibuka secara langsung (tidak 404) dengan banner status yang jelas ("Penjualan Tiket Ditutup" atau "Event Dibatalkan").
- **Dampak Status `closed` vs `cancelled`:**
  - **`closed`:** Checkout baru ditutup; order `pending` yang sudah telanjur dibuat tetap dapat menyelesaikan simulasi QRIS selama masih dalam batas waktu 15 menit; seluruh tiket `valid` yang sudah terbit **tetap aktif dan dapat melakukan check-in** di hari-H.
  - **`cancelled` (Transaksi Atomik Multi-Tabel):** Dalam satu transaksi SQLite, seluruh order `pending` pada event tersebut otomatis diubah menjadi `cancelled` dan `reserved_count` pada `ticket_tiers` terkait dikembalikan, serta seluruh tiket `valid` diubah menjadi `cancelled` (memblokir check-in dan menampilkan status "Event Dibatalkan" pada halaman **Tiket Saya**).
- **Poster Event:** Upload gambar opsional (`jpg`, `png`, `webp`, maks 2 MB) ke local storage disk Laravel Rust. Jika tidak ada poster, UI menampilkan kartu header bertema kampus UNESA (warna + badge kampus & fakultas).
- **Aturan Edit Event:**
  - `draft`: bebas diubah penuh dan boleh dihapus.
  - `published`: detail deskripsi, poster, venue, dan jadwal boleh diubah; tier baru boleh ditambahkan; kuota tier yang sudah ada **tidak boleh diturunkan** di bawah `sold_count + reserved_count`; tier yang sudah memiliki transaksi (`sold_count + reserved_count > 0`) tidak boleh dihapus (hanya bisa dinonaktifkan dengan `is_active = false`).
  - Event yang sudah memiliki transaksi tidak boleh di-hard-delete (gunakan `closed` atau `cancelled`).
- **Multi-Tier Tiket (`ticket_tiers`):**
  - Contoh: Gratis, Early Bird / Presale 1, Presale 2, Reguler, VIP.
  - Field: `name`, `description`, `price_idr` (integer rupiah, `0` = gratis), `quota`, `sold_count`, `reserved_count`, `max_per_order` (default `4`), `sales_start_at`, `sales_end_at`, `is_active`.
  - **Sisa kuota tersedia:** `available = quota - sold_count - reserved_count`.

### 5.5 Alur Pembelian, Anti-Oversell, & Simulasi QRIS
1. **Satu tier per order (v1):** Pembeli memilih 1 tier dan jumlah tiket (`1..=max_per_order`). Sistem juga membatasi agar total tiket aktif milik user tersebut (`paid` + `pending` belum kedaluwarsa) pada tier yang sama tidak melampaui `max_per_order`.
2. **Data pemegang tiket:** Saat checkout, pembeli mengisi nama peserta (dan NIM opsional) untuk setiap tiket dalam order; tiket pertama otomatis terisi dari profil pembeli.
3. **Reservasi Atomik (Anti-Oversell di SQLite):**
   - Jalankan dalam transaksi tulis SQLite (`BEGIN IMMEDIATE`):
     1. **Lazy expiry release** untuk order `pending` pada tier terkait yang sudah lewat `expires_at` (lihat aturan idempotensi di bawah).
     2. Validasi event berstatus `published` dan organizer pemilik event berstatus `approved`, tier `is_active = true`, berada dalam rentang `sales_start_at..=sales_end_at` (bila diset), dan aturan `unesa_only` terpenuhi.
     3. Validasi batas total tiket aktif user pada tier ini `<= max_per_order`.
     4. **Atomic conditional update:**
        ```sql
        UPDATE ticket_tiers
        SET reserved_count = reserved_count + ?qty
        WHERE id = ?tier_id
          AND is_active = 1
          AND (sold_count + reserved_count + ?qty) <= quota;
        ```
        Jika `rows_affected == 0`, rollback transaksi dan kembalikan error kuota habis/tidak cukup.
     5. Buat record `orders` (`order_code` unik, `total_idr = unit_price * qty`, `expires_at = now + 15 menit`, `payment_reference` simulasi) dan `order_items`.
     6. **Jalur Tiket Gratis (`total_idr == 0`):** Dalam transaksi yang sama, langsung ubah order ke `paid` (`paid_at = now`), pindahkan `reserved_count -= qty` dan `sold_count += qty`, lalu terbitkan `tickets` dengan kode & QR bertanda tangan HMAC — pembeli langsung diarahkan ke e-ticket tanpa halaman QRIS.
4. **Halaman Simulasi Pembayaran QRIS (`total_idr > 0`):**
   - Menampilkan ringkasan order, hitung mundur 15 menit, gambar QR Code simulasi QRIS (payload dummy berisi `order_code`, merchant `"NESAVENT UNESA"`, dan `total_idr`), serta badge jelas **"Mode Simulasi Pembayaran"**.
   - Aksi tersedia:
     - **Simulasikan Pembayaran Berhasil:** Dalam transaksi SQLite, cek `orders.status == 'pending' AND expires_at > now`, serta pastikan `events.status IN ('published', 'closed')` dan `organizers.status == 'approved'`. Jika valid, update `orders.status = 'paid'`, `paid_at = now`, update `ticket_tiers` (`reserved_count -= qty`, `sold_count += qty`), dan generate `tickets` (1 record per unit tiket dengan `attendee_name`, `attendee_nim`, `ticket_code` unik, dan `qr_signature` HMAC-SHA256).
     - **Batalkan Pesanan:** Dalam transaksi, update `orders.status = 'cancelled'` (hanya jika masih `pending`) dan kembalikan `reserved_count -= qty`.
5. **Pelepasan Order Kedaluwarsa yang Idempoten:**
   - Setiap proses release menjalankan `UPDATE orders SET status = 'expired' WHERE id = ? AND status = 'pending' AND expires_at <= ?`.
   - Pengurangan `reserved_count` pada `ticket_tiers` **hanya dieksekusi bila `rows_affected == 1`**, menjamin kuota tidak pernah terkurangi dua kali meski dipicu bersamaan oleh lazy release dan scheduled cleanup job (setiap 1–5 menit).
6. **Abstraksi Payment Provider:**
   - Dibungkus dalam trait/modul `PaymentProvider` dengan implementasi awal `SimulatedQrisProvider`, sehingga integrasi Midtrans/Xendit di masa depan cukup menambah implementasi provider + endpoint webhook tanpa mengubah logika order maupun penerbitan tiket.

### 5.6 E-Ticket QR Code & Check-In Hari-H
- **Format Kode & Tanda Tangan QR:**
  - `ticket_code`: kode singkat ramah manusia, mis. `NSV-8K4M-2P9X` (unik per tiket).
  - Payload QR: `v1.<ticket_code>.<hmac_hex>` di mana `<hmac_hex>` adalah 32 karakter hex (16 byte pertama) dari `HMAC-SHA256(APP_KEY, "nesavent-ticket:v1:<event_id>:<ticket_code>")`.
  - QR dirender di browser (client-side SVG/Canvas) pada halaman **Tiket Saya** agar cepat dan tajam saat di-zoom di HP.
- **Halaman Check-In Panitia (`/organizer/events/{event}/check-in`):**
  - Hanya dapat diakses oleh organizer pemilik event (atau admin).
  - Menampilkan ringkasan real-time: total tiket terjual, jumlah sudah check-in, sisa belum hadir, serta daftar peserta yang bisa dicari berdasarkan nama/NIM/kode tiket.
  - Dua metode verifikasi berdampingan:
    1. **Scan Kamera Browser:** Memindai payload QR lengkap (`v1.<ticket_code>.<hmac_hex>`), lalu mengirim ke server untuk verifikasi tanda tangan HMAC (constant-time) + kepemilikan event + status check-in.
    2. **Input Kode Manual:** Panitia mengetik `ticket_code` (mis. `NSV-8K4M-2P9X`) bila kamera tidak tersedia/bermasalah; server memverifikasi langsung terhadap tabel `tickets` milik `event_id` tersebut.
  - **Validasi & Atomic Check-In:**
    - Pastikan `events.status IN ('published', 'closed')` dan `organizers.status == 'approved'` (event `cancelled` dan organizer `suspended` menolak check-in dengan pesan yang jelas).
    ```sql
    UPDATE tickets
    SET checked_in_at = ?now, checked_in_by = ?staff_user_id
    WHERE id = ?ticket_id
      AND event_id = ?event_id
      AND status = 'valid'
      AND checked_in_at IS NULL;
    ```
  - **Hasil Validasi Jelas:**
    - **Berhasil (Hijau):** Nama peserta, NIM/fakultas (bila ada), nama tier, kode tiket, waktu check-in.
    - **Sudah Dipakai (Kuning/Merah):** Menolak dan menampilkan jam check-in sebelumnya (anti-duplikat).
    - **Tidak Valid / Salah Event (Merah):** Menolak dengan alasan spesifik.

---

## 6. Model Data Konseptual

Entitas inti yang akan dipetakan ke forward-only migrations & `#[model]` Laravel Rust:

- **`users`**: `id`, `name`, `email` (unique), `password`, `role` (`user` | `admin`), `nim` (nullable), `faculty` (nullable), `study_program` (nullable), `campus` (nullable), timestamps.
- **`organizers`**: `id`, `user_id` (unique FK → `users`), `name`, `slug` (unique), `org_type` (`ukm` | `bem` | `hima` | `fakultas` | `komunitas`), `faculty` (nullable), `campus_location`, `description`, `contact_info`, `status` (`pending` | `approved` | `rejected` | `suspended`), `rejection_reason` (nullable), `reviewed_by` (nullable FK → `users`), `reviewed_at` (nullable), timestamps.
- **`events`**: `id`, `organizer_id` (FK → `organizers`), `title`, `slug` (unique), `summary`, `description`, `poster_path` (nullable), `category`, `campus_location`, `faculty`, `venue_name`, `audience_type` (`public` | `unesa_only`), `start_at`, `end_at`, `status` (`draft` | `published` | `closed` | `cancelled`), timestamps.
- **`ticket_tiers`**: `id`, `event_id` (FK → `events`), `name`, `description` (nullable), `price_idr`, `quota`, `sold_count`, `reserved_count`, `max_per_order`, `sales_start_at` (nullable), `sales_end_at` (nullable), `is_active`, `sort_order`, timestamps.
- **`orders`**: `id`, `order_code` (unique), `user_id` (FK → `users`), `event_id` (FK → `events`), `ticket_tier_id` (FK → `ticket_tiers`), `quantity`, `unit_price_idr`, `total_idr`, `status` (`pending` | `paid` | `expired` | `cancelled`), `payment_method` (`simulated_qris` | `free`), `payment_reference` (nullable), `expires_at`, `paid_at` (nullable), `attendees_json` (snapshot nama & NIM peserta sebelum tiket terbit), timestamps.
- **`tickets`**: `id`, `order_id` (FK → `orders`), `event_id` (FK → `events`), `ticket_tier_id` (FK → `ticket_tiers`), `user_id` (FK → `users`), `ticket_code` (unique), `attendee_name`, `attendee_nim` (nullable), `status` (`valid` | `cancelled`), `checked_in_at` (nullable), `checked_in_by` (nullable FK → `users`), timestamps.

---

## 7. Arah Visual & Pengalaman Pengguna (UX)

- **Bahasa UI:** Bahasa Indonesia yang natural dan akrab dengan mahasiswa UNESA.
- **Tema Visual:** Terinspirasi identitas visual UNESA — dominan latar terang bersih, tipografi tegas dan mudah dipindai, warna utama biru navy akademik dengan aksen emas/amber hangat, dan indikator status semantik yang jelas (hijau valid/terbuka, kuning menunggu bayar/hampir habis, merah habis/ditolak).
- **Mobile-First untuk Alur Kunci:** Halaman katalog, halaman pembayaran QRIS simulasi, kartu e-ticket QR Code, dan halaman check-in panitia dirancang nyaman di layar ponsel maupun desktop.

---

## 8. Hal yang Diserahkan ke Tahap Implementasi (Left to the Builder)

- Struktur folder/modul Rust, definisi route, policy, dan exact syntax mengikuti konvensi & built-in agent skills hasil generate `laravel new --rust`.
- Pemilihan paket frontend spesifik untuk render QR (mis. `qrcode.react`) dan scan kamera browser (mis. `html5-qrcode`) yang kompatibel dengan React + Vite Plus pada starter kit.
- Konfigurasi tepat SQLite WAL & transaksi sesuai API SQLx/Laravel Rust pada versi beta terpasang.
- Detail salinan teks validasi, layout komponen Tailwind, serta skenario lengkap test suite (termasuk uji konkurensi anti-oversell, expiry idempotensi, otorisasi lintas organizer, dan check-in anti-duplikat).
- Isi detail data contoh seeder (event UNESA lintas kampus Ketintang, Lidah Wetan, Moestopo, dan Magetan).

---

## 9. Keputusan yang Diambil Asisten (Dapat Dikoreksi)

Hal-hal berikut tidak dibahas satu per satu di percakapan sehingga diputuskan sebagai default terbaik untuk v1 — silakan koreksi bila ingin diubah:
1. **Frontend:** Menggunakan starter kit bawaan Laravel Rust (**Inertia + React + TypeScript + Tailwind CSS**).
2. **Batas waktu bayar:** **15 menit** sejak order dibuat sebelum kuota reservasi otomatis dilepas.
3. **1 tier per order:** Pembeli memilih 1 tier (jumlah 1 s.d. `max_per_order`) per transaksi checkout untuk menjaga kesederhanaan alur dan atomisitas kuota di SQLite.
4. **Aturan `Khusus Civitas UNESA`:** Verifikasi ringan berbasis email `@mhs.unesa.ac.id`/`@unesa.ac.id` atau kelengkapan NIM + fakultas di profil (tanpa integrasi SSO SIAKAD / email OTP sungguhan) agar mudah diuji lokal.
5. **Tiket gratis (`Rp 0`):** Langsung terbit e-ticket seketika tanpa melewati layar simulasi QRIS.
6. **1 akun user = 1 organisasi organizer** di v1; user tersebut tetap dapat membeli tiket event lain.
7. **Check-in ganda (Kamera + Manual):** Halaman check-in panitia menyediakan scan kamera QR bertanda tangan HMAC sekaligus input manual `ticket_code` sebagai cadangan.
8. **Data awal (Seeder):** Menyediakan akun dev default (1 Admin, 2 Organizer UNESA ter-approve, 1 Mahasiswa UNESA) beserta beberapa contoh event lintas kampus UNESA agar aplikasi langsung bisa dijelajahi saat pertama dijalankan.
9. **Siklus Event `closed` vs `cancelled`:** Event `closed` hanya menutup pembelian baru sementara tiket yang sudah terbit tetap bisa check-in (dan order `pending` yang masih aktif 15 menit tetap bisa dibayar, serta `closed` bisa dibuka kembali ke `published`). Sebaliknya, `cancelled` bersifat final dan otomatis membatalkan order `pending` (melepas kuota) serta menandai tiket terbit menjadi `cancelled`.
10. **Suspensi Organizer (`suspended`):** Saat Admin menangguhkan organizer, event miliknya disembunyikan dari katalog, transaksi baru/pending diblokir, dan dashboard `/organizer` menjadi *read-only* (termasuk check-in diblokir); Admin tetap dapat mengaktifkan kembali (`suspended` → `approved`).
