use crate::models::{
    PermissionEntity, PermissionModel, RoleEntity, RoleModel, RolePermissionActiveModel,
    RolePermissionEntity, UserPermissionEntity, UserPermissionModel, users,
};
use crate::models::{RolePermissionView, UpdateRolePermissionsRequest};
use sea_orm::sea_query::Index;
use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, ColumnTrait, ConnectionTrait, DatabaseConnection,
    EntityTrait, QueryFilter, QueryOrder, QuerySelect, Schema, Statement, TransactionTrait,
};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use yh_console_log::yhlog;
use yh_database::DbResult;

#[derive(Clone, Debug)]
pub struct EntitlementsData {
    pub permissions: Vec<Arc<str>>,
    pub allow_overrides: Vec<Arc<str>>,
    pub deny_overrides: Vec<Arc<str>>,
}

pub struct AuthzService;

impl AuthzService {
    pub async fn create_authz_tables(db: &DatabaseConnection) -> DbResult<()> {
        let backend = db.get_database_backend();
        let schema = Schema::new(backend);
        let create_roles = schema
            .create_table_from_entity(RoleEntity)
            .if_not_exists()
            .to_owned();
        let create_permissions = schema
            .create_table_from_entity(PermissionEntity)
            .if_not_exists()
            .to_owned();
        let create_role_permissions = schema
            .create_table_from_entity(RolePermissionEntity)
            .if_not_exists()
            .to_owned();
        let create_user_permissions = schema
            .create_table_from_entity(UserPermissionEntity)
            .if_not_exists()
            .to_owned();
        for stmt in [
            create_roles,
            create_permissions,
            create_role_permissions,
            create_user_permissions,
        ] {
            db.execute(backend.build(&stmt)).await?;
        }
        Self::create_role_permission_indexes_internal(db).await?;
        let txn_res = db
            .transaction::<_, (), sea_orm::DbErr>(|txn| {
                Box::pin(async move {
                    Self::seed_defaults_internal(txn).await?;
                    Ok(())
                })
            })
            .await;
        if let Err(e) = txn_res {
            let message = e.to_string();
            if message.contains("cannot rollback") || message.contains("no transaction is active") {
                yhlog(
                    "warn",
                    "Transaction already rolled back by database automatically",
                );
                return Err(sea_orm::DbErr::Custom(format!(
                    "Transaction failed and was auto-rolled back: {}",
                    message
                )));
            }
            return Err(match e {
                sea_orm::TransactionError::Connection(db_err) => db_err,
                sea_orm::TransactionError::Transaction(db_err) => db_err,
            });
        }
        Ok(())
    }

    async fn create_role_permission_indexes_internal<C: ConnectionTrait>(db: &C) -> DbResult<()> {
        let backend = db.get_database_backend();
        let role_perm_idx = Index::create()
            .name("idx_yh_role_permissions_role_id")
            .table(crate::models::role_permissions::Entity)
            .col(crate::models::role_permissions::Column::RoleId)
            .if_not_exists()
            .to_owned();
        let user_perm_idx = Index::create()
            .name("idx_yh_user_permissions_user_id")
            .table(crate::models::user_permissions::Entity)
            .col(crate::models::user_permissions::Column::UserId)
            .if_not_exists()
            .to_owned();
        db.execute(backend.build(&role_perm_idx)).await?;
        db.execute(backend.build(&user_perm_idx)).await?;
        Ok(())
    }

