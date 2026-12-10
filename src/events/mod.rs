pub mod broadcasts;
pub mod event_cancelled;
pub mod order_paid;
pub mod organizer_status_changed;

pub use broadcasts::{TicketCheckedIn, TierQuotaUpdated};
pub use event_cancelled::EventCancelled;
pub use order_paid::OrderPaid;
pub use organizer_status_changed::OrganizerStatusChanged;

use laravel::event::Event;

#[derive(Event)]
pub struct ExampleEvent {
    pub id: u64,
}
