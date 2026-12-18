use leptos::prelude::window;
use wasm_bindgen::JsValue;
use wasm_bindgen_futures::spawn_local;
use web_sys::{Worker, WorkerOptions, WorkerType};

/// Trunk's module loader starts the catalog worker for this tab.
pub fn start_catalog() -> Result<Worker, JsValue> {
    let options = WorkerOptions::new();
    options.set_type(WorkerType::Module);
    // Legacy offline caches intercept root-level worker URLs during upgrades.
    Worker::new_with_options("/ui/v2/worker_loader.js", &options)
}

/// Offline reloads are optional. Keep the registration URL stable and root-scoped.
pub fn register_offline() {
    let navigator = window().navigator();
    if window().is_secure_context()
        && js_sys::Reflect::has(&navigator, &"serviceWorker".into()).unwrap_or(false)
    {
        spawn_local(async move {
            let _ = navigator.service_worker().register("/offline.js").await;
        });
    }
}
