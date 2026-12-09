use laravel::event::Event;
use laravel::queue::Queueable;

#[derive(Event, Queueable)]
pub struct OrganizerStatusChanged {
    pub organizer_id: i64,
    pub status: String,
    pub rejection_reason: Option<String>,
}
