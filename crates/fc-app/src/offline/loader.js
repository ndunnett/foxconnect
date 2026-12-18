// Register handlers during script evaluation, even on an offline restart.
function startOfflineWorker(wasmBase64, version, paths) {
    const bytes = Uint8Array.from(atob(wasmBase64), c => c.charCodeAt(0));
    wasm_bindgen.initSync({ module: bytes });
    wasm_bindgen.register(version, paths);
}
