use laravel::event::Event;
use laravel::queue::Queueable;

#[derive(Event, Queueable)]
pub struct EventCancelled {
    pub event_id: i64,
}
