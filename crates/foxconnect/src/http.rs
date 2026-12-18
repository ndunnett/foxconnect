//! Embedded browser application and versioned ICC data feed.

use std::sync::Arc;

use axum::{
    Router,
    extract::{Query, State},
    http::StatusCode,
    http::header::{CACHE_CONTROL, CONTENT_TYPE},
    response::{Html, IntoResponse, Response},
    routing::get,
};
use serde::Deserialize;

use fc_core::Feed;

const SHELL: &str = include_str!(concat!(env!("OUT_DIR"), "/dist/index.html"));
const ASSETS: &[(&str, &str, &[u8])] = include!(concat!(env!("OUT_DIR"), "/dist/assets.rs"));

pub fn router(feed: Arc<Feed>) -> Router {
    let mut app = Router::new()
        .route("/health", get(|| async { "ok" }))
        .route("/api/data", get(data));

    for &(path, mime, bytes) in ASSETS {
        app = app.route(
            path,
            get(
                move || async move { ([(CONTENT_TYPE, mime), (CACHE_CONTROL, "no-cache")], bytes) },
            ),
        );
    }

    let shell = get(move || async move { Html(SHELL) });

    app.route("/", shell.clone())
        .route("/search", shell.clone())
        .route("/blocks/{compound}/{block}/detail", shell.clone())
        .route("/blocks/{compound}/{block}/connection_diagram", shell)
        .with_state(feed)
}

#[derive(Deserialize)]
struct Cursor {
    since: Option<String>,
}

async fn data(State(feed): State<Arc<Feed>>, Query(cursor): Query<Cursor>) -> Response {
    let Some(body) = feed.update_since(cursor.since.as_deref()) else {
        return StatusCode::NO_CONTENT.into_response();
    };
    (
        [
            (CONTENT_TYPE, "application/json"),
            (CACHE_CONTROL, "no-store"),
        ],
        body,
    )
        .into_response()
}
