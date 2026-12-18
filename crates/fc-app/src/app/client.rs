use leptos::{ev, prelude::*};
use leptos_router::hooks::use_location;
use wasm_bindgen::prelude::*;
use web_sys::MessageEvent;

use fc_core::protocol::{Message, Page, Query, Request};

use super::{query, workers};

#[derive(Clone, Copy)]
pub struct Client {
    pub query: Memo<Option<Query>>,
    pub page: RwSignal<Option<Page>>,
    pub status: RwSignal<String>,
}

pub fn connect() -> Client {
    let location = use_location();
    let query = Memo::new(move |_| query(&location.pathname.get(), &location.search.get()));
    let page = RwSignal::new(None);
    let status = RwSignal::new("Connecting…".to_string());
    let client = Client {
        query,
        page,
        status,
    };
    let ready = RwSignal::new(false);
    let id = RwSignal::new(0_u32);
    let failed = move || status.set("Unable to start FoxConnect. Reload to retry.".into());
    let Ok(worker) = workers::start_catalog() else {
        failed();
        return client;
    };
    let error = Closure::wrap(Box::new(failed) as Box<dyn Fn()>);
    worker.set_onerror(Some(error.as_ref().unchecked_ref()));
    error.forget();
    let reconnect = worker.clone();
    let online = window_event_listener(ev::online, move |_| {
        let _ = reconnect.post_message(&JsValue::NULL);
    });
    on_cleanup(move || online.remove());
    let message = Closure::wrap(Box::new(move |event: MessageEvent| {
        let Some(message) = event
            .data()
            .as_string()
            .and_then(|text| serde_json::from_str(&text).ok())
        else {
            status.set("Incompatible browser worker. Close all FoxConnect tabs and reopen.".into());
            return;
        };
        match message {
            Message::Ready => ready.set(true),
            Message::Status(s) => status.set(s),
            Message::Result(n, result) => {
                if n == id.get_untracked() {
                    page.set(Some(result));
                }
            }
        }
    }) as Box<dyn Fn(_)>);
    worker.set_onmessage(Some(message.as_ref().unchecked_ref()));
    message.forget();
    Effect::new(move |_| {
        let current = query.get();
        let n = id.get_untracked() + 1;
        id.set(n);
        if !matches!(current, Some(Query::Search(_))) {
            page.set(None);
        }
        if ready.get()
            && let Some(query) = current
        {
            let data = serde_json::to_string(&Request(n, query)).unwrap_throw();
            if worker.post_message(&data.into()).is_err() {
                failed();
            }
        }
    });
    client
}
