use std::collections::HashMap;

use laravel::db::{self, col};
use laravel::http::{Response, StatusCode, header};
use laravel::inertia::{self, Page, props};
use laravel::mail;
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;

use crate::domain::unesa::{
    AudienceType, CampusLocation, EventStatus, Faculty, OrderApprovalStatus, OrderStatus, PaymentMethod, RefundStatus,
    TicketStatus, is_valid_nim,
};
use crate::models::{Event, EventFeedback, Order, Organizer, RefundRequest, Ticket, TicketTier, User};
use crate::services::audit;
use crate::services::db_tx::with_write_tx;
use crate::services::mail_template::build_branded_message;
use crate::services::ordering::release_all_expired_orders;
use crate::services::receipts::render_order_receipt_pdf;
use crate::services::ticket_crypto::{app_signing_key, sign_qr_payload};

#[derive(Clone, Debug, Serialize)]
pub struct MyTicketEventSummary {
    pub id: i64,
    pub title: String,
    pub slug: String,
    pub venue_name: String,
    pub campus_location: CampusLocation,
    pub faculty: Faculty,
    pub start_at: Timestamp,
    pub end_at: Timestamp,
    pub status: EventStatus,
    pub certificate_enabled: bool,
    pub require_feedback_for_certificate: bool,
    pub attendee_access_url: Option<String>,
    pub attendee_access_label: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct MyTicketItemProp {
    pub id: i64,
    pub ticket_code: String,
    pub attendee_name: String,
    pub attendee_nim: Option<String>,
    pub status: TicketStatus,
    pub checked_in_at: Option<Timestamp>,
    pub transferred_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub qr_payload: String,
    pub tier_name: String,
    pub price_idr: i64,
    pub order_code: String,
    pub certificate_eligible: bool,
    pub certificate_code: Option<String>,
    pub certificate_download_url: Option<String>,
    pub has_feedback: bool,
    pub feedback_rating: Option<i64>,
    pub feedback_comment: Option<String>,
    pub can_edit_attendee: bool,
    pub can_transfer: bool,
    pub event: MyTicketEventSummary,
}

#[derive(Clone, Debug, Serialize)]
pub struct PendingOrderSummaryProp {
    pub id: i64,
    pub order_code: String,
    pub quantity: i64,
    pub total_idr: i64,
    pub approval_status: OrderApprovalStatus,
    pub approval_note: Option<String>,
    pub expires_at: Timestamp,
    pub event_title: String,
    pub event_slug: String,
    pub tier_name: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct OrderHistoryItemProp {
    pub id: i64,
    pub order_code: String,
    pub event_title: String,
    pub event_slug: String,
    pub tier_name: String,
    pub quantity: i64,
    pub unit_price_idr: i64,
    pub discount_idr: i64,
    pub total_idr: i64,
    pub status: OrderStatus,
    pub approval_status: OrderApprovalStatus,
    pub approval_note: Option<String>,
    pub payment_method: PaymentMethod,
    pub paid_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub can_download_receipt: bool,
    pub can_request_refund: bool,
    pub refund_status: Option<RefundStatus>,
    pub refund_review_note: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateAttendeeInput {
    #[validate(
        required.message("Nama lengkap peserta wajib diisi."),
        min_length(2).message("Nama lengkap minimal 2 karakter."),
        max_length(120).message("Nama lengkap maksimal 120 karakter.")
    )]
    pub attendee_name: String,
    pub attendee_nim: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct TransferTicketInput {
    #[validate(
        required.message("Email akun penerima wajib diisi."),
        email.message("Format email akun penerima tidak valid.")
    )]
    pub recipient_email: String,
    #[validate(
        required.message("Nama lengkap peserta baru wajib diisi."),
        min_length(2).message("Nama lengkap minimal 2 karakter."),
        max_length(120).message("Nama lengkap maksimal 120 karakter.")
    )]
    pub attendee_name: String,
    pub attendee_nim: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct RequestRefundInput {
    #[validate(
        required.message("Alasan pengajuan refund wajib diisi."),
        min_length(10).message("Alasan pengajuan minimal 10 karakter."),
        max_length(1000).message("Alasan pengajuan maksimal 1000 karakter.")
    )]
    pub reason: String,
    #[validate(
        required.message("Rekening / e-wallet tujuan pengembalian dana wajib diisi."),
        min_length(5).message("Rincian rekening tujuan minimal 5 karakter."),
        max_length(200).message("Rincian rekening tujuan maksimal 200 karakter.")
    )]
    pub bank_destination: String,
}

