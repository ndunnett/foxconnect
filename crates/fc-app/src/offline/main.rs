//! Service worker for the app shell. The data worker owns configuration sync.
use js_sys::Array;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::future_to_promise;
use web_sys::{
    Cache, CacheQueryOptions, ExtendableEvent, FetchEvent, ServiceWorkerGlobalScope, Url,
};

const CACHE_PREFIX: &str = "foxconnect-";

fn main() {
    console_error_panic_hook::set_once();
}

fn scope() -> ServiceWorkerGlobalScope {
    js_sys::global().unchecked_into()
}

/// Called by the loader with the version and paths of the embedded app.
#[wasm_bindgen]
pub fn register(version: &str, paths: Array) {
    let cache_name = format!("{CACHE_PREFIX}{version}");
    let options = CacheQueryOptions::new();
    options.set_cache_name(&cache_name);

    let assets = paths.clone();
    let name = cache_name.clone();
    let install = Closure::once_into_js(move |event: ExtendableEvent| {
        let ready = future_to_promise(async move {
            let cache: Cache = scope().caches()?.open(&name).await?.dyn_into()?;
            cache.add_all_with_str_sequence(&assets).await
        });
        event.wait_until(&ready).unwrap_throw();
    });
    scope().set_oninstall(Some(install.unchecked_ref()));

    let activate = Closure::once_into_js(move |event: ExtendableEvent| {
        let ready = future_to_promise(async move {
            let caches = scope().caches()?;
            let keys: Array = caches.keys().await?.dyn_into()?;
            for key in keys.iter().filter_map(|key| key.as_string()) {
                if key.starts_with(CACHE_PREFIX) && key != cache_name {
                    caches.delete(&key).await?;
                }
            }
            scope().clients().claim().await
        });
        event.wait_until(&ready).unwrap_throw();
    });
    scope().set_onactivate(Some(activate.unchecked_ref()));

    let fetch = Closure::<dyn Fn(FetchEvent)>::new(move |event: FetchEvent| {
        let request = event.request();
        let url = Url::new(&request.url()).unwrap_throw();
        if request.method() != "GET" || url.origin() != scope().origin() {
            return;
        }

        let path = url.pathname();
        let path = if path == "/search" || path.starts_with("/blocks/") {
            "/"
        } else {
            &path
        };
        if !paths.includes(&path.into(), 0) {
            return;
        }

        let hit = scope()
            .caches()
            .unwrap_throw()
            .match_with_str_and_options(path, &options);
        let response = future_to_promise(async move {
            let cached = hit.await?;
            if cached.is_undefined() {
                scope().fetch_with_request(&request).await
            } else {
                Ok(cached)
            }
        });
        event.respond_with(&response).unwrap_throw();
    });
    scope().set_onfetch(Some(fetch.into_js_value().unchecked_ref()));
}
