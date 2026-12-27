pub mod entities;
pub mod handlers;
pub mod manager;
pub mod matcher;
pub mod openapi;
pub mod proxy;
pub mod router;
pub mod server;
pub use manager::{
    WebsiteRuntimeManager, get_website_runtime_manager, init_website_runtime_manager,
};
use sea_orm::{ConnectionTrait, DatabaseConnection, Schema};
pub async fn init_db(db: &DatabaseConnection) -> Result<(), sea_orm::DbErr> {
    let schema = Schema::new(db.get_database_backend());
    let builder = db.get_database_backend();

    let stmt = builder.build(
        schema
            .create_table_from_entity(entities::web_site::Entity)
            .if_not_exists(),
    );
    db.execute(stmt).await?;
    Ok(())
}
