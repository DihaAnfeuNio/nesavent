use std::collections::{BTreeMap, HashSet};

use laravel::event::{Event, listener};
use laravel::mail;
use laravel::time::{Dates, Timestamp, ToSpan};

use crate::domain::unesa::OrderStatus;
use crate::events::EventCancelled;
use crate::models::{Event as EventModel, Order, Ticket, User};
use crate::services::mail_template::build_branded_message;

fn format_wib(ts: Timestamp) -> String {
    ts.plus(7.hours()).strftime("%d-%m-%Y %H:%M WIB").to_string()
}

pub struct SendEventCancelledNotices;

#[listener(queued)]
impl SendEventCancelledNotices {
    pub async fn handle(event: Event<EventCancelled>) -> laravel::Result<()> {
        let Some(ev) = EventModel::query()
            .with(EventModel::organizer)
            .find(event.event_id)
            .await?
        else {
            return Ok(());
        };

        let tickets = Ticket::query()
            .with((Ticket::user, Ticket::order))
            .filter(Ticket::event_id.eq(ev.id))
            .get()
            .await?;

        let mut recipients: BTreeMap<i64, (User, Vec<String>)> = BTreeMap::new();
        let mut order_ids_with_tickets: HashSet<i64> = HashSet::new();

        for ticket in tickets {
            order_ids_with_tickets.insert(ticket.order_id);
            if ticket.order.status != OrderStatus::Paid {
                continue;
            }
            let user: &User = &ticket.user;
            let entry = recipients.entry(user.id).or_insert_with(|| (user.clone(), Vec::new()));
            entry.1.push(ticket.ticket_code.clone());
        }

        let paid_orders = Order::query()
            .with(Order::user)
            .filter(Order::event_id.eq(ev.id))
            .filter(Order::status.eq(OrderStatus::Paid))
            .get()
            .await?;

        for order in paid_orders {
            if order_ids_with_tickets.contains(&order.id) {
                continue;
            }
            let user: &User = &order.user;
            let entry = recipients.entry(user.id).or_insert_with(|| (user.clone(), Vec::new()));
            entry.1.push(order.order_code.clone());
        }

        let scheduled_at = format_wib(ev.start_at);
        for (_user_id, (user, codes)) in recipients {
            let codes_block = codes
                .into_iter()
                .map(|code| format!("- {code}"))
                .collect::<Vec<_>>()
                .join("\n");

            let subject = format!("[Nesavent] Pemberitahuan Pembatalan Acara: {}", ev.title);
            let body = format!(
                "Halo {},\n\n\
            Kami informasikan bahwa acara \"{}\" yang diselenggarakan oleh {} (jadwal semula: {}) telah dibatalkan oleh penyelenggara.\n\n\
            Tiket atau pesanan terdampak:\n\
            {}\n\n\
            Status tiket aktif Anda otomatis dibatalkan. Untuk informasi tindak lanjut atau pengembalian dana (jika berbayar), silakan hubungi penyelenggara melalui kontak yang tertera di halaman acara Nesavent.\n\n\
            Salam,\n\
            Tim Nesavent (Platform independen ekosistem kegiatan kampus UNESA)",
                user.name, ev.title, ev.organizer.name, scheduled_at, codes_block,
            );

            let heading = format!("Pembatalan Acara: {}", ev.title);
            mail::to(&user)
                .send(build_branded_message(subject, heading, body, None))
                .await?;
        }

        Ok(())
    }
}
