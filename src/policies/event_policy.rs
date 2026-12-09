use laravel::auth::{Access, policy};

use crate::domain::unesa::OrganizerStatus;
use crate::models::{Event, Organizer, User};

pub struct EventPolicy;

#[policy]
impl EventPolicy {
    /// Allows the owning organizer (Approved or Suspended) to view organizer event details/dashboard.
    pub fn view(user: &User, organizer: &Organizer, event: &Event) -> Access {
        if can_view_organizer_event(user, organizer, event) {
            Access::allow()
        } else {
            Access::deny("Anda tidak memiliki akses ke event organizer ini.")
        }
    }

    /// Allows only an Approved owning organizer to mutate events or ticket tiers.
    pub fn mutate(user: &User, organizer: &Organizer, event: &Event) -> Access {
        if can_mutate_organizer_event(user, organizer, event) {
            Access::allow()
        } else if organizer.user_id == user.id
            && event.organizer_id == organizer.id
            && organizer.status == OrganizerStatus::Suspended
        {
            Access::deny("Akun organizer sedang ditangguhkan (mode baca saja).")
        } else {
            Access::deny("Anda tidak memiliki izin untuk mengubah event ini.")
        }
    }
}

/// Returns true if `user` owns `organizer` and `event` belongs to `organizer`.
pub fn can_view_organizer_event(user: &User, organizer: &Organizer, event: &Event) -> bool {
    organizer.user_id == user.id && event.organizer_id == organizer.id
}

/// Returns true if `user` owns `organizer`, `organizer` is Approved, and `event` belongs to it.
pub fn can_mutate_organizer_event(user: &User, organizer: &Organizer, event: &Event) -> bool {
    organizer.user_id == user.id && organizer.status == OrganizerStatus::Approved && event.organizer_id == organizer.id
}

/// Returns true if `user` owns `organizer` and `organizer` is Approved to create events.
pub fn can_create_organizer_event(user: &User, organizer: &Organizer) -> bool {
    organizer.user_id == user.id && organizer.status == OrganizerStatus::Approved
}