fn normalize_optional_nim(raw: Option<String>) -> Result<Option<String>, &'static str> {
    let clean = raw
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    if let Some(ref nim_val) = clean
        && !is_valid_nim(nim_val)
    {
        return Err("Format NIM harus terdiri dari 10 hingga 12 digit angka.");
    }
    Ok(clean)
}

fn can_modify_ticket(ticket: &Ticket, event: &Event, now: Timestamp) -> bool {
    ticket.status == TicketStatus::Valid
        && ticket.checked_in_at.is_none()
        && ticket.certificate.is_none()
        && event.status != EventStatus::Cancelled
        && event.end_at > now
}

/// Lists the authenticated user's issued digital e-tickets, pending orders, and order history (`GET /tickets`).
pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let now = laravel::now().timestamp();
    let _ = release_all_expired_orders(now).await;

    let raw_tickets = Ticket::query()
        .with((Ticket::event, Ticket::ticket_tier, Ticket::order, Ticket::certificate))
        .filter(Ticket::user_id.eq(user.id))
        .order_by(Ticket::id.desc())
        .get()
        .await?;

    let feedback_rows = EventFeedback::query()
        .filter(EventFeedback::user_id.eq(user.id))
        .get()
        .await?;
    let feedback_by_ticket: HashMap<i64, EventFeedback> =
        feedback_rows.into_iter().map(|fb| (fb.ticket_id, fb)).collect();

    let key = app_signing_key();
    let tickets: Vec<MyTicketItemProp> = raw_tickets
        .into_iter()
        .map(|ticket| {
            let ev: &Event = &ticket.event;
            let tier: &TicketTier = &ticket.ticket_tier;
            let order: &Order = &ticket.order;
            let feedback = feedback_by_ticket.get(&ticket.id);
            let qr_payload = sign_qr_payload(&key, ticket.event_id, &ticket.ticket_code);
            let certificate_eligible = ev.certificate_enabled
                && ev.status != EventStatus::Cancelled
                && ticket.status == TicketStatus::Valid
                && ticket.checked_in_at.is_some();
            let certificate_code = if certificate_eligible {
                ticket.certificate.as_ref().map(|c| c.certificate_code.clone())
            } else {
                None
            };
            let certificate_download_url =
                certificate_eligible.then(|| format!("/tickets/{}/certificate.pdf", ticket.id));
            let access_granted = ticket.status == TicketStatus::Valid
                && order.status == OrderStatus::Paid
                && order.approval_status == OrderApprovalStatus::Approved
                && ev.status != EventStatus::Cancelled;
            let attendee_access_url = if access_granted {
                ev.attendee_access_url.clone()
            } else {
                None
            };
            let attendee_access_label = if access_granted && attendee_access_url.is_some() {
                ev.attendee_access_label.clone()
            } else {
                None
            };
            let modifiable = can_modify_ticket(&ticket, ev, now);

            MyTicketItemProp {
                id: ticket.id,
                ticket_code: ticket.ticket_code,
                attendee_name: ticket.attendee_name,
                attendee_nim: ticket.attendee_nim,
                status: ticket.status,
                checked_in_at: ticket.checked_in_at,
                transferred_at: ticket.transferred_at,
                created_at: ticket.created_at,
                qr_payload,
                tier_name: tier.name.clone(),
                price_idr: tier.price_idr,
                order_code: order.order_code.clone(),
                certificate_eligible,
                certificate_code,
                certificate_download_url,
                has_feedback: feedback.is_some(),
                feedback_rating: feedback.map(|f| f.rating),
                feedback_comment: feedback.and_then(|f| f.comment.clone()),
                can_edit_attendee: modifiable,
                can_transfer: modifiable,
                event: MyTicketEventSummary {
                    id: ev.id,
                    title: ev.title.clone(),
                    slug: ev.slug.clone(),
                    venue_name: ev.venue_name.clone(),
                    campus_location: ev.campus_location,
                    faculty: ev.faculty,
                    start_at: ev.start_at,
                    end_at: ev.end_at,
                    status: ev.status,
                    certificate_enabled: ev.certificate_enabled,
                    require_feedback_for_certificate: ev.require_feedback_for_certificate,
                    attendee_access_url,
                    attendee_access_label,
                },
            }
        })
        .collect();

    let all_orders = Order::query()
        .with((Order::event, Order::ticket_tier, Order::tickets))
        .filter(Order::user_id.eq(user.id))
        .order_by(Order::id.desc())
        .get()
        .await?;

    let refund_rows = RefundRequest::query()
        .filter(RefundRequest::user_id.eq(user.id))
        .get()
        .await?;
    let refund_by_order: HashMap<i64, RefundRequest> = refund_rows.into_iter().map(|rr| (rr.order_id, rr)).collect();

    let pending_orders: Vec<PendingOrderSummaryProp> = all_orders
        .iter()
        .filter(|o| o.status == OrderStatus::Pending)
        .map(|order| PendingOrderSummaryProp {
            id: order.id,
            order_code: order.order_code.clone(),
            quantity: order.quantity,
            total_idr: order.total_idr,
            approval_status: order.approval_status,
            approval_note: order.approval_note.clone(),
            expires_at: order.expires_at,
            event_title: order.event.title.clone(),
            event_slug: order.event.slug.clone(),
            tier_name: order.ticket_tier.name.clone(),
        })
        .collect();

    let order_history: Vec<OrderHistoryItemProp> = all_orders
        .into_iter()
        .map(|order| {
            let refund = refund_by_order.get(&order.id);
            let any_checked_in = order.tickets.iter().any(|t| t.checked_in_at.is_some());
            let can_download_receipt = order.status == OrderStatus::Paid;
            let can_request_refund = order.status == OrderStatus::Paid
                && order.total_idr > 0
                && order.event.status != EventStatus::Cancelled
                && order.event.start_at > now
                && !any_checked_in
                && refund.is_none();

            OrderHistoryItemProp {
                id: order.id,
                order_code: order.order_code,
                event_title: order.event.title.clone(),
                event_slug: order.event.slug.clone(),
                tier_name: order.ticket_tier.name.clone(),
                quantity: order.quantity,
                unit_price_idr: order.unit_price_idr,
                discount_idr: order.discount_idr,
                total_idr: order.total_idr,
                status: order.status,
                approval_status: order.approval_status,
                approval_note: order.approval_note,
                payment_method: order.payment_method,
                paid_at: order.paid_at,
                created_at: order.created_at,
                can_download_receipt,
                can_request_refund,
                refund_status: refund.map(|r| r.status),
                refund_review_note: refund.and_then(|r| r.review_note.clone()),
            }
        })
        .collect();

    Ok(inertia::render(
        "Tickets/Index",
        props! {
            tickets,
            pending_orders,
            order_history,
        },
    ))
}

