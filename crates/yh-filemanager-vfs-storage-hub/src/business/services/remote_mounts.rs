use super::super::entities::remote_mount;
use super::{VfsCommonError, VfsCommonResult};
use chrono::Utc;
use sea_orm::*;

#[derive(Debug, Clone)]
pub struct RemoteMountSnapshot {
    pub model: remote_mount::Model,
}

#[derive(Debug, Clone)]
pub struct NewRemoteMount {
    pub id: String,
    pub user_id: String,
    pub name: String,
    pub kind: String,
    pub backend_name: Option<String>,
    pub local_path: Option<String>,
    pub mount_dir: String,
    pub quota_bytes: i64,
    pub enable: bool,
}

#[derive(Debug, Clone, Default)]
pub struct RemoteMountUpdatePatch {
    pub name: Option<String>,
    pub mount_dir: Option<String>,
    pub quota_bytes: Option<i64>,
    pub enable: Option<bool>,
}

pub struct RemoteMountService;

impl RemoteMountService {
    pub async fn list_user_mounts(
        db: &DatabaseConnection,
        user_id: &str,
    ) -> VfsCommonResult<Vec<RemoteMountSnapshot>> {
        let rows = remote_mount::Entity::find()
            .filter(remote_mount::Column::UserId.eq(user_id))
            .order_by_asc(remote_mount::Column::CreatedAt)
            .all(db)
            .await?;
        Ok(rows
            .into_iter()
            .map(|model| RemoteMountSnapshot { model })
            .collect())
    }

    pub async fn list_all_mounts(
        db: &DatabaseConnection,
    ) -> VfsCommonResult<Vec<RemoteMountSnapshot>> {
        let rows = remote_mount::Entity::find()
            .order_by_asc(remote_mount::Column::UserId)
            .order_by_asc(remote_mount::Column::CreatedAt)
            .all(db)
            .await?;
        Ok(rows
            .into_iter()
            .map(|model| RemoteMountSnapshot { model })
            .collect())
    }

    pub async fn count_user_mounts(db: &DatabaseConnection, user_id: &str) -> VfsCommonResult<u64> {
        remote_mount::Entity::find()
            .filter(remote_mount::Column::UserId.eq(user_id))
            .count(db)
            .await
            .map_err(VfsCommonError::from)
    }

    pub async fn get_user_mount(
        db: &DatabaseConnection,
        user_id: &str,
        mount_id: &str,
    ) -> VfsCommonResult<Option<RemoteMountSnapshot>> {
        let row = remote_mount::Entity::find_by_id(mount_id.to_string())
            .filter(remote_mount::Column::UserId.eq(user_id))
            .one(db)
            .await?;
        Ok(row.map(|model| RemoteMountSnapshot { model }))
    }

    pub async fn create_mount(
        db: &DatabaseConnection,
        mount: NewRemoteMount,
    ) -> VfsCommonResult<remote_mount::Model> {
        let now = Utc::now();
        remote_mount::ActiveModel {
            id: Set(mount.id),
            user_id: Set(mount.user_id),
            name: Set(mount.name),
            kind: Set(mount.kind),
            backend_name: Set(mount.backend_name),
            local_path: Set(mount.local_path),
            mount_dir: Set(mount.mount_dir),
            quota_bytes: Set(mount.quota_bytes),
            storage_used: Set(0),
            enable: Set(mount.enable),
            last_sync_at: Set(None),
            last_sync_status: Set(None),
            last_error: Set(None),
            created_at: Set(now),
            updated_at: Set(now),
        }
        .insert(db)
        .await
        .map_err(VfsCommonError::from)
    }

    pub async fn update_mount(
        db: &DatabaseConnection,
        user_id: &str,
        mount_id: &str,
        patch: RemoteMountUpdatePatch,
    ) -> VfsCommonResult<Option<remote_mount::Model>> {
        let Some(existing) = remote_mount::Entity::find_by_id(mount_id.to_string())
            .filter(remote_mount::Column::UserId.eq(user_id))
            .one(db)
            .await?
        else {
            return Ok(None);
        };
        let mut active: remote_mount::ActiveModel = existing.into();
        if let Some(value) = patch.name {
            active.name = Set(value);
        }
        if let Some(value) = patch.mount_dir {
            active.mount_dir = Set(value);
        }
        if let Some(value) = patch.quota_bytes {
            active.quota_bytes = Set(value);
        }
        if let Some(value) = patch.enable {
            active.enable = Set(value);
        }
        active.updated_at = Set(Utc::now());
        active
            .update(db)
            .await
            .map(Some)
            .map_err(VfsCommonError::from)
    }

    pub async fn delete_mount(
        db: &DatabaseConnection,
        user_id: &str,
        mount_id: &str,
    ) -> VfsCommonResult<bool> {
        let result = remote_mount::Entity::delete_many()
            .filter(remote_mount::Column::Id.eq(mount_id))
            .filter(remote_mount::Column::UserId.eq(user_id))
            .exec(db)
            .await?;
        Ok(result.rows_affected > 0)
    }

    pub async fn update_storage_used(
        db: &DatabaseConnection,
        mount_id: &str,
        delta: i64,
    ) -> VfsCommonResult<()> {
        if let Some(model) = remote_mount::Entity::find_by_id(mount_id.to_string())
            .one(db)
            .await?
        {
            let mut active: remote_mount::ActiveModel = model.clone().into();
            active.storage_used = Set((model.storage_used + delta).max(0));
            active.updated_at = Set(Utc::now());
            active.update(db).await?;
        }
        Ok(())
    }

    pub async fn mark_sync_running(db: &DatabaseConnection, mount_id: &str) -> VfsCommonResult<()> {
        remote_mount::Entity::update_many()
            .col_expr(
                remote_mount::Column::LastSyncStatus,
                sea_orm::sea_query::Expr::value(Some("running")),
            )
            .col_expr(
                remote_mount::Column::LastError,
                sea_orm::sea_query::Expr::value(Option::<String>::None),
            )
            .col_expr(
                remote_mount::Column::UpdatedAt,
                sea_orm::sea_query::Expr::value(Utc::now()),
            )
            .filter(remote_mount::Column::Id.eq(mount_id))
            .exec(db)
            .await?;
        Ok(())
    }

    pub async fn mark_sync_finished(
        db: &DatabaseConnection,
        mount_id: &str,
        status: &str,
        error: Option<String>,
    ) -> VfsCommonResult<()> {
        let now = Utc::now();
        remote_mount::Entity::update_many()
            .col_expr(
                remote_mount::Column::LastSyncAt,
                sea_orm::sea_query::Expr::value(Some(now)),
            )
            .col_expr(
                remote_mount::Column::LastSyncStatus,
                sea_orm::sea_query::Expr::value(Some(status.to_string())),
            )
            .col_expr(
                remote_mount::Column::LastError,
                sea_orm::sea_query::Expr::value(error),
            )
            .col_expr(
                remote_mount::Column::UpdatedAt,
                sea_orm::sea_query::Expr::value(now),
            )
            .filter(remote_mount::Column::Id.eq(mount_id))
            .exec(db)
            .await?;
        Ok(())
    }
}
