# Nesavent: Platform Tiket & Event Kampus UNESA

Nesavent adalah aplikasi web full-stack penjualan dan pengelolaan tiket event untuk ekosistem kampus **Universitas Negeri Surabaya (UNESA)**, dibangun menggunakan **Laravel for Rust** (`laravel/rust-framework`), **SQLite (WAL)**, dan **Inertia.js v3 + React + TypeScript + Tailwind CSS v4**.

> **Catatan:** Nesavent adalah proyek independen berbasis komunitas dan **tidak berafiliasi secara resmi** dengan Universitas Negeri Surabaya (UNESA).

Aplikasi ini menyatukan eksplorasi agenda lintas kampus UNESA, pengelolaan multi-organizer (UKM, BEM, HIMA, Fakultas/Prodi, Komunitas), pemesanan tiket multi-tier anti-oversell, simulasi pembayaran QRIS, e-tiket QR Code bertanda tangan HMAC-SHA256, serta konsol check-in panitia di lokasi acara.

## Fitur Utama

### Katalog Event & Identitas Kampus UNESA
- **5 Lokasi Kampus:** Kampus 1 Ketintang (Surabaya), Kampus 2 Lidah Wetan (Surabaya), Kampus 3 Moestopo (Surabaya), Kampus 5 Magetan (PSDKU), dan Online / Hybrid.
- **13 Fakultas / Unit Akademik + Lintas Fakultas:**
  - Kampus 1 Ketintang: `FT`, `FEB`, `FMIPA`, `FISIPOL`, `FH`, `FV`
  - Kampus 2 Lidah Wetan: `FIP`, `FBS`, `FIKK`, `FPsi`, `FK`
  - Kampus 3 Moestopo: `FKP` (Fakultas Ketahanan Pangan)
  - Kampus 5 Magetan: `PSDKU` (Program Studi di Luar Kampus Utama)
  - Kampus 5 Magetan: `PSDKU` (Program Studi di Luar Kampus Utama)
  - Umum: `LINTAS_FAKULTAS`
- **6 Kategori Event:** Seminar & Workshop, Konser & Hiburan, Kompetisi & Lomba, Olahraga & E-Sport, Seni & Budaya, serta Organisasi & Pelatihan.
- **Aturan Akses Event:** Event `Terbuka untuk Umum` maupun `Khusus Civitas UNESA` (terverifikasi melalui email `@mhs.unesa.ac.id` / `@unesa.ac.id`, atau NIM 10-12 digit + Fakultas UNESA di profil).

### Multi-Organizer & Moderasi Admin
- **Pengajuan Organizer:** Pengguna dapat mendaftarkan organisasi kampus, melihat alasan penolakan dari admin, memperbarui data, dan mengajukan ulang (`pending -> approved / rejected / suspended`).
- **Portal Organizer (`/organizer`):** CRUD event, unggah poster (`jpg`, `png`, `webp` maksimal 2 MB) ke disk penyimpanan lokal, pengelolaan multi-tier tiket (gratis maupun berbayar), serta kontrol siklus acara (`draft`, `published`, `closed`, `cancelled`).
- **Kaskade Pembatalan Atomik:** Pembatalan event otomatis membatalkan pesanan `pending`, mengembalikan `reserved_count` tier, dan menandai seluruh tiket `valid` menjadi `cancelled` dalam satu transaksi SQLite.
- **Panel Admin (`/admin`):** Moderasi pengajuan organizer, suspensi akun organizer (mode baca-saja dan menyembunyikan event dari katalog), serta pemantauan seluruh event kampus.

### Reservasi Anti-Oversell & Simulasi QRIS
- **Proteksi Kuota Atomik:** Transaksi SQLite `BEGIN IMMEDIATE` dengan conditional `UPDATE` (`sold_count + reserved_count + qty <= quota`) mencegah overselling pada permintaan paralel.
- **Hold 15 Menit & Pelepasan Idempoten:** Pesanan berbayar menahan kuota selama 15 menit; pelepasan kuota kedaluwarsa dijalankan secara *lazy* saat akses katalog/checkout maupun tugas terjadwal tiap menit (`release-expired-orders`), dengan transisi status idempoten agar `reserved_count` tidak pernah berkurang dua kali.
- **Jalur Cepat Tiket Gratis:** Tier dengan `price_idr = 0` langsung menerbitkan e-tiket `paid` tanpa melalui layar simulasi pembayaran.
- **Abstraksi Payment Provider:** Menggunakan trait `PaymentProvider` dengan implementasi awal `SimulatedQrisProvider` (siap diperluas untuk gateway pembayaran live di v2).

