// Fetch and IndexedDB futures run on this dedicated worker via `spawn_local`.
#![allow(clippy::future_not_send)]

use std::cell::RefCell;

use gloo_net::http::Request as HttpRequest;
use gloo_timers::callback::Interval;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::spawn_local;
use web_sys::{AbortSignal, DedicatedWorkerGlobalScope, MessageEvent, RequestCache};

use fc_core::{
    Catalog, Update,
    protocol::{Message, Request},
};

mod cache;

#[derive(Default)]
struct State {
    catalog: Catalog,
    latest: Option<Request>,
    syncing: bool,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::default();
}

fn scope() -> DedicatedWorkerGlobalScope {
    js_sys::global().unchecked_into()
}

fn send(message: &Message) {
    scope()
        .post_message(&serde_json::to_string(message).unwrap_throw().into())
        .unwrap_throw();
}

fn respond(state: &State) {
    if state.catalog.version().is_some()
        && let Some(Request(id, query)) = &state.latest
    {
        send(&Message::Result(*id, state.catalog.page(query)));
    }
}

async fn refresh() -> Result<(), ()> {
    let version = STATE.with_borrow(|s| s.catalog.version().map(str::to_owned));
    let url = version.map_or_else(|| "/api/data".into(), |v| format!("/api/data?since={v}"));
    let response = HttpRequest::get(&url)
        .cache(RequestCache::NoStore)
        .abort_signal(Some(&AbortSignal::timeout_with_u32(15_000)))
        .send()
        .await
        .map_err(|_| ())?;
    if !response.ok() {
        return Err(());
    }
    if response.status() != 204 {
        let update = response.json::<Update>().await.map_err(|_| ())?;
        let snapshot = STATE.with_borrow_mut(|state| {
            state.catalog.apply(update).map_err(|_| ())?;
            respond(state);
            let snapshot = state.catalog.full_update().ok_or(())?;
            serde_json::to_string(&snapshot).map_err(|_| ())
        })?;
        let _ = cache::save(snapshot).await;
    }
    Ok(())
}

fn sync() {
    if STATE.with_borrow_mut(|s| std::mem::replace(&mut s.syncing, true)) {
        return;
    }
    spawn_local(async {
        let ok = refresh().await.is_ok();
        let loaded = STATE.with_borrow_mut(|s| {
            s.syncing = false;
            s.catalog.version().is_some()
        });
        send(&Message::Status(
            if ok {
                "Synced"
            } else if loaded {
                "Updates unavailable. Showing saved data."
            } else {
                "Configuration unavailable. Retrying…"
            }
            .into(),
        ));
    });
}

fn main() {
    console_error_panic_hook::set_once();

    let handler = Closure::wrap(Box::new(|event: MessageEvent| {
        if event.data().is_null() {
            sync();
            return;
        }
        let request = serde_json::from_str(&event.data().as_string().unwrap_throw()).unwrap_throw();
        STATE.with_borrow_mut(|s| {
            s.latest = Some(request);
            respond(s);
        });
    }) as Box<dyn Fn(_)>);
    scope().set_onmessage(Some(handler.as_ref().unchecked_ref()));
    handler.forget();
    spawn_local(async {
        if let Some(update) = cache::load().await {
            STATE.with_borrow_mut(|s| {
                let _ = s.catalog.apply(update);
                respond(s);
            });
        }
        send(&Message::Ready);
        Interval::new(30_000, sync).forget();
        sync();
    });
}