    async fn seed_defaults_internal<C: ConnectionTrait>(db: &C) -> DbResult<()> {
        let now = chrono::Utc::now();
        let default_roles = vec![
            (
                0,
                "superadmin",
                "Super Administrator",
                "Built-in super administrator role",
                true,
                0,
            ),
            (100, "user", "User", "Built-in regular user role", true, 0),
        ];
        for (role_id, role_key, name, description, is_system, default_storage_quota) in
            default_roles
        {
            if RoleEntity::find_by_id(role_id).one(db).await?.is_none() {
                let model = crate::models::roles::ActiveModel {
                    role_id: Set(role_id),
                    role_key: Set(role_key.to_string()),
                    name: Set(name.to_string()),
                    description: Set(Some(description.to_string())),
                    is_system: Set(is_system),
                    default_storage_quota: Set(default_storage_quota),
                    created_at: Set(now.into()),
                    updated_at: Set(now.into()),
                };
                let _ = model.insert(db).await?;
            }
        }
        let default_permissions = vec![
            (
                "admin.access",
                "admin",
                "System management entry permission",
                "Admin entry permission",
            ),
            (
                "admin.user.manage",
                "admin",
                "User management permission",
                "User management permission",
            ),
            (
                "admin.role.manage",
                "admin",
                "Role permission management permission",
                "Role permission management permission",
            ),
            (
                "feature.quota.manage",
                "feature",
                "Quota management permission",
                "Quota management permission",
            ),
        ];
        for (perm_key, module_key, desc_zh, desc_en) in default_permissions {
            if PermissionEntity::find_by_id(perm_key.to_string())
                .one(db)
                .await?
                .is_none()
            {
                let model = crate::models::permissions::ActiveModel {
                    perm_key: Set(perm_key.to_string()),
                    module_key: Set(module_key.to_string()),
                    desc_zh: Set(desc_zh.to_string()),
                    desc_en: Set(desc_en.to_string()),
                    created_at: Set(now.into()),
                    updated_at: Set(now.into()),
                };
                let _ = model.insert(db).await?;
            }
        }
        let super_permissions = Self::list_permission_keys_internal(db).await?;
        Self::replace_role_permissions_internal(db, 0, &super_permissions).await?;
        let user_permissions: Vec<String> = vec![];
        Self::replace_role_permissions_internal(db, 100, &user_permissions).await?;
        Ok(())
    }

    pub async fn list_roles_with_permissions(
        db: &DatabaseConnection,
    ) -> DbResult<Vec<RolePermissionView>> {
        let roles = RoleEntity::find()
            .order_by_asc(crate::models::roles::Column::RoleId)
            .all(db)
            .await?;
        let relations = RolePermissionEntity::find().all(db).await?;
        let mut permissions_by_role: BTreeMap<i16, Vec<String>> = BTreeMap::new();
        for relation in relations {
            permissions_by_role
                .entry(relation.role_id)
                .or_default()
                .push(relation.perm_key);
        }
        let views = roles
            .into_iter()
            .map(|role| {
                let mut permission_keys = Vec::new();
                if let Some(keys) = permissions_by_role.remove(&role.role_id) {
                    permission_keys = keys;
                }
                RolePermissionView {
                    role_id: role.role_id,
                    role_key: role.role_key,
                    name: role.name,
                    description: role.description,
                    is_system: role.is_system,
                    default_storage_quota: role.default_storage_quota,
                    permission_keys,
                }
            })
            .collect();
        Ok(views)
    }

    pub async fn list_permissions(db: &DatabaseConnection) -> DbResult<Vec<PermissionModel>> {
        Self::list_permissions_internal(db).await
    }

    async fn list_permissions_internal<C: ConnectionTrait>(
        db: &C,
    ) -> DbResult<Vec<PermissionModel>> {
        PermissionEntity::find()
            .order_by_asc(crate::models::permissions::Column::PermKey)
            .all(db)
            .await
    }

    pub async fn update_role_permissions(
        db: &DatabaseConnection,
        role_id: i16,
        request: &UpdateRolePermissionsRequest,
    ) -> DbResult<()> {
        if RoleEntity::find_by_id(role_id).one(db).await?.is_none() {
            return Err(sea_orm::DbErr::Custom("Role not found".to_string()));
        }
        for key in &request.permission_keys {
            if PermissionEntity::find_by_id(key.as_str())
                .one(db)
                .await?
                .is_none()
            {
                return Err(sea_orm::DbErr::Custom(format!(
                    "Permission key not found: {}",
                    key
                )));
            }
        }
        Self::replace_role_permissions(db, role_id, &request.permission_keys).await?;
        if let Some(default_storage_quota) = request.default_storage_quota
            && let Some(role) = RoleEntity::find_by_id(role_id).one(db).await?
        {
            let mut active: crate::models::roles::ActiveModel = role.into();
            active.default_storage_quota = Set(default_storage_quota);
            active.updated_at = Set(chrono::Utc::now().into());
            let _ = active.update(db).await?;
        }
        Ok(())
    }

    async fn replace_role_permissions(
        db: &DatabaseConnection,
        role_id: i16,
        permission_keys: &[String],
    ) -> DbResult<()> {
        Self::replace_role_permissions_internal(db, role_id, permission_keys).await
    }

    async fn replace_role_permissions_internal<C: ConnectionTrait>(
        db: &C,
        role_id: i16,
        permission_keys: &[String],
    ) -> DbResult<()> {
        let existing = RolePermissionEntity::find()
            .filter(crate::models::role_permissions::Column::RoleId.eq(role_id))
            .all(db)
            .await?;
        for item in existing {
            let model: RolePermissionActiveModel = item.into();
            let _ = model.delete(db).await?;
        }
        let now = chrono::Utc::now();
        for key in permission_keys {
            let model = RolePermissionActiveModel {
                role_id: Set(role_id),
                perm_key: Set(key.to_owned()),
                created_at: Set(now.into()),
            };
            let _ = model.insert(db).await?;
        }
        Ok(())
    }

