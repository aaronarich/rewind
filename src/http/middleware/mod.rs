mod handle_inertia_requests;

use laravel::http::{HeaderValue, Next, header, middleware};
use laravel::prelude::*;

pub use handle_inertia_requests::HandleInertiaRequests;

#[middleware]
pub async fn force_json(mut request: Request, next: Next) -> Response {
    request
        .headers_mut()
        .insert(header::ACCEPT, HeaderValue::from_static("application/json"));

    next.run(request).await
}