### E-Tiket QR & Check-In Hari-H
- **E-Tiket HMAC-SHA256:** Setiap tiket memiliki kode ramah baca `NSV-XXXX-XXXX` dan payload QR `v1.<ticket_code>.<hmac_hex>` yang diverifikasi secara *constant-time* oleh server.
- **Check-In Ganda (`/organizer/events/{event}/check-in`):** Mendukung pemindaian kamera browser (`html5-qrcode`) maupun input manual `ticket_code`, dengan pembaruan atomik (`checked_in_at IS NULL`) untuk menolak scan ganda serta QR yang dipalsukan atau berasal dari event lain.

## Tech Stack

- **Backend:** Rust, Laravel for Rust (`Tokio`, `Axum`, `SQLx`, `database-sqlite` dengan `PRAGMA journal_mode = WAL`, `busy_timeout = 5000`, `foreign_keys = ON`)
- **Frontend:** Inertia.js v3, React 19, TypeScript, Tailwind CSS v4, Vite Plus, `Plus Jakarta Sans`, `lucide-react`, `qrcode.react`, `html5-qrcode`

## Menjalankan Secara Lokal (Zero Docker)

### Prasyarat
- Rust toolchain (`rustup` / `cargo`)
- Node.js (`>= 22.18`) & `pnpm`
- SQLite 3

### Langkah Setup

1. **Clone repository dan salin konfigurasi environment:**
   ```bash
   git clone https://github.com/DihaAnfeuNio/nesavent.git
   cd nesavent
   cp .env.example .env
   ```
   Pastikan `DB_CONNECTION=sqlite` dan `DATABASE_URL=sqlite://storage/app/database.sqlite?mode=rwc` aktif di `.env` (dan sesuaikan `APP_KEY` bila perlu).

2. **Pasang dependensi frontend dan build aset produksi:**
   ```bash
   pnpm install
   npm run build
   ```

3. **Jalankan migrasi dan seeder UNESA:**
   ```bash
   cargo run -- migrate
   cargo run -- db:seed
   ```
   Perintah `db:seed` bersifat idempoten dan menyiapkan akun demo serta 5 event publik di Kampus 1 Ketintang, Kampus 2 Lidah Wetan, Kampus 3 Moestopo (FKP), Kampus 5 Magetan, dan Online.

4. **Jalankan server aplikasi:**
   ```bash
   cargo run
   ```
   Buka http://localhost:8000 di browser.

   Untuk pengembangan frontend dengan *hot reload* Vite + backend + queue worker bersamaan:
   ```bash
   npm run dev
   ```

## Akun Demo Seeder

Semua akun demo hasil `cargo run -- db:seed` menggunakan password: `password`

| Peran | Email | Keterangan |
|---|---|---|
| Mahasiswa UNESA | `mahasiswa@mhs.unesa.ac.id` | NIM `23051204001`, Fakultas Teknik (FT), Kampus 1 Ketintang |
| Organizer BEM FT | `bem.ft@unesa.ac.id` | Pengurus BEM Fakultas Teknik UNESA (Approved) |
| Organizer UKM Tari & Seni | `ukm.tari@unesa.ac.id` | Pengurus UKM Tari & Seni UNESA (Approved) |
| Admin Platform | `admin@unesa.ac.id` | Administrator moderasi organizer & pemantauan event |

## Pengujian & Verifikasi

```bash
# Test suite Rust (29 test: domain, SQLite WAL, katalog, checkout paralel, dan check-in)
cargo test

# Pemeriksaan TypeScript, lint/format Vite Plus, dan build produksi
npm run types:check
npm run check
npm run build
```

## Dokumentasi & Roadmap Berikutnya

- [Arah Visual & Sistem Desain (DESIGN.md)](DESIGN.md)

Rencana pengembangan tahap berikutnya mencakup rate limiting & batas hold kuota, verifikasi email civitas UNESA, audit log, domain events & notifikasi antrean, multi-staf panitia organizer, kode promo & waitlist, ekspor presensi CSV & e-sertifikat otomatis, integrasi gateway pembayaran QRIS live, Durable Workflows, Reverb broadcasting, profil PostgreSQL, dan Inertia SSR.

## Lisensi

Proyek ini dirilis di bawah lisensi [MIT](LICENSE.md).
