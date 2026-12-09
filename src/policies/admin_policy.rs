use laravel::auth::{Access, policy};

use crate::models::User;

pub struct AdminPolicy;

#[policy]
impl AdminPolicy {
    /// Allows platform admins and denies non-admin users with HTTP 403.
    pub fn access(user: &User) -> Access {
        if user.is_admin() {
            Access::allow()
        } else {
            Access::deny("Halaman dan aksi ini hanya dapat diakses oleh admin Nesavent.")
        }
    }
}
