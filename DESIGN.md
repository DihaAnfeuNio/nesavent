# DESIGN.md: Arah Visual Nesavent UNESA

Dokumen ini mendefinisikan identitas visual, karakter, palet warna, tipografi, motif, ritme tata letak, suara copywriting, dan batasan antarmuka untuk **Nesavent**.

---

## 1. Identitas & Audiens

- **Nama Produk:** Nesavent
- **Domain:** Platform independen tiket dan agenda kegiatan mahasiswa di lingkungan Universitas Negeri Surabaya (UNESA), bukan proyek resmi UNESA, di seluruh lokasi kampus: Kampus 1 Ketintang (Surabaya), Kampus 2 Lidah Wetan (Surabaya), Kampus 3 Moestopo (Surabaya), Kampus 5 Magetan (PSDKU), serta acara Online / Hybrid.
- **Pengguna Utama:**
  - Mahasiswa dan civitas akademika UNESA yang mencari seminar, festival, kompetisi, olahraga, seni budaya, dan pelatihan organisasi, lalu memesan e-tiket secara cepat di ponsel.
  - Panitia dan pengurus UKM, BEM, DPM, HMP, Fakultas/Prodi, serta komunitas kampus yang mengelola kuota multi-tier dan memindai QR check-in di gerbang masuk.
  - Pengunjung umum untuk acara terbuka serta Admin platform UNESA untuk moderasi penyelenggara.

## 2. Kepribadian & Mood

- **Karakter Visual:** Festival Kampus & Berkarakter. Menggabungkan kewibawaan institusi akademik UNESA dengan energi poster acara mahasiswa dan gelang tiket konser/seminar kampus.
- **Kualitas Utama:** Tegas, hangat, berstruktur seperti sobekan tiket fisik, kontras tinggi agar QR Code dan status kuota terbaca dalam hitungan detik di bawah cahaya aula maupun layar ponsel luar ruang.

## 3. Dial Antislop

Dial: ENERGY 2 / RHYTHM 2 / MOTION 2

- **ENERGY 2 (Balanced-Expressive):** Sambutan utama memakai blok biru navy UNESA berpadu aksen emas hangat dan tipografi judul yang tegas, sementara halaman transaksi, dompet tiket, dan scanner tetap bersih agar mata langsung menangkap aksi utama.
- **RHYTHM 2 (Consistent with Deliberate Breaks):** Halaman publik memadukan header banner asimetris, bilah filter datar, dan grid kartu event yang rapi; halaman detail acara memecah komposisi menjadi kolom narasi 7 bagian dan panel checkout sticky 5 bagian; layar check-in dan pembayaran menonjolkan kontras tinggi pada area pemindai/QR.
- **MOTION 2 (Purposeful Transitions):** Pergeseran halus saat kartu event disorot (`hover`), pembukaan dialog zoom QR, dan umpan balik transisi status check-in atau toast. Tanpa animasi berulang (*loop*) dan seluruh gerak non-esensial berhenti saat `prefers-reduced-motion: reduce`.

## 4. Palet Warna

Palet dibatasi pada 2 warna inti, 1 warna aksen terukur, warna netral permukaan, serta warna status semantik fungsional. Seluruh pasangan teks dan latar wajib memenuhi kontras WCAG AA (minimal 4.5:1 untuk teks normal, 3:1 untuk teks besar).

### Warna Inti & Permukaan
- **Inti 1 (UNESA Academic Navy):**
  - `--unesa-navy`: `#0F2A5F` (aksen garis atas header, footer institusional, poster tipografis, tombol utama, teks penekanan akademik)
  - `--unesa-navy-deep`: `#091B40` (tepi gelap header, dasar poster gradien terarah, menu seluler)
- **Inti 2 (Permukaan Terang Bersih):**
  - `--background`: `#F8FAFC` (kanvas halaman utama)
  - `--card`: `#FFFFFF` (kartu event, panel checkout, tabel data)
  - `--foreground`: `#0F172A` (teks utama)
  - `--muted`: `#F1F5F9` / `--muted-foreground`: `#475569` (keterangan sekunder dengan rasio kontras terjaga)
  - `--secondary`: `#EEF2F8` / `--secondary-foreground`: `#0F2A5F` (latar badge kampus dan panel ringkas)
  - `--border`: `#E2E8F0` / `--input`: `#CBD5E1`

