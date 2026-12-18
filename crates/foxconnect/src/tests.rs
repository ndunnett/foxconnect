use std::sync::Arc;

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode},
};
use serde_json::{Value, json};
use tower::ServiceExt;

use fc_core::Feed;

use crate::http::router;

async fn get(app: &Router, uri: &str) -> (StatusCode, String) {
    let response = app
        .clone()
        .oneshot(Request::get(uri).body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let body = to_bytes(response.into_body(), 2_000_000).await.unwrap();
    (status, String::from_utf8(body.to_vec()).unwrap())
}

async fn update(app: &Router, uri: &str) -> Value {
    let (status, body) = get(app, uri).await;
    assert_eq!(status, StatusCode::OK);
    serde_json::from_str(&body).unwrap()
}

#[tokio::test]
async fn bookmarked_routes_boot_the_same_local_browser() {
    let demo = Feed::load(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/icc_dumps/demo/*.d"
    ))
    .unwrap();

    let app = router(Arc::new(demo));
    let shell = get(&app, "/").await;
    assert_eq!(shell.0, StatusCode::OK);
    // Legacy service workers can intercept root-level asset names during an upgrade.
    assert!(shell.1.contains("/ui/v2/app.js"));
    let (status, offline) = get(&app, "/offline.js").await;
    assert_eq!(status, StatusCode::OK);

    for file in [
        "app.js",
        "app_bg.wasm",
        "worker_loader.js",
        "worker.js",
        "worker_bg.wasm",
        "layout.css",
    ] {
        let path = format!("/ui/v2/{file}");
        assert!(offline.contains(&path), "{file} missing from offline cache");
        let response = app
            .clone()
            .oneshot(Request::get(path).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK, "{file}");
    }

    for url in [
        "/search?NAME=%5Econtrol%24",
        "/blocks/DEMO/CONTROL/detail",
        "/blocks/DEMO/INPUT/connection_diagram?depth=2",
    ] {
        assert_eq!(get(&app, url).await, shell);
    }

    let snapshot = update(&app, "/api/data").await;
    assert_eq!(snapshot["upserts"][0]["parameters"]["RI01"], ":INPUT.MEAS");
}

#[tokio::test]
async fn feed_sends_only_changes_and_resets_unknown_cursors() {
    let path = std::env::temp_dir().join(format!("foxconnect-{}.d", std::process::id()));
    std::fs::write(&path, "NAME=C:A\nEND\nNAME=C:B\nEND\nNAME=C:D").unwrap();
    let feed = Arc::new(Feed::load(path.to_str().unwrap()).unwrap());
    let app = router(Arc::clone(&feed));
    let full = update(&app, "/api/data").await;
    assert!(full["base"].is_null());
    let since = format!("/api/data?since={}", full["version"].as_str().unwrap());
    assert_eq!(
        get(&app, &since).await,
        (StatusCode::NO_CONTENT, String::new())
    );

    std::fs::write(&path, "NAME=C:B\nEND\nNAME=C:A\nIN=:C.V\nEND\nNAME=C:C").unwrap();
    feed.refresh().unwrap();
    feed.refresh().unwrap(); // An unchanged scan must not evict the last transition.
    let delta = update(&app, &since).await;
    assert_eq!(delta["base"], full["version"]);
    assert_ne!(delta["version"], full["version"]);
    assert_eq!(delta["removed"], json!([["C", "D"]]));
    let records = delta["upserts"].as_array().unwrap();
    assert_eq!(records.len(), 2);
    assert_eq!(records[0]["parameters"]["IN"], ":C.V");
    assert_eq!(records[1]["name"], "C");

    std::fs::write(&path, "NAME=C:B").unwrap();
    feed.refresh().unwrap();
    let reset = update(&app, &since).await;
    assert!(reset["base"].is_null());
    assert_eq!(reset["upserts"].as_array().unwrap().len(), 1);
    assert_eq!(reset["upserts"][0]["name"], "B");
    std::fs::remove_file(path).unwrap();
}