    pub async fn list_permission_keys(db: &DatabaseConnection) -> DbResult<Vec<String>> {
        Self::list_permission_keys_internal(db).await
    }

    async fn list_permission_keys_internal<C: ConnectionTrait>(db: &C) -> DbResult<Vec<String>> {
        let permissions = Self::list_permissions_internal(db).await?;
        Ok(permissions.into_iter().map(|item| item.perm_key).collect())
    }

    pub async fn resolve_entitlements(
        db: &DatabaseConnection,
        user_id: &str,
        role_id: i16,
    ) -> DbResult<EntitlementsData> {
        if role_id == 0 {
            let permissions = Self::list_permission_keys(db).await?;
            return Ok(EntitlementsData {
                permissions: permissions.into_iter().map(Arc::from).collect(),
                allow_overrides: Vec::new(),
                deny_overrides: Vec::new(),
            });
        }
        let role_permissions = RolePermissionEntity::find()
            .filter(crate::models::role_permissions::Column::RoleId.eq(role_id))
            .all(db)
            .await?;
        let user_permissions = UserPermissionEntity::find()
            .filter(crate::models::user_permissions::Column::UserId.eq(user_id.to_string()))
            .all(db)
            .await?;

        let mut effective = BTreeSet::new();
        for item in role_permissions {
            effective.insert(Arc::from(item.perm_key.as_str()));
        }

        let mut allow_overrides = Vec::new();
        let mut deny_overrides = Vec::new();
        for user_permission in user_permissions {
            let perm_key_arc: Arc<str> = Arc::from(user_permission.perm_key.as_str());
            if user_permission.effect > 0 {
                effective.insert(Arc::clone(&perm_key_arc));
                allow_overrides.push(perm_key_arc);
            } else if user_permission.effect < 0 {
                effective.remove(&perm_key_arc);
                deny_overrides.push(perm_key_arc);
            }
        }
        Ok(EntitlementsData {
            permissions: effective.into_iter().collect(),
            allow_overrides,
            deny_overrides,
        })
    }

    pub async fn has_permission(
        db: &DatabaseConnection,
        user_id: &str,
        role_id: i16,
        permission_key: &str,
    ) -> DbResult<bool> {
        if role_id == 0 {
            return Ok(true);
        }
        let entitlements = Self::resolve_entitlements(db, user_id, role_id).await?;
        Ok(entitlements
            .permissions
            .iter()
            .any(|item| item.as_ref() == permission_key))
    }

    pub async fn ensure_user_role_exists(db: &DatabaseConnection, role_id: i16) -> DbResult<()> {
        if role_id == 0 {
            return Ok(());
        }
        if role_id < 100 {
            return Err(sea_orm::DbErr::Custom(
                "Role id must be 0 or >= 100".to_string(),
            ));
        }
        if RoleEntity::find_by_id(role_id).one(db).await?.is_none() {
            return Err(sea_orm::DbErr::Custom("Role id does not exist".to_string()));
        }
        Ok(())
    }

    pub async fn get_default_storage_quota_by_role(
        db: &DatabaseConnection,
        role_id: i16,
    ) -> DbResult<Option<i64>> {
        let role = RoleEntity::find_by_id(role_id).one(db).await?;
        Ok(role.map(|item| item.default_storage_quota))
    }

    pub async fn sync_missing_roles_from_users(db: &DatabaseConnection) -> DbResult<()> {
        Self::sync_missing_roles_from_users_internal(db).await
    }

    async fn sync_missing_roles_from_users_internal<C: ConnectionTrait>(db: &C) -> DbResult<()> {
        let role_ids = users::Entity::find()
            .select_only()
            .column(users::Column::RoleId)
            .filter(users::Column::DeletedAt.is_null())
            .into_tuple::<i16>()
            .all(db)
            .await?
            .into_iter()
            .collect::<BTreeSet<_>>();
        for role_id in role_ids {
            if role_id == 0 || RoleEntity::find_by_id(role_id).one(db).await?.is_some() {
                continue;
            }
            let now = chrono::Utc::now();
            let model = crate::models::roles::ActiveModel {
                role_id: Set(role_id),
                role_key: Set(format!("role_{}", role_id)),
                name: Set(format!("Role {}", role_id)),
                description: Set(Some("Auto generated".to_string())),
                is_system: Set(false),
                default_storage_quota: Set(0),
                created_at: Set(now.into()),
                updated_at: Set(now.into()),
            };
            let _ = model.insert(db).await?;
        }
        Ok(())
    }

