mod handle_inertia_requests;

use laravel::http::{HeaderValue, Next, header, middleware};
use laravel::prelude::*;

pub use handle_inertia_requests::HandleInertiaRequests;

// Vite's hashed bundles, cached covers (named by release hash) and avatars (named by content hash) never
// change at a given URL, so browsers and Cloudflare can keep them indefinitely.
const IMMUTABLE_PREFIXES: [&str; 3] = ["/build/assets/", "/storage/artwork/", "/storage/avatars/"];

#[middleware]
pub async fn cache_immutable_assets(request: Request, next: Next) -> Response {
    let immutable = IMMUTABLE_PREFIXES
        .iter()
        .any(|prefix| request.path().starts_with(prefix));

    let mut response = next.run(request).await;

    if immutable && response.status().is_success() {
        response.headers_mut().insert(
            header::CACHE_CONTROL,
            HeaderValue::from_static("public, max-age=31536000, immutable"),
        );
    }

    response
}

#[middleware]
pub async fn force_json(mut request: Request, next: Next) -> Response {
    request
        .headers_mut()
        .insert(header::ACCEPT, HeaderValue::from_static("application/json"));

    next.run(request).await
}
