use laravel::event::Event;
use laravel::queue::Queueable;

#[derive(Event, Queueable)]
pub struct OrderPaid {
    pub order_id: i64,
}
