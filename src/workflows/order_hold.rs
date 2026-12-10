use laravel::queue::Queueable;
use laravel::time::ToSpan;
use laravel::workflow::{Run, Token, workflow};
use serde::{Deserialize, Serialize};

use crate::services::ordering::release_single_expired_order;

pub const HOLD_MINUTES: i64 = 15;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OrderHoldResolution {
    Paid,
    Cancelled,
}

/// Typed wait token for a pending order's 15-minute reservation hold.
pub fn hold_token(order_id: i64) -> Token<OrderHoldResolution> {
    Token::new(format!("orders.{order_id}.hold"))
}

#[derive(Clone, Debug, Queueable)]
pub struct OrderHoldWorkflow {
    pub order_id: i64,
    pub expires_at: i64,
}

#[workflow(name = "orders.hold")]
impl OrderHoldWorkflow {
    async fn handle(self, run: &Run) -> laravel::Result<()> {
        if run
            .wait_for(hold_token(self.order_id))
            .timeout(HOLD_MINUTES.minutes())
            .await?
            .is_some()
        {
            return Ok(());
        }

        run.step("release_if_still_pending", async {
            release_single_expired_order(self.order_id, laravel::now().timestamp())
                .await
                .map_err(|err| laravel::Error::from(std::io::Error::other(err.to_string())))
        })
        .await?;

        Ok(())
    }
}
