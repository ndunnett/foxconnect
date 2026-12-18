use std::{env, error::Error, net::SocketAddr, sync::Arc, time::Duration};

use fc_core::Feed;

mod http;

#[cfg(test)]
mod tests;

const DEFAULT_GLOB: &str = "/icc_dumps/*/*.d";

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let mut args = env::args().skip(1);
    let pattern = args.next().unwrap_or_else(|| DEFAULT_GLOB.into());

    if args.next().is_some() {
        return Err("Usage: foxconnect [ICC_DUMP_GLOB] (quote the glob)".into());
    }

    if matches!(pattern.as_str(), "-h" | "--help") {
        println!(
            "Usage: foxconnect [ICC_DUMP_GLOB]\nDefault glob: {DEFAULT_GLOB}\nSet FOXCONNECT_BIND to change the listen address (default 0.0.0.0:5000)."
        );

        return Ok(());
    }

    let feed = Arc::new(Feed::load(&pattern)?);
    eprintln!("Loaded {} blocks from {pattern}", feed.block_count());
    let address: SocketAddr = env::var("FOXCONNECT_BIND")
        .unwrap_or_else(|_| "0.0.0.0:5000".into())
        .parse()?;
    let listener = tokio::net::TcpListener::bind(address).await?;
    eprintln!("FoxConnect listening on http://{}", listener.local_addr()?);
    tokio::spawn(refresh(Arc::clone(&feed)));

    axum::serve(listener, http::router(feed))
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;

    Ok(())
}

async fn refresh(feed: Arc<Feed>) {
    loop {
        tokio::time::sleep(Duration::from_secs(30)).await;
        let feed = Arc::clone(&feed);

        match tokio::task::spawn_blocking(move || feed.refresh()).await {
            Ok(Ok(())) => (),
            Ok(Err(error)) => eprintln!("Keeping previous snapshot: {error}"),
            Err(error) => eprintln!("Refresh failed: {error}"),
        }
    }
}
