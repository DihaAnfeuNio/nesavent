# nesavent v2 Upgrade Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Upgrade **nesavent** from its verified v1 MVP into a production-ready, event-driven, real-time UNESA campus ticketing platform — covering rate limiting & anti-spam hold caps, UNESA email verification, audit logs, queued events/notifications, multi-staff organizer teams, tier sales schedules + promo codes + waitlist, public organizer profiles + `.ics` + offline-friendly e-ticket downloads, attendance CSV export + automatic e-certificates, live QRIS payment gateway webhooks, Durable Workflows, Reverb WebSocket broadcasting + offline-resilient check-in, optional PostgreSQL row-level locking, and Inertia SSR + OpenGraph sharing.

**Architecture:** Extends the existing **Laravel Rust** (`laravel/rust-framework`) monolith (`Tokio` + `Axum` + `SQLx` + `Inertia.js` + React/TypeScript/Tailwind CSS v4) while preserving zero-Docker SQLite WAL mode for local development and adding an optional PostgreSQL + Redis + Reverb production profile. All cross-cutting side effects move to Laravel Rust domain events (`#[derive(Event)]`), `#[listener]` handlers, queued `#[job]` workers, and deterministic `#[workflow]` state machines, with explicit `.with(...)` eager-loading and atomic quota/check-in invariants enforced at the database layer.

**Tech Stack:** Official Laravel Rust (`laravel/rust-framework`, `database-sqlite` dev default / `database-postgres` prod option), SQLite WAL / PostgreSQL, Tokio, Axum, Laravel Rust Queue / Events / Workflows / Broadcasting (Reverb), Inertia.js v3 (with SSR support), React 19 + TypeScript + Tailwind CSS v4 + `shadcn/ui`, `qrcode.react`, `html5-qrcode`, `lucide-react`, `#[laravel::test]` feature & concurrency tests.