/// Updates attendee name and optional NIM on an active, unchecked-in ticket (`PATCH /tickets/{ticket}/attendee`).
pub async fn update_attendee(
    Authenticated(user): Authenticated<User>,
    mut ticket: Ticket,
    Valid(form): Valid<UpdateAttendeeInput>,
) -> laravel::Result<Redirect> {
    if ticket.user_id != user.id {
        return Err(laravel::abort(403));
    }

    ticket.load((Ticket::event, Ticket::certificate)).await?;
    let now = laravel::now().timestamp();
    if !can_modify_ticket(&ticket, &ticket.event, now) {
        laravel::validation::invalid!(
            attendee_name => "Data peserta tidak dapat diubah untuk tiket yang sudah check-in, dibatalkan, atau event telah berakhir."
        );
    }

    let attendee_nim = match normalize_optional_nim(form.attendee_nim) {
        Ok(val) => val,
        Err(msg) => laravel::validation::invalid!(attendee_nim => msg),
    };
    let attendee_name = form.attendee_name.trim().to_string();

    update!(ticket {
        attendee_name,
        attendee_nim,
    })
    .await?;

    inertia::flash("toast", "Data peserta pada e-tiket berhasil diperbarui.")?;
    Ok(Redirect::to("/tickets"))
}

/// Transfers ownership of an active, unchecked-in ticket to another registered user (`POST /tickets/{ticket}/transfer`).
pub async fn transfer(
    Authenticated(user): Authenticated<User>,
    mut ticket: Ticket,
    Valid(form): Valid<TransferTicketInput>,
) -> laravel::Result<Redirect> {
    if ticket.user_id != user.id {
        return Err(laravel::abort(403));
    }

    ticket.load((Ticket::event, Ticket::certificate)).await?;
    let ev: &Event = &ticket.event;
    let now = laravel::now().timestamp();
    if !can_modify_ticket(&ticket, ev, now) {
        laravel::validation::invalid!(
            recipient_email => "Tiket yang sudah check-in, memiliki e-sertifikat, dibatalkan, atau acara berakhir tidak dapat dialihkan."
        );
    }

    let recipient_email = form.recipient_email.trim().to_ascii_lowercase();
    if recipient_email == user.email.trim().to_ascii_lowercase() {
        laravel::validation::invalid!(
            recipient_email => "Anda tidak dapat mentransfer tiket ke akun Anda sendiri."
        );
    }

    let Some(recipient) = User::first_where(User::email.eq(&recipient_email)).await? else {
        laravel::validation::invalid!(
            recipient_email => "Akun penerima dengan email tersebut belum terdaftar di Nesavent."
        );
    };

    if ev.audience_type == AudienceType::UnesaOnly && !recipient.is_unesa_eligible() {
        laravel::validation::invalid!(
            recipient_email => "Event ini khusus civitas UNESA; akun penerima harus memenuhi verifikasi civitas UNESA."
        );
    }

    let attendee_nim = match normalize_optional_nim(form.attendee_nim) {
        Ok(val) => val,
        Err(msg) => laravel::validation::invalid!(attendee_nim => msg),
    };
    let attendee_name = form.attendee_name.trim().to_string();
    let ticket_id = ticket.id;
    let sender_id = user.id;
    let recipient_id = recipient.id;

    #[derive(Debug)]
    enum TransferErr {
        Conflict(&'static str),
        Db(laravel::Error),
    }
    impl From<laravel::Error> for TransferErr {
        fn from(err: laravel::Error) -> Self {
            Self::Db(err)
        }
    }

    let tx_res = with_write_tx::<(), TransferErr, _, _>(|| {
        let attendee_name = attendee_name.clone();
        let attendee_nim = attendee_nim.clone();
        let ticket_code = ticket.ticket_code.clone();
        async move {
            #[derive(db::FromRow)]
            struct OwnerRow {
                user_id: i64,
            }
            let current_owner: Option<OwnerRow> = db::table("tickets")
                .select(["user_id"])
                .filter(col("id").eq(ticket_id) & col("status").eq("valid"))
                .lock_for_update()
                .first()
                .await?;
            if current_owner.map(|r| r.user_id) != Some(sender_id) {
                return Err(TransferErr::Conflict("Kepemilikan tiket telah berubah."));
            }

            let updated = db::query!(
                "UPDATE tickets \
                 SET user_id = {recipient_id}, attendee_name = {attendee_name}, attendee_nim = {attendee_nim}, \
                     transferred_from_user_id = {sender_id}, transferred_at = {now}, updated_at = {now} \
                 WHERE id = {ticket_id} AND user_id = {sender_id} AND status = 'valid' AND checked_in_at IS NULL"
            )
            .update()
            .await?;

            if updated != 1 {
                return Err(TransferErr::Conflict("Tiket tidak lagi memenuhi syarat transfer."));
            }

            audit::record_in_tx(
                Some(sender_id),
                "ticket.transferred",
                "ticket",
                ticket_id,
                serde_json::json!({
                    "ticket_code": ticket_code,
                    "from_user_id": sender_id,
                    "to_user_id": recipient_id,
                }),
                None,
            )
            .await?;

            Ok(())
        }
    })
    .await;

    match tx_res {
        Ok(()) => {
            let _ = mail::to(&recipient)
                .send(build_branded_message(
                    format!("[Nesavent] Anda Menerima E-Tiket - {}", ev.title),
                    format!("Anda Menerima E-Tiket: {}", ev.title),
                    format!(
                        "Halo {},\n\n\
                        {} telah mengalihkan e-tiket {} untuk acara {} kepada akun Anda atas nama peserta {}.\n\
                        Silakan buka halaman Tiket Saya di Nesavent untuk melihat QR Code Anda.",
                        recipient.name, user.name, ticket.ticket_code, ev.title, attendee_name
                    ),
                    None,
                ))
                .await;

            let _ = mail::to(&user)
                .send(build_branded_message(
                    format!("[Nesavent] Konfirmasi Transfer E-Tiket - {}", ev.title),
                    format!("Transfer E-Tiket Berhasil: {}", ev.title),
                    format!(
                        "Halo {},\n\n\
                        E-tiket {} untuk acara {} telah dialihkan ke {} ({}).",
                        user.name, ticket.ticket_code, ev.title, recipient.name, recipient.email
                    ),
                    None,
                ))
                .await;

            inertia::flash("toast", format!("E-tiket berhasil dialihkan ke {}.", recipient.email))?;
            Ok(Redirect::to("/tickets"))
        }
        Err(TransferErr::Conflict(msg)) => laravel::validation::invalid!(recipient_email => msg),
        Err(TransferErr::Db(err)) => Err(err),
    }
}

/// Streams a pure-Rust PDF payment receipt for a paid order owned by the signed-in user (`GET /orders/{order}/receipt.pdf`).
pub async fn download_receipt(Authenticated(user): Authenticated<User>, mut order: Order) -> laravel::Result<Response> {
    if order.user_id != user.id {
        return Err(laravel::abort(403));
    }
    if order.status != OrderStatus::Paid {
        return Ok((
            StatusCode::UNPROCESSABLE_ENTITY,
            "Kuitansi hanya tersedia untuk pesanan berstatus lunas.",
        )
            .into_response());
    }

    order.load((Order::event, Order::ticket_tier)).await?;
    let organizer = Organizer::find_or_fail(order.event.organizer_id).await?;
    let pdf_bytes = render_order_receipt_pdf(&order, &order.event, &order.ticket_tier, &organizer, &user);

    let safe_code: String = order
        .order_code
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    let filename = if safe_code.is_empty() {
        "kuitansi.pdf".to_string()
    } else {
        format!("kuitansi-{safe_code}.pdf")
    };

    Ok((
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "application/pdf".to_string()),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{filename}\""),
            ),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_string()),
        ],
        pdf_bytes,
    )
        .into_response())
}

