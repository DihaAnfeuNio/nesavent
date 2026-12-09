mod send_event_cancelled_notices;
mod send_order_ticket_email;
mod send_organizer_status_email;

pub use send_event_cancelled_notices::SendEventCancelledNotices;
pub use send_order_ticket_email::SendOrderTicketEmail;
pub use send_organizer_status_email::SendOrganizerStatusEmail;

use laravel::event::{Event, listener};

use crate::events::ExampleEvent;

#[listener]
pub async fn handle_example(event: Event<ExampleEvent>) {
    tracing::info!(id = event.id, "Example event received");
}