**Baseline Spec & MVP Plan:**
- [2026-12-08-nesavent-design.md](file:///Users/nio/Coding/nesavent/docs/superpowers/specs/2026-12-08-nesavent-design.md)
- [2026-12-08-nesavent.md](file:///Users/nio/Coding/nesavent/docs/superpowers/plans/2026-12-08-nesavent.md)

## Global Constraints

- Preserve all v1 invariants: zero N+1 queries (explicit `.with(...)` eager-loading), forward-only Rust migrations under `database/migrations/`, atomic quota and check-in protections, constant-time signature verification, and natural Bahasa Indonesia UI copy tailored to UNESA students.
- Keep `src/lib.rs` and every `mod.rs` explicitly updated when adding `#[job]`, `#[workflow]`, `#[listener]`, `#[command]`, or `#[policy]` modules—Laravel Rust discovers attributes only in compiled modules.
- Store only owned values/IDs (never borrowed references) in Event, Job, and Workflow structs. Wrap all non-deterministic reads and side effects inside `run.step(...)` in Durable Workflows.
- Keep `SQLite` (`database-sqlite` + WAL) as the default zero-Docker local development & test setup; PostgreSQL (`database-postgres`) must be cleanly selectable via Cargo feature and `DB_CONNECTION=postgres`.
- Every task must follow TDD: write failing tests first (`#[laravel::test]`), confirm failure, implement minimal clean code, verify all tests pass, and verify `npm run types:check`, `npm run check`, and `npm run build` (plus `npm run build:ssr` in Phase 4).
- For every UI, copywriting, CSS, or responsive task: read `DESIGN.md` (`Dial: ENERGY 2 / RHYTHM 2 / MOTION 2`) for direction first, apply `antislop` Mode 1 (DURING) across `antislop-ui`, `antislop-copywriting`, `antislop-layoutmobile`, and `antislop-code`, and conclude with the Delivery Gate PASS/FAIL report.

## Review Focus

1. **Promo code oversubscription race:** Concurrent checkouts using a promo code with `max_uses - used_count == 1` must allow strictly 1 redemption and reject others cleanly without exceeding `max_uses`. *(Pinned in Task 5.)*
2. **Payment webhook replay & expiry race:** Duplicate webhook deliveries or a late settlement webhook arriving concurrently with expiry release must process idempotently via `payment_webhook_events` and never issue duplicate tickets or corrupt `sold_count` / `reserved_count`. *(Pinned in Task 8.)*
3. **`scanner_staff` privilege escalation:** Team members with role `scanner_staff` must access `GET/POST /organizer/events/{event}/check-in` cleanly while receiving `403` on event edits, deletions, status transitions, tier mutations, and team management. *(Pinned in Task 4.)*
4. **Certificate issuance guard:** Certificates must be generated/downloaded ONLY for tickets with `status == 'valid'` AND `checked_in_at IS NOT NULL`; cancelled or un-checked-in tickets must fail with 403/422. *(Pinned in Task 7.)*
5. **Offline check-in duplicate sync resolution:** Scanning offline and later syncing to server must preserve the earliest check-in timestamp, reject duplicates cleanly across devices, and never silently admit a cancelled ticket. *(Pinned in Task 10.)*
6. **SSR hydration parity & security:** Enabling `INERTIA_SSR=true` must produce zero React hydration mismatch warnings on pages with countdowns or localized dates, and `#[serde(skip)]` must continue to protect all auth/verification secrets. *(Pinned in Tasks 2, 12.)*

---

## File Structure Map

- **Phase 1 (Security, Credibility & Event-Driven Foundations):**
  - `src/http/middleware/` & `src/routes/web.rs` — Rate limiting configuration and middleware wiring.
  - `database/migrations/*_create_audit_logs_table.rs`, `src/models/audit_log.rs`, `src/services/audit.rs` — Audit log schema, model, and helper.
  - `src/http/handlers/verification.rs` & `resources/js/pages/Auth/VerifyEmail.tsx` — UNESA email verification flow.
  - `src/events/`, `src/listeners/`, `src/jobs/`, `src/lib.rs`, `src/console/mod.rs` — Domain events, async listeners, email/reminder jobs, and H-1 scheduler.
- **Phase 2 (UNESA Product Features & UX):**
  - `database/migrations/*_create_organizer_members_table.rs`, `src/models/organizer_member.rs`, `src/policies/event_policy.rs`, `src/http/handlers/organizer_team.rs`, `resources/js/pages/Organizer/Team.tsx` — Multi-staff panitia RBAC.
  - `database/migrations/*_create_promo_codes_and_waitlists.rs`, `src/models/promo_code.rs`, `src/models/event_waitlist.rs`, `src/services/ordering.rs`, `resources/js/pages/Organizer/Events/Show.tsx`, `resources/js/components/unesa/CheckoutDrawer.tsx` — Tier schedules, promo codes, waitlist.
  - `src/http/handlers/organizers.rs`, `resources/js/pages/Organizers/Show.tsx`, `resources/js/components/unesa/TicketQrCard.tsx` — Public organizer page, `.ics` export, client PNG e-ticket export.
  - `database/migrations/*_create_certificates_table.rs`, `src/models/certificate.rs`, `src/services/exports.rs`, `src/services/certificates.rs`, `src/http/handlers/certificates.rs`, `resources/js/pages/Certificates/Verify.tsx` — Attendance CSV/XLSX export & e-certificates.
- **Phase 3 (Live Payments & Laravel Rust Showcase):**
  - `database/migrations/*_create_payment_webhook_events_table.rs`, `src/services/payment/midtrans.rs`, `src/services/payment/xendit.rs`, `src/http/handlers/payment_webhooks.rs`, `src/routes/api.rs` — Live QRIS gateways & signed webhook handler.
  - `database/migrations/*_create_workflow_tables.rs`, `src/workflows/mod.rs`, `src/workflows/order_hold.rs` — Durable Workflows for 15-minute checkout holds.
  - `src/routes/channels.rs`, `src/events/broadcasts.rs`, `resources/js/pages/Events/Show.tsx`, `resources/js/pages/Organizer/CheckIn.tsx` — Reverb WebSocket channels & offline-resilient check-in cache/sync.
- **Phase 4 (Production Scale & Performance):**
  - `Cargo.toml`, `.env.example`, `docker-compose.yml`, `src/services/db_tx.rs` — Backend-agnostic transaction/locking abstraction for SQLite WAL & PostgreSQL `FOR UPDATE`.
  - `resources/views/app.html`, `resources/js/ssr.tsx`, `resources/js/pages/Orders/Pay.tsx`, `resources/js/pages/Events/Show.tsx` — SSR hydration fixes & dynamic OpenGraph metadata.

---

## Phase 1: Keamanan, Kredibilitas & Event-Driven Foundations

### Task 1: Rate Limiting & Anti-Spam Quota Hold Protection

**Files:**
- Modify: `src/routes/web.rs`, `src/services/ordering.rs`, `src/http/handlers/checkout.rs`
- Test: `tests/rate_limit_and_hold_cap_test.rs`

**Interfaces:**
- Consumes: Laravel Rust rate-limiting middleware and `reserve_tickets` (`src/services/ordering.rs`).
- Produces:
  - Per-IP/user throttle rules: `/login` & `/register` (e.g. 10 req/min), `POST /events/{event}/checkout` (10 req/min), `POST /organizer/events/{event}/check-in` (120 req/min).
  - Global pending hold limit per user (`MAX_ACTIVE_PENDING_ORDERS_PER_USER = 3`) enforced inside `BEGIN IMMEDIATE` in `reserve_tickets` so one account cannot hoard unpaid holds across events.

- [ ] **Step 1: Write failing tests in `tests/rate_limit_and_hold_cap_test.rs`**
  - Assert rapid burst requests to `POST /login` and `POST /events/{event}/checkout` return `429 Too Many Requests` with Indonesian throttle feedback.
  - Assert a user with 3 active `pending` orders across events receives a clean `422` validation error when attempting a 4th `pending` hold, and succeeds again once one expires or is cancelled/paid.
- [ ] **Step 2: Run test to verify failure**
  Run: `cargo test rate_limit_and_hold_cap` → Expected: FAIL.
- [ ] **Step 3: Implement rate limiters and pending-order cap**
  Configure rate limiters in `src/app.rs` / `src/routes/web.rs` and add the active pending-order count check inside `reserve_tickets` in `src/services/ordering.rs`.
- [ ] **Step 4: Run tests to verify pass**
  Run: `cargo test rate_limit_and_hold_cap` → Expected: PASS.
- [ ] **Step 5: Commit**
  ```bash
  git add src/routes/web.rs src/app.rs src/services/ordering.rs src/http/handlers/checkout.rs tests/rate_limit_and_hold_cap_test.rs
  git commit -m "feat: add endpoint rate limiting and per-user active pending hold cap"
  ```

---

### Task 2: Verifikasi Email Civitas UNESA & Audit Log

**Files:**
- Create: `database/migrations/*_create_audit_logs_table.rs`, `src/models/audit_log.rs`, `src/services/audit.rs`, `src/http/handlers/verification.rs`, `resources/js/pages/Auth/VerifyEmail.tsx`
- Modify: `src/models/mod.rs`, `src/models/user.rs`, `src/domain/unesa.rs`, `src/http/handlers/auth.rs`, `src/http/handlers/admin.rs`, `src/http/handlers/organizer_events.rs`, `src/routes/web.rs`, `resources/js/pages/Admin/Dashboard.tsx`, `resources/js/pages/Profile/Edit.tsx`
- Test: `tests/email_verification_and_audit_log_test.rs`

**Interfaces:**
- Consumes: `User`, `AdminPolicy`, `Organizer`, `Event`.
- Produces:
  - Signed email verification routes (`GET /email/verify`, `GET /email/verify/{id}/{hash}`, `POST /email/verification-notification`) + configurable `UNESA_REQUIRE_VERIFIED_EMAIL` flag so `@mhs.unesa.ac.id` / `@unesa.ac.id` accounts require verified email (or valid NIM + faculty) before purchasing `unesa_only` events.
  - `audit::record(actor_user_id, action, target_type, target_id, metadata, ip) -> laravel::Result<()>` logging admin approvals/rejections/suspensions, event cancellations, and published tier quota edits.
  - Admin Dashboard tab **"Log Audit"** displaying actor, action, target, timestamp, and metadata.

- [ ] **Step 1: Write failing tests in `tests/email_verification_and_audit_log_test.rs`**
  - Assert unverified `@mhs.unesa.ac.id` user (without verified email) cannot bypass `unesa_only` when strict verification is enabled, and clicking the signed verification link sets `email_verified_at` and grants eligibility.
  - Assert admin approve/reject/suspend and organizer event cancellation create immutable `audit_logs` rows visible on `GET /admin`.
- [ ] **Step 2: Run test to verify failure**
  Run: `cargo test email_verification_and_audit_log` → Expected: FAIL.
- [ ] **Step 3: Implement migrations, `AuditLog` model/service, verification routes, and Admin Audit tab**
  Create forward-only migration for `audit_logs`, wire signed verification routes in `src/routes/web.rs`, record audit entries in handlers/services, and build `VerifyEmail.tsx` + Audit tab in `Admin/Dashboard.tsx`.
- [ ] **Step 4: Run migrations, tests, and frontend checks**
  Run: `cargo run -- migrate && cargo test email_verification_and_audit_log && npm run types:check && npm run check` → Expected: PASS.
- [ ] **Step 5: Commit**
  ```bash
  git add database/migrations src/models src/services/audit.rs src/http/handlers src/routes/web.rs resources/js tests/email_verification_and_audit_log_test.rs
  git commit -m "feat: add UNESA email verification and admin/organizer audit log"
  ```

---

### Task 3: Events, Listeners & Queued Notifications (`src/events/`, `src/listeners/`, `src/jobs/`)

**Files:**
- Create: `src/events/order_paid.rs`, `src/events/organizer_status_changed.rs`, `src/events/event_cancelled.rs`, `src/listeners/send_order_ticket_email.rs`, `src/listeners/send_organizer_status_email.rs`, `src/listeners/send_event_cancelled_notices.rs`, `src/jobs/send_event_h1_reminders.rs`, `src/jobs/mod.rs`
- Modify: `src/lib.rs`, `src/events/mod.rs`, `src/listeners/mod.rs`, `src/console/mod.rs`, `src/services/ordering.rs`, `src/services/event_lifecycle.rs`, `src/http/handlers/admin.rs`
- Test: `tests/events_and_notifications_test.rs`

**Interfaces:**
- Consumes: `Order`, `Ticket`, `Organizer`, `Event`, `User`.
- Produces:
  - Domain events (`OrderPaid { order_id }`, `OrganizerStatusChanged { organizer_id, status }`, `EventCancelled { event_id }`) dispatched cleanly after DB transactions commit.
  - Queued listeners sending Indonesian transactional emails (e-ticket summary + QR link, organizer status decisions, cancellation notice) using `laravel::mail` (`MAIL_MAILER=log` in dev).
  - Scheduled job `SendEventH1Reminders` registered hourly in `src/console/mod.rs` finding events starting in 23–25 hours and notifying valid ticket holders once (idempotent via `reminder_sent_at` column on `tickets` or `events`).

- [ ] **Step 1: Write failing tests in `tests/events_and_notifications_test.rs`**
  - Using `queue::fake()` / `mail::fake()`, assert completing payment dispatches `OrderPaid` and queues the e-ticket receipt email.
  - Assert admin approval/rejection dispatches `OrganizerStatusChanged` and queues notification email with rejection reason when rejected.
  - Assert `SendEventH1Reminders` notifies valid ticket holders for events ~24h away and does not double-send on a second run.
- [ ] **Step 2: Run test to verify failure**
  Run: `cargo test events_and_notifications` → Expected: FAIL.
- [ ] **Step 3: Implement events, listeners, jobs, `reminder_sent_at` migration, and schedule hook**
  Ensure all modules are declared in `src/lib.rs` and `mod.rs` and dispatch events only *after* `with_immediate_tx` commits.
- [ ] **Step 4: Run tests to verify pass**
  Run: `cargo test events_and_notifications` → Expected: PASS.
- [ ] **Step 5: Commit**
  ```bash
  git add database/migrations src/lib.rs src/events src/listeners src/jobs src/console src/services src/http/handlers/admin.rs tests/events_and_notifications_test.rs
  git commit -m "feat: add domain events, queued notification listeners, and H-1 reminder job"
  ```

---

## Phase 2: Fitur Produk Kampus UNESA & Pengalaman Pengguna

### Task 4: Multi-Staf Panitia per Organizer (`organizer_members`)

**Files:**
- Create: `database/migrations/*_create_organizer_members_table.rs`, `src/models/organizer_member.rs`, `src/http/handlers/organizer_team.rs`, `resources/js/pages/Organizer/Team.tsx`
- Modify: `src/models/mod.rs`, `src/domain/unesa.rs`, `src/policies/event_policy.rs`, `src/http/middleware/`, `src/http/handlers/organizer_events.rs`, `src/http/handlers/checkin.rs`, `src/http/middleware/handle_inertia_requests.rs`, `src/routes/web.rs`, `resources/js/layouts/DashboardLayout.tsx`
- Test: `tests/organizer_team_members_test.rs`

**Interfaces:**
- Consumes: `Organizer`, `User`, `Event`.
- Produces:
  - `OrganizerMemberRole` (`owner` | `manager` | `scanner_staff`) stored in `organizer_members` with unique `(organizer_id, user_id)` and backfill migration inserting existing `organizers.user_id` as `owner`.
  - Updated policy checks: `owner` manages team + events + check-in; `manager` manages events/tiers + check-in; `scanner_staff` ONLY accesses `/organizer` (read-only list) and `/organizer/events/{event}/check-in` (`403` on event create/edit/delete/status/tiers).
  - Routes: `GET /organizer/team`, `POST /organizer/team`, `PATCH /organizer/team/{member}`, `DELETE /organizer/team/{member}` (invite by registered email).

- [ ] **Step 1: Write failing tests in `tests/organizer_team_members_test.rs`**
  - Assert owner can invite another registered user as `scanner_staff` or `manager`.
  - Assert `scanner_staff` can GET `/organizer/events/{event}/check-in` and POST valid QR/manual check-in, but receives `403` on `PATCH /organizer/events/{event}`, `POST /tiers`, `POST /status`, and `POST /organizer/team`.
  - Assert removing a team member immediately revokes portal & check-in access (`403`).
- [ ] **Step 2: Run test to verify failure**
  Run: `cargo test organizer_team_members` → Expected: FAIL.
- [ ] **Step 3: Implement migration, `OrganizerMember` model, policies, team handler, and `Organizer/Team.tsx`**
  Ensure shared `auth.organizer` prop reflects membership role cleanly for `AppLayout` / `DashboardLayout` navigation.
- [ ] **Step 4: Run migrations, tests, and frontend checks**
  Run: `cargo run -- migrate && cargo test organizer_team_members && npm run types:check && npm run check` → Expected: PASS.
- [ ] **Step 5: Commit**
  ```bash
  git add database/migrations src/models src/domain/unesa.rs src/policies src/http src/routes/web.rs resources/js tests/organizer_team_members_test.rs
  git commit -m "feat: add multi-staff organizer team roles and scanner permissions"
  ```

---

### Task 5: Jadwal Penjualan Tier (Early Bird), Kode Voucher/Promo & Waitlist

**Files:**
- Create: `database/migrations/*_create_promo_codes_and_waitlists.rs`, `src/models/promo_code.rs`, `src/models/event_waitlist.rs`, `src/http/handlers/promo_codes.rs`, `src/http/handlers/waitlist.rs`, `src/jobs/notify_waitlist.rs`
- Modify: `src/models/mod.rs`, `src/models/order.rs`, `src/services/ordering.rs`, `src/http/handlers/organizer_events.rs`, `src/http/handlers/checkout.rs`, `src/routes/web.rs`, `resources/js/pages/Organizer/Events/Show.tsx`, `resources/js/components/unesa/CheckoutDrawer.tsx`
- Test: `tests/promo_codes_and_waitlist_test.rs`

**Interfaces:**
- Consumes: `TicketTier` (`sales_start_at`, `sales_end_at`), `Order`, `Event`.
- Produces:
  - Tier sales-window inputs (`sales_start_at`, `sales_end_at`) in `Organizer/Events/Show.tsx` and clear window state labels in `CheckoutDrawer.tsx`.
  - `PromoCode` (`code` uppercase unique per event, `discount_type`: `fixed_idr` | `percent`, `discount_value`, `max_uses`, `used_count`, `expires_at`, `is_active`, CHECK `used_count <= max_uses`) + order columns (`promo_code_id`, `discount_idr`).
  - Atomic conditional promo usage increment inside `BEGIN IMMEDIATE` reservation + decrement/restore on order expiry/cancellation.
  - `POST /events/{event}/tiers/{ticket_tier}/waitlist` for sold-out tiers + `NotifyWaitlistJob` dispatched when expired/cancelled orders free up quota.

- [ ] **Step 1: Write failing tests in `tests/promo_codes_and_waitlist_test.rs`**
  - Assert checkout outside `sales_start_at..=sales_end_at` fails with `422`.
  - Assert applying a valid promo code reduces `total_idr` (never below `0`); concurrent 5-way checkout on a promo code with `max_uses = 1` succeeds for strictly 1 promo use; expired/cancelled promo order restores `used_count`.
  - Assert joining waitlist on a sold-out tier succeeds and quota release triggers waitlist notification job.
- [ ] **Step 2: Run test to verify failure**
  Run: `cargo test promo_codes_and_waitlist` → Expected: FAIL.
- [ ] **Step 3: Implement migrations, models, atomic promo/waitlist logic, and UI controls**
- [ ] **Step 4: Run migrations, tests, and frontend checks**
  Run: `cargo run -- migrate && cargo test promo_codes_and_waitlist && npm run types:check && npm run check` → Expected: PASS.
- [ ] **Step 5: Commit**
  ```bash
  git add database/migrations src/models src/services/ordering.rs src/http/handlers src/jobs src/routes/web.rs resources/js tests/promo_codes_and_waitlist_test.rs
  git commit -m "feat: add tier sales windows, atomic promo codes, and sold-out waitlist"
  ```

---

### Task 6: Halaman Profil Publik Organizer (`/organizers/{slug}`), Unduh E-Tiket (PNG) & Add to Calendar (`.ics`)

**Files:**
- Create: `src/http/handlers/organizers.rs`, `resources/js/pages/Organizers/Show.tsx`
- Modify: `src/http/handlers/events.rs`, `src/http/handlers/mod.rs`, `src/routes/web.rs`, `resources/js/pages/Events/Show.tsx`, `resources/js/components/unesa/EventCard.tsx`, `resources/js/components/unesa/TicketQrCard.tsx`
- Test: `tests/public_organizer_and_ics_test.rs`

**Interfaces:**
- Consumes: `Organizer`, `Event`, `TicketTier`.
- Produces:
  - `GET /organizers/{organizer}` (`Organizer` route key `slug`) rendering `Organizers/Show` for `approved` organizers (404 for `pending`/`rejected`, friendly suspended banner for `suspended`) with active upcoming events & past event archive.
  - `GET /events/{event}/calendar.ics` returning `Content-Type: text/calendar; charset=utf-8` with UTC DTSTART/DTEND, summary, venue, and event URL.
  - `Unduh E-Tiket (PNG)` client-side SVG-to-Canvas PNG export button in `TicketQrCard.tsx` rendering event title, attendee name, `ticket_code`, and crisp high-contrast QR code onto a white card.

- [ ] **Step 1: Write failing tests in `tests/public_organizer_and_ics_test.rs`**
  - Assert `GET /organizers/{slug}` returns 200 for `approved` organizer with only its `published`/`closed` events, and 404 for `pending`/`rejected`.
  - Assert `GET /events/{slug}/calendar.ics` returns valid `BEGIN:VCALENDAR` / `BEGIN:VEVENT` / `END:VCALENDAR` payload with `text/calendar` header.
- [ ] **Step 2: Run test to verify failure**
  Run: `cargo test public_organizer_and_ics` → Expected: FAIL.
- [ ] **Step 3: Implement `organizers.rs`, `.ics` endpoint, `Organizers/Show.tsx`, organizer links, and PNG e-ticket download**
- [ ] **Step 4: Run tests and frontend checks**
  Run: `cargo test public_organizer_and_ics && npm run types:check && npm run check` → Expected: PASS.
- [ ] **Step 5: Commit**
  ```bash
  git add src/http/handlers src/routes/web.rs resources/js tests/public_organizer_and_ics_test.rs
  git commit -m "feat: add public organizer profile, ICS calendar export, and PNG ticket download"
  ```

---

### Task 7: Ekspor Presensi (CSV/XLSX) & Generator E-Sertifikat Otomatis

**Files:**
- Create: `database/migrations/*_create_certificates_table.rs`, `src/models/certificate.rs`, `src/services/exports.rs`, `src/services/certificates.rs`, `src/http/handlers/certificates.rs`, `resources/js/pages/Certificates/Verify.tsx`
- Modify: `src/models/mod.rs`, `src/models/event.rs`, `src/http/handlers/organizer_events.rs`, `src/http/handlers/my_tickets.rs`, `src/routes/web.rs`, `resources/js/pages/Organizer/CheckIn.tsx`, `resources/js/pages/Organizer/Events/Show.tsx`, `resources/js/components/unesa/TicketQrCard.tsx`
- Test: `tests/attendance_export_and_certificates_test.rs`

**Interfaces:**
- Consumes: `Event`, `Ticket`, `TicketTier`, `Organizer`, `OrganizerMember`.
- Produces:
  - `GET /organizer/events/{event}/attendees/export` (`format=csv|xlsx`) authorized for event `owner`/`manager` (403 for `scanner_staff` or non-owners), outputting UTF-8 BOM CSV (and/or valid XLSX) with `ticket_code`, `attendee_name`, `attendee_nim`, `tier_name`, `status`, `checked_in_at`.
  - Event boolean toggle `certificate_enabled` + `certificate_title_override`.
  - Lazy/idempotent certificate issuance + PDF generation (`GET /tickets/{ticket}/certificate.pdf`) strictly requiring `ticket.status == 'valid'` and `ticket.checked_in_at.is_some()`, assigning unique `NSV-CERT-XXXX-XXXX` code.
  - Public verification page `GET /certificates/{certificate_code}` (`Certificates/Verify.tsx`) showing recipient name, event, organizer, and issue date.

- [ ] **Step 1: Write failing tests in `tests/attendance_export_and_certificates_test.rs`**
  - Assert owner exports CSV with expected headers, UTF-8 BOM, and attendee rows; non-owner and `scanner_staff` receive `403`.
  - Assert downloading certificate before check-in or on a cancelled ticket fails (`403`/`422`), while checked-in valid ticket generates a valid PDF (`%PDF-`) and registers a verifiable `certificate_code` at `GET /certificates/{code}`.
- [ ] **Step 2: Run test to verify failure**
  Run: `cargo test attendance_export_and_certificates` → Expected: FAIL.
- [ ] **Step 3: Implement migration, export/certificate services, PDF rendering, and frontend buttons/Verify page**
- [ ] **Step 4: Run migrations, tests, and frontend checks**
  Run: `cargo run -- migrate && cargo test attendance_export_and_certificates && npm run types:check && npm run check` → Expected: PASS.
- [ ] **Step 5: Commit**
  ```bash
  git add database/migrations src/models src/services src/http/handlers src/routes/web.rs resources/js tests/attendance_export_and_certificates_test.rs
  git commit -m "feat: add attendee CSV/XLSX export and check-in gated e-certificates"
  ```

---

## Phase 3: Integrasi Pembayaran Live & Fitur Unik Laravel Rust

### Task 8: Live Payment Gateway Provider (`MidtransQrisProvider` / `XenditQrisProvider`) + Signed Webhook

**Files:**
- Create: `database/migrations/*_create_payment_webhook_events_table.rs`, `src/models/payment_webhook_event.rs`, `src/services/payment/midtrans.rs`, `src/services/payment/xendit.rs`, `src/http/handlers/payment_webhooks.rs`
- Modify: `src/services/payment/mod.rs`, `src/services/ordering.rs`, `src/models/mod.rs`, `src/routes/api.rs`, `src/http/handlers/checkout.rs`, `resources/js/pages/Orders/Pay.tsx`, `.env.example`
- Test: `tests/live_payment_webhook_test.rs`

**Interfaces:**
- Consumes: `PaymentProvider` trait, `Order`, `TicketTier`, `Ticket`, `OrderPaid` event.
- Produces:
  - Provider factory selecting `SimulatedQrisProvider`, `MidtransQrisProvider`, or `XenditQrisProvider` via `PAYMENT_PROVIDER` env var (`simulated_qris` remains default in local/test).
  - `POST /api/webhooks/payments/{provider}` verifying provider signature (`SHA-512` for Midtrans / `x-callback-token` constant-time check for Xendit), recording unique `(provider, external_event_id)` in `payment_webhook_events`, and atomically settling `pending` orders in `BEGIN IMMEDIATE` (even if event is `closed` within window, rejecting if `cancelled` or organizer `suspended`).
  - `Orders/Pay.tsx` polling/reloading smoothly when `is_simulation == false` (hiding the simulate-pay button in live mode).

- [ ] **Step 1: Write failing tests in `tests/live_payment_webhook_test.rs`**
  - Assert invalid webhook signature returns `401`/`403` with zero DB changes.
  - Assert valid settlement webhook marks order `paid`, moves `reserved -> sold`, issues signed `tickets`, and dispatches `OrderPaid`.
  - Assert sending the exact same webhook twice (or concurrently) is strictly idempotent (`200 OK` without double-issuing tickets or touching `sold_count` twice).
- [ ] **Step 2: Run test to verify failure**
  Run: `cargo test live_payment_webhook` → Expected: FAIL.
- [ ] **Step 3: Implement live payment adapters, webhook migration, idempotent settlement service, and `Pay.tsx` live mode**
- [ ] **Step 4: Run migrations, tests, and frontend checks**
  Run: `cargo run -- migrate && cargo test live_payment_webhook && npm run types:check && npm run check` → Expected: PASS.
- [ ] **Step 5: Commit**
  ```bash
  git add database/migrations src/models src/services src/http/handlers src/routes/api.rs resources/js .env.example tests/live_payment_webhook_test.rs
  git commit -m "feat: add live Midtrans/Xendit QRIS providers and idempotent webhook settlement"
  ```

---

### Task 9: Durable Workflows untuk Siklus Reservasi 15 Menit (`src/workflows/`)

**Files:**
- Create: `database/migrations/*_create_workflow_tables.rs`, `src/workflows/mod.rs`, `src/workflows/order_hold.rs`
- Modify: `src/lib.rs`, `src/services/ordering.rs`
- Test: `tests/order_hold_workflow_test.rs`

**Interfaces:**
- Consumes: `laravel::workflow`, `Order`, `release_single_expired_order` (`src/services/ordering.rs`).
- Produces:
  - `laravel::workflow::tables!()` migration.
  - `OrderHoldWorkflow` (`#[workflow]`, `#[derive(Queueable)]`, `order_id: i64`, `expires_at: i64`): started when a paid `pending` order is created; durably sleeps until `expires_at` (or wakes on payment completion signal), then executes idempotent expiry release inside `run.step("release_if_still_pending", ...)` so lazy release + workflow cleanup + cron cleanup can never double-decrement `reserved_count`.

- [ ] **Step 1: Write failing tests in `tests/order_hold_workflow_test.rs`**
  - Assert creating a paid `pending` order starts `OrderHoldWorkflow`.
  - Assert running the workflow past `expires_at` transitions an unpaid order to `expired` and decrements `reserved_count` strictly once, while leaving a `paid` or `cancelled` order untouched.
- [ ] **Step 2: Run test to verify failure**
  Run: `cargo test order_hold_workflow` → Expected: FAIL.
- [ ] **Step 3: Implement workflow tables migration, `src/workflows/order_hold.rs`, and `src/lib.rs` registration**
- [ ] **Step 4: Run migrations and tests to verify pass**
  Run: `cargo run -- migrate && cargo test order_hold_workflow` → Expected: PASS.
- [ ] **Step 5: Commit**
  ```bash
  git add database/migrations src/lib.rs src/workflows src/services/ordering.rs tests/order_hold_workflow_test.rs
  git commit -m "feat: add durable OrderHoldWorkflow for 15-minute ticket reservation lifecycle"
  ```

---

### Task 10: Real-Time Broadcasting (Reverb/WebSocket) & Offline-Resilient Check-In

**Files:**
- Create: `src/events/broadcasts.rs`, `resources/js/lib/offlineCheckin.ts`
- Modify: `src/routes/channels.rs`, `src/events/mod.rs`, `src/services/ordering.rs`, `src/services/checkin.rs`, `src/http/handlers/checkin.rs`, `resources/js/pages/Events/Show.tsx`, `resources/js/pages/Organizer/CheckIn.tsx`
- Test: `tests/broadcasting_channels_test.rs`

**Interfaces:**
- Consumes: Laravel Rust Broadcasting / Reverb (`src/routes/channels.rs`), `verify_qr_payload`, `Organizer/CheckIn.tsx`.
- Produces:
  - Channel authorization in `src/routes/channels.rs`: public `event.{event_id}` broadcasting `TierQuotaUpdated { event_id, tier_id, available_quota }`, and private `organizer.event.{event_id}.checkin` (authorized only for approved `owner`/`manager`/`scanner_staff` of that event) broadcasting `TicketCheckedIn { ticket_id, checked_in_at, stats }`.
  - Frontend Echo/WebSocket listeners (gracefully degrading when `VITE_REVERB_APP_KEY` is unset) updating remaining quota live on `Events/Show.tsx` and multi-gate counters on `Organizer/CheckIn.tsx`.
  - Offline-resilient check-in mode in `Organizer/CheckIn.tsx`: "Unduh Snapshot Offline" caches valid ticket hashes (`SHA-256(ticket_code)` + `event_id` + attendee metadata, never raw secrets) in `localStorage`/`IndexedDB`; if `navigator.onLine === false` or `fetch` hits network error, verifies locally, marks pending sync badge, and auto-replays queued check-ins to `POST /organizer/events/{event}/check-in` once back online.

- [ ] **Step 1: Write failing tests in `tests/broadcasting_channels_test.rs`**
  - Assert channel auth grants `organizer.event.{id}.checkin` to owner/manager/scanner_staff and denies unrelated users or other organizers.
  - Assert `ordering` / `checkin` emit broadcast events on quota change and check-in.
- [ ] **Step 2: Run test to verify failure**
  Run: `cargo test broadcasting_channels` → Expected: FAIL.
- [ ] **Step 3: Implement channel auth, broadcast events, and offline snapshot/queue check-in helper**
- [ ] **Step 4: Run tests and frontend checks**
  Run: `cargo test broadcasting_channels && npm run types:check && npm run check` → Expected: PASS.
- [ ] **Step 5: Commit**
  ```bash
  git add src/routes/channels.rs src/events src/services src/http/handlers/checkin.rs resources/js tests/broadcasting_channels_test.rs
  git commit -m "feat: add Reverb live quota/check-in broadcasting and offline check-in sync"
  ```

---

## Phase 4: Skalabilitas Produksi & Performa

### Task 11: PostgreSQL Production Profile (`database-postgres`) + Row-Level Locking

**Files:**
- Create: `src/services/db_tx.rs`, `docker-compose.yml`
- Modify: `Cargo.toml`, `.env.example`, `src/services/mod.rs`, `src/services/sqlite_tx.rs`, `src/services/ordering.rs`, `src/services/event_lifecycle.rs`, `src/services/checkin.rs`
- Test: `tests/postgres_parity_test.rs`

**Interfaces:**
- Consumes: Existing `sqlite_tx::with_immediate_tx` call sites.
- Produces:
  - Feature-gated `Cargo.toml` (`default = ["sqlite"]`, `sqlite = ["laravel/database-sqlite"]`, `postgres = ["laravel/database-postgres"]`).
  - `db_tx::with_write_tx` executing `BEGIN IMMEDIATE` on SQLite and standard `BEGIN` + `SELECT ... FOR UPDATE` row locking on PostgreSQL for `ticket_tiers`, `promo_codes`, `orders`, and `tickets`.
  - Optional `docker-compose.yml` with PostgreSQL 17, Redis, and Reverb services for staging/production deployment.

- [ ] **Step 1: Write failing unit/feature parity tests in `tests/postgres_parity_test.rs`**
  - Verify `with_write_tx` compiles and passes anti-oversell concurrency under default `sqlite` feature, and verify `cargo check --no-default-features --features postgres` compiles cleanly with zero SQLite-only type leaks.
- [ ] **Step 2: Run check to verify failure**
  Run: `cargo check --no-default-features --features postgres` → Expected: FAIL until `db_tx.rs` abstraction is in place.
- [ ] **Step 3: Implement `src/services/db_tx.rs`, feature-gated Cargo setup, and `docker-compose.yml`**
- [ ] **Step 4: Verify both features compile and SQLite tests pass**
  Run: `cargo test && cargo check --no-default-features --features postgres` → Expected: PASS.
- [ ] **Step 5: Commit**
  ```bash
  git add Cargo.toml .env.example docker-compose.yml src/services tests/postgres_parity_test.rs
  git commit -m "feat: support PostgreSQL row-level locking production profile alongside SQLite WAL"
  ```

---

### Task 12: Inertia SSR (`INERTIA_SSR=true`), OpenGraph Sharing & Production Hardening

**Files:**
- Modify: `resources/views/app.html`, `resources/js/pages/Events/Show.tsx`, `resources/js/pages/Orders/Pay.tsx`, `resources/js/pages/Organizers/Show.tsx`, `src/http/handlers/checkout.rs`, `.env.example`
- Create: `resources/js/ssr.tsx` (if not provided by starter kit)
- Test: `tests/ssr_and_opengraph_test.rs`

**Interfaces:**
- Consumes: `npm run build:ssr`, `INERTIA_SSR=true`, `Events/Show.tsx`, `Orders/Pay.tsx`.
- Produces:
  - Server-provided `server_now_ts` prop on `Orders/Pay` so initial countdown render matches identically between SSR and client hydration (moving live ticks strictly inside `useEffect`).
  - `<Head>` OpenGraph & Twitter Card metadata (`og:title`, `og:description`, `og:image`, `og:type`) on public event & organizer pages so links shared in UNESA student WhatsApp/Instagram groups preview cleanly.
  - Complete verification pass across `npm run types:check`, `npm run check`, `npm run build:ssr`, `cargo test`, and full desktop + mobile browser E2E smoke test.

- [ ] **Step 1: Write failing tests in `tests/ssr_and_opengraph_test.rs`**
  - Assert `GET /events/{slug}` includes `server_now` / OpenGraph-ready props and `GET /orders/{code}/pay` passes `server_now_ts`.
- [ ] **Step 2: Run test to verify failure**
  Run: `cargo test ssr_and_opengraph` → Expected: FAIL.
- [ ] **Step 3: Implement SSR-safe hydration fixes, `ssr.tsx`, and OpenGraph `<Head>` tags**
- [ ] **Step 4: Run full verification suite**
  - Run: `npm run types:check && npm run check && npm run build:ssr` → Expected: zero errors/warnings.
  - Run: `cargo test` → Expected: ALL tests PASS.
  - Boot app with `INERTIA_SSR=true` (and `node bootstrap/ssr/app.js`) and verify desktop (1280×800) & mobile (390×844) flows in browser with zero console/hydration errors.
- [ ] **Step 5: Commit**
  ```bash
  git add resources/ src/http/handlers/checkout.rs .env.example tests/ssr_and_opengraph_test.rs
  git commit -m "feat: enable Inertia SSR, OpenGraph metadata, and production hardening"
  ```
