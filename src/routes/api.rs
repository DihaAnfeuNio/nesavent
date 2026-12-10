use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::payment_webhooks;

pub fn routes(route: &mut Router) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));
    route.post("/webhooks/payments/{provider}", payment_webhooks::handle);

    route.fallback(async || laravel::abort(404));
}