    pub async fn upsert_user_permission(
        db: &DatabaseConnection,
        user_id: &str,
        perm_key: &str,
        effect: i16,
        assigned_by: Option<&str>,
    ) -> DbResult<()> {
        if PermissionEntity::find_by_id(perm_key.to_string())
            .one(db)
            .await?
            .is_none()
        {
            return Err(sea_orm::DbErr::Custom(
                "Permission key not found".to_string(),
            ));
        }
        let existing =
            UserPermissionEntity::find_by_id((user_id.to_string(), perm_key.to_string()))
                .one(db)
                .await?;
        let now = chrono::Utc::now();
        match existing {
            Some(model) => {
                let mut active: crate::models::user_permissions::ActiveModel = model.into();
                active.effect = Set(effect);
                active.assigned_by = Set(assigned_by.map(|item| item.to_string()));
                active.assigned_at = Set(now.into());
                let _ = active.update(db).await?;
            }
            None => {
                let model = crate::models::user_permissions::ActiveModel {
                    user_id: Set(user_id.to_string()),
                    perm_key: Set(perm_key.to_string()),
                    effect: Set(effect),
                    assigned_by: Set(assigned_by.map(|item| item.to_string())),
                    assigned_at: Set(now.into()),
                };
                let _ = model.insert(db).await?;
            }
        }
        Ok(())
    }

    pub async fn list_user_permission_overrides(
        db: &DatabaseConnection,
        user_id: &str,
    ) -> DbResult<Vec<UserPermissionModel>> {
        UserPermissionEntity::find()
            .filter(crate::models::user_permissions::Column::UserId.eq(user_id.to_string()))
            .order_by_asc(crate::models::user_permissions::Column::PermKey)
            .all(db)
            .await
    }

    pub async fn replace_user_permission_overrides(
        db: &DatabaseConnection,
        user_id: &str,
        overrides: &[(String, i16)],
        assigned_by: Option<&str>,
    ) -> DbResult<()> {
        let existing = Self::list_user_permission_overrides(db, user_id).await?;
        for item in existing {
            let model: crate::models::user_permissions::ActiveModel = item.into();
            let _ = model.delete(db).await?;
        }
        for (perm_key, effect) in overrides {
            if *effect == 0 {
                continue;
            }
            Self::upsert_user_permission(db, user_id, perm_key, *effect, assigned_by).await?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::users;
    use crate::services::database::DatabaseService;
    use sea_orm::{Database, DatabaseConnection};

    async fn setup_db() -> Result<DatabaseConnection, Box<dyn std::error::Error>> {
        Ok(Database::connect("sqlite::memory:").await?)
    }

    #[tokio::test]
    async fn sync_missing_roles_from_users_creates_roles_for_existing_user_role_ids()
    -> Result<(), Box<dyn std::error::Error>> {
        let db = setup_db().await?;
        DatabaseService::create_users_table(&db).await?;
        AuthzService::create_authz_tables(&db).await?;

        let now = chrono::Utc::now();
        let user = users::ActiveModel {
            id: Set(1),
            username: Set("role_sync_user".to_string()),
            email: Set(None),
            password_hash: Set(
                "$2b$10$012345678901234567890uP9K0Q8R.g2A8kYj1s6Bv5Z5V9M6Qj5W".to_string(),
            ),
            password_type: Set(2),
            full_name: Set("role_sync_user".to_string()),
            nickname: Set(None),
            bio: Set(None),
            phone: Set(None),
            other_phones: Set(None),
            email_verified: Set(false),
            email_verified_at: Set(None),
            phone_verified: Set(false),
            phone_verified_at: Set(None),
            security_question: Set(None),
            security_answer: Set(None),
            security_answer_type: Set(None),
            role_id: Set(233),
            status: Set("active".to_string()),
            created_at: Set(now.into()),
            updated_at: Set(now.into()),
            last_login_at: Set(None),
            deleted_at: Set(None),
        };
        let _ = user.insert(&db).await?;

        AuthzService::sync_missing_roles_from_users(&db).await?;

        let synced_role = RoleEntity::find_by_id(233_i16).one(&db).await?;
        let Some(synced_role) = synced_role else {
            return Err("missing synced role".into());
        };
        assert_eq!(synced_role.role_id, 233);
        assert_eq!(synced_role.role_key, "role_233");
        assert_eq!(synced_role.name, "Role 233");

        Ok(())
    }
}