### Warna Aksen Tunggal (1 Deliberate Accent)
- **UNESA Warm Gold:**
  - `--unesa-gold`: `#D99B16` (digunakan hemat hanya pada CTA prioritas tinggi seperti pesan/klaim tiket, penanda `Khusus Civitas UNESA`, dan aksen navigasi kunci)
  - `--unesa-gold-soft`: `#FEF6DF` / `--accent-foreground`: `#7A4E05` (latar lembut untuk label khusus civitas dan sorotan hangat ber-kontras aman)

### Warna Status Semantik (Hanya untuk Status Nyata)
- **Valid / Tayang / Lunas / Hadir:** Hijau zamrud (`#047857` teks pada latar `#ECFDF5`, border `#6EE7B7`)
- **Menunggu Bayar / Penjualan Ditutup / Peringatan:** Amber (`#B45309` teks pada latar `#FFFBEB`, border `#FCD34D`)
- **Dibatalkan / Habis / Ditolak / Ditangguhkan:** Merah (`#DC2626` teks pada latar `#FEF2F2`, border `#FCA5A5`)

## 5. Tipografi

- **Target Sans-Serif Utama:** `Plus Jakarta Sans`
  - *Alasan karakter merek:* Bentuk huruf geometris-humanis dengan bukaan lebar menjaga keterbacaan judul acara Bahasa Indonesia yang panjang, nyaman di mata mahasiswa pada layar ponsel, dan terasa lebih hidup dibanding font bawaan standar.
  - *Status implementasi:* Aktif di [app.css](file:///Users/nio/Coding/nesavent/resources/css/app.css) melalui `@fontsource-variable/plus-jakarta-sans`.
- **Monospace Fungsional:** `ui-monospace`, `SFMono-Regular`, `Menlo`, `Consolas`
  - *Alasan karakter merek:* Digunakan khusus pada data mesin agar mudah dibedakan digitnya saat verifikasi gerbang: kode tiket (`NSV-XXXX-XXXX`), kode pesanan (`ORD-...`), NIM (10-12 digit), penghitung mundur (`MM:SS`), dan payload QR `v1....`. Tidak digunakan untuk judul dekoratif.

## 6. Motif Identitas (Identity Motif)

1. **Struktur Kartu Tiket & Stub:** Kartu e-tiket (`TicketQrCard`) dan ringkasan pembayaran menggunakan kepala kartu navy solid berisi identitas tier/event yang dipisahkan tegas dari area QR putih bersih berbingkai, menyerupai tiket masuk acara fisik.
2. **Poster Tipografis Bernomor Kampus UNESA:** Ketika penyelenggara belum mengunggah poster gambar, area poster menampilkan bidang navy terarah dengan kode fakultas dan nama penyelenggara agar kartu acara tetap memiliki identitas UNESA yang konsisten.
3. **Satu Titik Fokus per Layar:** Setiap halaman menonjolkan satu aksi utama yang paling menentukan keputusan pengguna (cari event di katalog, pilih tier & pesan di detail event, selesaikan QRIS di layar bayar, perbesar QR di dompet tiket, pindai/input kode di layar check-in).

## 7. Permukaan, Radius, Bayangan, Kaca & Gerak (Dose Caps)

- **Hierarki Radius:** Skala bertingkat dari `--radius: 0.625rem` (`sm: 6px`, `md: 8px`, `lg: 10px`, `xl: 14px`, `2xl: 18px`). Badge status berbentuk tag/kapsul kecil secukupnya; kartu, tombol, dan input mempertahankan sudut terstruktur agar peran setiap kontrol mudah dibedakan.
- **Bayangan Selektif:** Elemen datar memakai border tipis (`1px`). Bayangan menengah dipakai terbatas pada panel checkout sticky, header sticky, modal dialog, dan kartu event saat disorot.
- **Glassmorphism Terbatas:** Efek `backdrop-blur` dibatasi maksimal 1-2 elemen fungsional (badge kategori di atas foto poster dan backdrop dialog modal).
- **Tanpa Glow & Tanpa Animasi Berulang:** Tidak ada cahaya dekoratif (*glow*) di kartu/tombol/badge, tidak ada garis latar grid kertas grafik, dan tidak ada titik status berkedip tanpa data live nyata.

## 8. Suara & Copywriting (Bahasa Indonesia UNESA)

- **Nada Bahasa:** Bahasa Indonesia alami, ringkas, informatif, dan dekat dengan keseharian mahasiswa serta panitia kampus UNESA.
- **Aturan Teks:**
  - Tidak menggunakan karakter em dash pada teks UI, judul, maupun dokumentasi copy. Gunakan koma, titik, titik dua, atau tanda kurung.
  - Tidak memakai CTA generik (*Get Started*, *Explore*, *Pelajari Lebih Lanjut*) maupun kata pemasaran kosong (*Revolusioner*, *Seamless*, *Terbaik di Kelasnya*). Gunakan kata kerja spesifik sesuai alur transaksi: `Cari Event`, `Klaim E-Tiket Gratis`, `Lanjut ke Pembayaran QRIS`, `Simulasikan Pembayaran Berhasil`, `Perbesar QR`, `Verifikasi & Check-in`, `Publikasikan Event`.
  - Tidak ada angka statistik palsu, testimoni fiktif, atau klaim keamanan tanpa bukti. Angka yang tampil harus berasal langsung dari query database (`available_quota`, `sold_count`, `checked_in`, `total_revenue_idr`).

## 9. Komposisi & Fokus Tiap Layar

- **Beranda (`/`):** Portal depan berkarakter visual-first dengan banner penuh tanpa teks tumpang tindih (panah kiri/kanan muncul hanya saat kursor di atas banner dan swipe di ponsel, plus titik indikator minimal), bilah pencarian singkat, deretan 6 ikon kategori ringkas, dan grid kartu rekomendasi minimalis.
- **Katalog Publik (`/events`):** Header ringkas dengan formulir pencarian, pemilih urutan (`soonest`, `newest`, `price_asc`, `free_first`), paginasi 9 event per halaman, dan tombol toggle filter seluler (`< 1024px`), diikuti tata letak 2 kolom di desktop (`>= 1024px`) berupa panel filter kiri sticky (`Kampus`, `Harga`, `Kategori`, `Fakultas`, `Target Peserta`, `Reset`) dan area kanan berisi jumlah hasil, chip filter aktif, serta grid kartu event minimalis 1/2/3 kolom beserta *empty state* yang membedakan hasil filter kosong vs belum ada acara tayang.
- **Event Tersimpan (`/saved`):** Daftar event yang disimpan oleh pengguna melalui tombol simpan pada kartu katalog atau halaman detail event.
- **Kalender Agenda (`/calendar`):** Tampilan kalender bulanan 7 kolom (`Sen` s.d. `Min`) di desktop dan pemilih tanggal ringkas di ponsel, lengkap dengan navigasi bulan dan filter kampus serta daftar agenda per tanggal atau sebulan penuh.
- **Direktori Penyelenggara (`/organizers`):** Daftar UKM, BEM, DPM, HMP, fakultas, dan komunitas terverifikasi dengan filter kiri sticky (`Kampus`, `Jenis Organisasi`, `Fakultas`) serta kartu ringkas yang tertaut ke profil penyelenggara (`/organizers/{slug}`).
- **Cek Sertifikat (`/certificates`):** Formulir publik pencarian kode sertifikat `NSV-CERT-...` yang langsung mengarahkan ke halaman verifikasi (`/certificates/{code}`).
- **Halaman Informasi & Legal (`/buat-event`, `/bantuan`, `/tentang`, `/privacy`, `/terms`):** Alur onboarding panitia untuk pengunjung, pusat bantuan FAQ berbasis akordion, penjelasan status independen Nesavent beserta cakupan 5 area kampus UNESA, serta Kebijakan Privasi dan Syarat & Ketentuan.
- **Detail Event & Checkout (`/events/{slug}`):** Komposisi asimetris 7:5 di desktop (poster, metadata kampus/fakultas/lokasi/penyelenggara, deskripsi acara, metadata JSON-LD Event di kiri; pemilih tier multi-harga, pengisian nama/NIM plus pertanyaan pendaftaran kustom dari organizer per peserta, dan ringkasan pembayaran sticky di kanan).
- **Pembayaran QRIS Simulasi (`/orders/{code}/pay`):** Penanda jelas *Mode Simulasi Pembayaran QRIS*, timer mundur `MM:SS`, kode QRIS berlatar putih bersih, rincian biaya transparan, dan tombol bayar/batal eksplisit.
- **Dompet E-Tiket (`/tickets`):** Bagian pesanan tertunda di atas (jika ada), kartu e-tiket dengan QR Code yang dapat diperbesar lewat modal layar penuh di ponsel, ubah data peserta/transfer tiket sebelum check-in, riwayat pesanan beserta unduh Kuitansi PDF dan pengajuan refund, lengkap dengan cache offline `localStorage` dan banner status saat perangkat luring (PWA `manifest.webmanifest` + `sw.js`).
- **Portal Organizer & Scanner Check-in (`/organizer`, `/check-in`):** Dirancang berdasarkan tugas utama panitia: edit profil publik & logo organisasi, statistik penjualan & LPJ (kuota, pendapatan bersih, pembeli unik, persentase check-in, rincian per tier, tren 14 hari), builder pertanyaan checkout kustom, tabel peserta & jawaban kustom, unggah latar JPEG e-sertifikat A4 lanskap kustom, siaran pengumuman email peserta, tinjau refund & pengajuan pencairan dana (`PayoutRequest`), kontrol siklus acara (`draft` / `published` / `closed` / `cancelled`), optimasi poster WebP di browser sebelum unggah, serta layar check-in dengan pemindai kamera + input manual kode `NSV-...`, umpan balik hasil instan (hijau valid, kuning duplikat, merah ditolak).
- **SEO Publik (`/robots.txt`, `/sitemap.xml`, `/og-default.png`):** Memberi indeks mesin pencari untuk seluruh event tayang dan profil organizer disetujui tanpa memindeks halaman internal/transaksi, disertai gambar OpenGraph default `1200x630`.
- **Panel Admin (`/admin`):** Antrean moderasi pengajuan organizer (Setujui, Tolak dengan alasan wajib, Tangguhkan, Aktifkan Lagi), tab pemantauan seluruh event kampus lengkap dengan kurasi banner sorotan beranda, tab pencairan dana organizer, dan log audit.

## 10. Aset Visual & Placeholder Jujur

- **Identitas Logo:** Menggunakan mark tiket miring berhuruf `N` dalam biru dan emas di [logo.webp](file:///Users/nio/Coding/nesavent/public/logo.webp) berdampingan dengan wordmark `Nesavent`, serta turunan ikon [icon-192.png](file:///Users/nio/Coding/nesavent/public/icon-192.png), [icon-512.png](file:///Users/nio/Coding/nesavent/public/icon-512.png), [apple-touch-icon.png](file:///Users/nio/Coding/nesavent/public/apple-touch-icon.png), dan [favicon.ico](file:///Users/nio/Coding/nesavent/public/favicon.ico).
- **Ikon UI Open-Source (Phosphor Icons):** Menggantikan ikon default dengan [icons.tsx](file:///Users/nio/Coding/nesavent/resources/js/components/icons.tsx) berbasis `@phosphor-icons/react/ssr` (lisensi MIT): bobot `duotone` untuk ikon kategori, kartu, lencana kampus, dan status, serta bobot `bold` untuk panah navigasi dan kontrol aksi kecil.
- **Foto & Ilustrasi:** Poster event berasal dari unggahan organizer atau poster tipografis UNESA berbasis data acara nyata. Tidak menggunakan ilustrasi stok generik, avatar buatan, atau foto profil fiktif.

## 11. Responsif & Aksesibilitas

- **Tiga Rentang Tata Letak:**
  1. **Ponsel (< 640px):** 1 kolom penuh, navigasi runtuh ke menu seluler dengan tombol berlabel jelas (`Buka menu navigasi` / `Tutup menu navigasi`), tombol aksi lebar penuh.
  2. **Tablet / Laptop Kecil (640px - 1024px):** Grid 2 kolom untuk katalog, filter, dan formulir berpasangan agar tidak terlalu lebar atau berdesakan.
  3. **Desktop (>= 1024px):** Grid katalog 3 kolom, tata letak detail 7:5, dan tabel penuh di portal organizer/admin.
- **Target Sentuh & Overflow:** Kontrol interaktif utama memenuhi tinggi/area sentuh minimal 44x44px dengan jarak antar tombol memadai, serta nol *horizontal overflow* di seluruh breakpoint.
- **Semantik & Aksesibilitas:** Elemen aksi memakai `<button>`, navigasi memakai `<Link>` (`<a>`), setiap kontrol ikon memiliki `aria-label`, setiap input memiliki `<label>`, kontrol aktif menampilkan `cursor: pointer` dan kontrol nonaktif menampilkan `cursor: not-allowed`, dialog mendukung tombol `Escape`, indikator fokus keyboard terlihat jelas, dan setiap `<img>` memiliki rasio/dimensi tetap.
