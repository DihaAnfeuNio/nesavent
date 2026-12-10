use laravel::event::Event;

#[derive(Clone, Debug, Event)]
#[event(broadcast(public = "event.{event_id}"))]
pub struct TierQuotaUpdated {
    pub event_id: i64,
    pub tier_id: i64,
    pub available_quota: i64,
}

#[derive(Clone, Debug, Event)]
#[event(broadcast(private = "organizer.event.{event_id}.checkin"))]
pub struct TicketCheckedIn {
    pub event_id: i64,
    pub ticket_id: i64,
    pub ticket_code: String,
    pub attendee_name: String,
    pub checked_in_at: String,
    pub total_valid: i64,
    pub checked_in: i64,
    pub remaining: i64,
}
