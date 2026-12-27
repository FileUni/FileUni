use anyhow::{Result, anyhow};
use once_cell::sync::Lazy;
use sea_orm::{DatabaseConnection, DatabaseTransaction, EntityTrait, IntoActiveModel};
use serde::{Serialize, de::DeserializeOwned};
use std::collections::HashMap;
use tokio::sync::RwLock;
use tracing::info;

#[async_trait::async_trait]
pub trait Backupable: Send + Sync {
    fn table_name(&self) -> String;

    async fn dump_to_writer(
        &self,
        db: &DatabaseConnection,
        writer: &mut (dyn tokio::io::AsyncWrite + Unpin + Send),
    ) -> Result<u64>;

    async fn restore_from_reader(
        &self,
        db: &DatabaseTransaction,
        reader: &mut (dyn tokio::io::AsyncRead + Unpin + Send),
    ) -> Result<u64>;
}
struct BackupableWrapper<E> {
    _marker: std::marker::PhantomData<E>,
}
impl<E> BackupableWrapper<E> {
    pub fn new() -> Self {
        Self {
            _marker: std::marker::PhantomData,
        }
    }
}
#[async_trait::async_trait]
impl<E> Backupable for BackupableWrapper<E>
where
    E: EntityTrait + Default + Sync + Send,
    E::Model: Serialize + DeserializeOwned + IntoActiveModel<E::ActiveModel> + Send + Sync,
    E::ActiveModel: sea_orm::ActiveModelTrait<Entity = E> + Send + Sync,
{
    fn table_name(&self) -> String {
        E::default().table_name().to_string()
    }
    async fn dump_to_writer(
        &self,
        db: &DatabaseConnection,
        writer: &mut (dyn tokio::io::AsyncWrite + Unpin + Send),
    ) -> Result<u64> {
        use futures::StreamExt;
        use tokio::io::AsyncWriteExt;
        let mut stream = E::find().stream(db).await?;
        let mut count = 0;
        while let Some(item_res) = stream.next().await {
            let item = item_res?;
            let bytes =
                rmp_serde::to_vec(&item).map_err(|e| anyhow!("Failed to serialize row: {}", e))?;
            writer.write_all(&bytes).await?;
            count += 1;
        }
        writer.flush().await?;
        Ok(count)
    }
    async fn restore_from_reader(
        &self,
        db: &DatabaseTransaction,
        reader: &mut (dyn tokio::io::AsyncRead + Unpin + Send),
    ) -> Result<u64> {
        use tokio::io::AsyncReadExt;
        let table_name = self.table_name();

        E::delete_many()
            .exec(db)
            .await
            .map_err(|e| anyhow!("Failed to clear table {}: {}", table_name, e))?;
        let mut raw = Vec::new();
        reader
            .read_to_end(&mut raw)
            .await
            .map_err(|e| anyhow!("Failed to read backup data for {}: {}", table_name, e))?;
        let mut reader_sync = std::io::Cursor::new(raw);
        let mut count = 0;
        let mut batch = Vec::new();
        loop {
            let result: Result<E::Model, rmp_serde::decode::Error> =
                rmp_serde::from_read(&mut reader_sync);
            match result {
                Ok(model) => {
                    batch.push(model.into_active_model());
                    count += 1;
                    if batch.len() >= 100 {
                        E::insert_many(batch.drain(..))
                            .exec(db)
                            .await
                            .map_err(|e| {
                                anyhow!("Failed to insert batch for {}: {}", table_name, e)
                            })?;
                    }
                }
                Err(rmp_serde::decode::Error::InvalidDataRead(e))
                    if e.kind() == std::io::ErrorKind::UnexpectedEof =>
                {
                    break;
                }
                Err(e) => {
                    let err_str = e.to_string();
                    if err_str.contains("EOF")
                        || err_str.contains("unexpected end of file")
                        || err_str.contains("failed to fill whole buffer")
                    {
                        break;
                    }
                    return Err(anyhow!(
                        "Failed to deserialize for table {}: {}",
                        table_name,
                        e
                    ));
                }
            }
        }
        if !batch.is_empty() {
            E::insert_many(batch)
                .exec(db)
                .await
                .map_err(|e| anyhow!("Failed to insert final batch for {}: {}", table_name, e))?;
        }
        Ok(count)
    }
}
type RegistryMap = HashMap<String, Box<dyn Backupable>>;
static REGISTRY: Lazy<RwLock<RegistryMap>> = Lazy::new(|| RwLock::new(HashMap::new()));
pub async fn register_entity<E>()
where
    E: EntityTrait + Default + 'static + Sync + Send,
    E::Model: Serialize + DeserializeOwned + IntoActiveModel<E::ActiveModel> + Send + Sync,
    E::ActiveModel: sea_orm::ActiveModelTrait<Entity = E> + Send + Sync,
{
    let wrapper = BackupableWrapper::<E>::new();
    let name = wrapper.table_name();
    let mut map = REGISTRY.write().await;
    map.insert(name.to_owned(), Box::new(wrapper));
    info!("Registered entity for backup: {}", name);
}
pub async fn dump_table(
    table_name: &str,
    db: &DatabaseConnection,
    writer: &mut (dyn tokio::io::AsyncWrite + Unpin + Send),
) -> Result<u64> {
    let map = REGISTRY.read().await;
    if let Some(b) = map.get(table_name) {
        b.dump_to_writer(db, writer).await
    } else {
        Err(anyhow!("Table {} not registered", table_name))
    }
}
pub async fn restore_table(
    table_name: &str,
    db: &DatabaseTransaction,
    reader: &mut (dyn tokio::io::AsyncRead + Unpin + Send),
) -> Result<u64> {
    let map = REGISTRY.read().await;
    if let Some(b) = map.get(table_name) {
        b.restore_from_reader(db, reader).await
    } else {
        Err(anyhow!("Table {} not registered", table_name))
    }
}
pub async fn get_registered_tables() -> Vec<String> {
    let map = REGISTRY.read().await;
    map.keys().cloned().collect()
}
