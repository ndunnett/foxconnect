//! Trunk post-build hook: turn the staged app into a self-contained service
//! worker and a table of static files for the server to embed.
use std::{env, error::Error, fs, io::Write, path::Path};

use base64::{Engine, engine::general_purpose::STANDARD};
use sha2::{Digest, Sha256};

const LOADER: &str = include_str!("../../src/offline/loader.js");

fn main() -> Result<(), Box<dyn Error>> {
    let staging = env::var_os("TRUNK_STAGING_DIR").ok_or("missing TRUNK_STAGING_DIR")?;
    let dist = Path::new(&staging);
    let ui = env::var("TRUNK_PUBLIC_URL")?;
    let mut assets = vec![("/favicon.png".to_owned(), "favicon.png", "image/png")];
    for (file, mime) in [
        ("layout.css", "text/css"),
        ("app.js", "text/javascript"),
        ("app_bg.wasm", "application/wasm"),
        ("worker_loader.js", "text/javascript"),
        ("worker.js", "text/javascript"),
        ("worker_bg.wasm", "application/wasm"),
    ] {
        assets.push((format!("{ui}{file}"), file, mime));
    }

    // Serve the registration URL at the root, outside its own cache.
    bundle_offline(dist, &assets)?;
    assets.push(("/offline.js".to_owned(), "offline.js", "text/javascript"));

    let mut table = fs::File::create(dist.join("assets.rs"))?;
    writeln!(table, "&[")?;
    for (path, file, mime) in assets {
        writeln!(table, "    ({path:?}, {mime:?}, include_bytes!({file:?})),")?;
    }
    writeln!(table, "]")?;
    Ok(())
}

fn bundle_offline(dist: &Path, assets: &[(String, &str, &str)]) -> Result<(), Box<dyn Error>> {
    let mut paths = vec!["/"];
    let mut hash = Sha256::new();
    hash.update(fs::read(dist.join("index.html"))?);
    for (path, file, _) in assets {
        paths.push(path);
        hash.update(path);
        hash.update(fs::read(dist.join(file))?);
    }

    // The browser starts this script before it can fetch anything from the cache.
    let bindings = fs::read_to_string(dist.join("offline.js"))?;
    let wasm = STANDARD.encode(fs::read(dist.join("offline_bg.wasm"))?);
    hash.update(&bindings);
    hash.update(&wasm);
    hash.update(LOADER);
    let version = hex::encode(hash.finalize());
    let paths = serde_json::to_string(&paths)?;
    fs::write(
        dist.join("offline.js"),
        format!("{bindings}\n{LOADER}\nstartOfflineWorker('{wasm}', '{version}', {paths});\n"),
    )?;
    fs::remove_file(dist.join("offline_bg.wasm"))?;

    Ok(())
}
