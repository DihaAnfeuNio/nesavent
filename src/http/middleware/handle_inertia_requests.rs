use laravel::inertia::{self, Props, props};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;

use crate::config::app_domains::{AppDomainsConfig, ResolvedDomains};
use crate::domain::unesa::{CampusLocation, Faculty, OrganizerMemberRole, OrganizerStatus, UserRole};
use crate::models::User;
use crate::policies::{OrganizerMembership, resolve_user_organizer_membership};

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
    pub member_role: Option<OrganizerMemberRole>,
}

impl From<&OrganizerMembership> for AuthOrganizerProp {
    fn from(membership: &OrganizerMembership) -> Self {
        Self {
            id: membership.organizer.id,
            name: membership.organizer.name.clone(),
            slug: membership.organizer.slug.clone(),
            status: membership.organizer.status,
            rejection_reason: membership.organizer.rejection_reason.clone(),
            member_role: Some(membership.role),
        }
    }
}

#[derive(Clone, Debug, Serialize)]
struct SharedAuthProp {
    user: Option<AuthUserProp>,
    organizer: Option<AuthOrganizerProp>,
}

#[derive(Clone, Debug, Serialize)]
pub struct SharedDomainsProp {
    pub public_origin: String,
    pub dashboard_origin: String,
    pub is_subdomain_split: bool,
    pub is_dashboard_host: bool,
}

impl SharedDomainsProp {
    pub fn from_request(domains: &ResolvedDomains, host_header: Option<&str>) -> Self {
        Self {
            public_origin: domains.public_origin.clone(),
            dashboard_origin: domains.dashboard_origin.clone(),
            is_subdomain_split: domains.is_subdomain_split,
            is_dashboard_host: domains.is_dashboard_request(host_header),
        }
    }
}

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let user: Option<User> = request.user().await?;
        let membership = match &user {
            Some(user) => resolve_user_organizer_membership(user.id).await?,
            None => None,
        };

        let auth = SharedAuthProp {
            user: user.as_ref().map(AuthUserProp::from),
            organizer: membership.as_ref().map(AuthOrganizerProp::from),
        };
        let resolved_domains = AppDomainsConfig::resolve(&laravel::config());
        let domains = SharedDomainsProp::from_request(&resolved_domains, request.header("host"));

        Ok(props! {
            name => laravel::config().app.name.clone(),
            auth,
            domains,
            status => request.session().ok().and_then(|session| session.get::<String>("status")),
        })
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }
}
