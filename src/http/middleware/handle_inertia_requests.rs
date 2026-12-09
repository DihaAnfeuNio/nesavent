use laravel::inertia::{self, Props, props};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;

use crate::domain::unesa::{CampusLocation, Faculty, OrganizerStatus, UserRole};
use crate::models::{Organizer, User};

#[derive(Clone, Debug, Serialize)]
pub struct AuthUserProp {
    pub id: i64,
    pub name: String,
    pub email: String,
    pub email_verified_at: Option<Timestamp>,
    pub role: UserRole,
    pub nim: Option<String>,
    pub faculty: Option<Faculty>,
    pub study_program: Option<String>,
    pub campus: Option<CampusLocation>,
    pub is_unesa_eligible: bool,
}

impl From<&User> for AuthUserProp {
    fn from(user: &User) -> Self {
        Self {
            id: user.id,
            name: user.name.clone(),
            email: user.email.clone(),
            email_verified_at: user.email_verified_at,
            role: user.role,
            nim: user.nim.clone(),
            faculty: user.faculty,
            study_program: user.study_program.clone(),
            campus: user.campus,
            is_unesa_eligible: user.is_unesa_eligible(),
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct AuthOrganizerProp {
    pub id: i64,
    pub name: String,
    pub slug: String,
    pub status: OrganizerStatus,
    pub rejection_reason: Option<String>,
}

impl From<&Organizer> for AuthOrganizerProp {
    fn from(organizer: &Organizer) -> Self {
        Self {
            id: organizer.id,
            name: organizer.name.clone(),
            slug: organizer.slug.clone(),
            status: organizer.status,
            rejection_reason: organizer.rejection_reason.clone(),
        }
    }
}

#[derive(Clone, Debug, Serialize)]
struct SharedAuthProp {
    user: Option<AuthUserProp>,
    organizer: Option<AuthOrganizerProp>,
}

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let user: Option<User> = request.user().await?;
        let organizer = match &user {
            Some(user) => Organizer::first_where(Organizer::user_id.eq(user.id)).await?,
            None => None,
        };

        let auth = SharedAuthProp {
            user: user.as_ref().map(AuthUserProp::from),
            organizer: organizer.as_ref().map(AuthOrganizerProp::from),
        };

        Ok(props! {
            name => laravel::config().app.name.clone(),
            auth,
            status => request.session().ok().and_then(|session| session.get::<String>("status")),
        })
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }
}
