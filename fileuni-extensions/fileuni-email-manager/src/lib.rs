pub mod auth;
#[path = "config.rs"]
pub mod plugin_mail_config;
#[path = "email_api.rs"]
pub mod plugin_mail_api;
pub mod entities;
pub mod embedded_ui;
pub mod host_bridge;
pub mod services;

use sea_orm::{ConnectionTrait, DatabaseBackend, DatabaseConnection, Schema, Statement};

async fn ensure_renamed_legacy_tables(db: &DatabaseConnection) -> Result<(), sea_orm::DbErr> {
    if !matches!(db.get_database_backend(), DatabaseBackend::Sqlite) {
        return Ok(());
    }

    let rows = db
        .query_all(Statement::from_string(
            DatabaseBackend::Sqlite,
            "SELECT name FROM sqlite_master WHERE type = 'table'".to_string(),
        ))
        .await?;

    let existing = rows
        .into_iter()
        .filter_map(|row| row.try_get::<String>("", "name").ok())
        .collect::<std::collections::BTreeSet<_>>();

    for (legacy, current) in [
        ("yh_email_accounts", "yh_plg_email_accounts"),
        ("yh_email_folders", "yh_plg_email_folders"),
        ("yh_email_messages", "yh_plg_email_messages"),
        ("yh_email_drafts", "yh_plg_email_drafts"),
    ] {
        if existing.contains(legacy) && !existing.contains(current) {
            db.execute(Statement::from_string(
                DatabaseBackend::Sqlite,
                format!("ALTER TABLE {legacy} RENAME TO {current}"),
            ))
            .await?;
        }
    }

    Ok(())
}

pub async fn init_db(db: &DatabaseConnection) -> Result<(), sea_orm::DbErr> {
    ensure_renamed_legacy_tables(db).await?;

    let schema = Schema::new(db.get_database_backend());
    let builder = db.get_database_backend();

    let stmt = builder.build(
        schema
            .create_table_from_entity(entities::plugin_mail_account::Entity)
            .if_not_exists(),
    );
    db.execute(stmt).await?;

    let stmt = builder.build(
        schema
            .create_table_from_entity(entities::plugin_mail_folder::Entity)
            .if_not_exists(),
    );
    db.execute(stmt).await?;

    let stmt = builder.build(
        schema
            .create_table_from_entity(entities::plugin_mail_message::Entity)
            .if_not_exists(),
    );
    db.execute(stmt).await?;

    let stmt = builder.build(
        schema
            .create_table_from_entity(entities::plugin_mail_draft::Entity)
            .if_not_exists(),
    );
    db.execute(stmt).await?;

    Ok(())
}