/// Submits a refund request for a paid order before the event starts (`POST /orders/{order}/refund`).
pub async fn request_refund(
    Authenticated(user): Authenticated<User>,
    mut order: Order,
    Valid(form): Valid<RequestRefundInput>,
) -> laravel::Result<Redirect> {
    if order.user_id != user.id {
        return Err(laravel::abort(403));
    }

    order.load((Order::event, Order::tickets)).await?;
    let now = laravel::now().timestamp();
    if order.status != OrderStatus::Paid || order.total_idr <= 0 {
        laravel::validation::invalid!(
            reason => "Pengajuan refund hanya tersedia untuk pesanan berbayar yang sudah lunas."
        );
    }
    if order.event.status == EventStatus::Cancelled || order.event.start_at <= now {
        laravel::validation::invalid!(
            reason => "Pengajuan refund hanya dapat dilakukan sebelum acara dimulai."
        );
    }
    if order.tickets.iter().any(|t| t.checked_in_at.is_some()) {
        laravel::validation::invalid!(
            reason => "Pesanan dengan tiket yang sudah check-in tidak dapat diajukan refund."
        );
    }

    let reason = form.reason.trim().to_string();
    let bank_destination = form.bank_destination.trim().to_string();
    let order_id = order.id;
    let user_id = user.id;
    let event_id = order.event_id;
    let amount_idr = order.total_idr;

    #[derive(Debug)]
    enum RefundSubmitErr {
        Duplicate,
        Db(laravel::Error),
    }
    impl From<laravel::Error> for RefundSubmitErr {
        fn from(err: laravel::Error) -> Self {
            Self::Db(err)
        }
    }

    let res = with_write_tx::<(), RefundSubmitErr, _, _>(|| {
        let reason = reason.clone();
        let bank_destination = bank_destination.clone();
        async move {
            let exists = RefundRequest::query()
                .filter(RefundRequest::order_id.eq(order_id))
                .exists()
                .await?;
            if exists {
                return Err(RefundSubmitErr::Duplicate);
            }

            let pending = RefundStatus::Pending.as_str();
            db::query!(
                "INSERT INTO refund_requests \
                 (order_id, user_id, event_id, amount_idr, reason, bank_destination, status, created_at, updated_at) \
                 VALUES ({order_id}, {user_id}, {event_id}, {amount_idr}, {reason}, {bank_destination}, {pending}, {now}, {now})"
            )
            .insert()
            .await?;

            Ok(())
        }
    })
    .await;

    match res {
        Ok(()) => {
            if let Ok(organizer) = Organizer::find(order.event.organizer_id).await
                && let Some(org) = organizer
                && let Ok(Some(owner)) = User::find(org.user_id).await
            {
                let _ = mail::to(&owner)
                    .send(build_branded_message(
                        format!("[Nesavent] Pengajuan Refund Baru - {}", order.order_code),
                        format!("Pengajuan Refund Baru: {}", order.order_code),
                        format!(
                            "Halo {},\n\n\
                            Pembeli {} mengajukan refund sebesar Rp {} untuk pesanan {} pada acara {}.\n\
                            Alasan: {}\n\n\
                            Silakan tinjau pengajuan di portal penyelenggara event.",
                            owner.name, user.name, amount_idr, order.order_code, order.event.title, reason
                        ),
                        None,
                    ))
                    .await;
            }

            inertia::flash("toast", "Pengajuan refund telah dikirim ke panitia penyelenggara.")?;
            Ok(Redirect::to("/tickets"))
        }
        Err(RefundSubmitErr::Duplicate) => {
            laravel::validation::invalid!(reason => "Pengajuan refund untuk pesanan ini sudah pernah dikirim.");
        }
        Err(RefundSubmitErr::Db(err)) => Err(err),
    }
}
