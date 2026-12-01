//! The JSON API under `/api`: one module per resource, routes joined here.

mod bots;
mod events;
mod providers;
mod settings;
mod try_it;

use axum::Router;

use crate::auth;
use crate::state::AppState;

/// Everything under `/api`.
pub fn router(state: AppState) -> Router<AppState> {
    Router::new()
        .merge(auth::routes())
        .merge(bots::routes())
        .merge(events::routes())
        .merge(settings::routes())
        .merge(providers::routes())
        .merge(try_it::routes())
        .layer(axum::middleware::from_fn_with_state(state, auth::guard))
}
