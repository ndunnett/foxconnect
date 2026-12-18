use rexie::{ObjectStore, Rexie, TransactionMode};

use fc_core::Update;

async fn database() -> rexie::Result<Rexie> {
    Rexie::builder("foxconnect")
        .version(1)
        .add_object_store(ObjectStore::new("data"))
        .build()
        .await
}

pub async fn load() -> Option<Update> {
    let db = database().await.ok()?;
    let tx = db.transaction(&["data"], TransactionMode::ReadOnly).ok()?;
    let value = tx.store("data").ok()?.get("v2".into()).await.ok()??;
    serde_json::from_str(&value.as_string()?).ok()
}

pub async fn save(snapshot: String) -> rexie::Result<()> {
    let db = database().await?;
    let tx = db.transaction(&["data"], TransactionMode::ReadWrite)?;
    let store = tx.store("data")?;
    store.put(&snapshot.into(), Some(&"v2".into())).await?;
    store.delete("v1".into()).await?;
    tx.done().await?;
    Ok(())
}
