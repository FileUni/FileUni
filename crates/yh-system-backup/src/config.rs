use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio::sync::RwLock;
use toml_edit::{Array, DocumentMut, Item, Value};
pub use yh_config_infra::{
    BaseConfigManager, ConfigApp, ConfigDoc, impl_config_manager_boilerplate,
};

pub const DEFAULT_BACKUP_INCLUDE_TABLES: &[&str] = &[
    "yh_users",
    "yh_roles",
    "yh_permissions",
    "yh_role_permissions",
    "yh_user_permissions",
    "yh_blacklist",
    "yh_vfs_user_settings",
    "yh_vfs_ssh_keys",
    "yh_vfs_file_index",
    "yh_vfs_file_shares",
    "yh_vfs_wal",
    "yh_notifications",
    "yh_notification_recipients",
    "yh_journal_logs",
    "yh_account_totp",
    "yh_client_passwords",
];

pub fn default_backup_include_tables() -> Vec<Arc<str>> {
    DEFAULT_BACKUP_INCLUDE_TABLES
        .iter()
        .map(|name| Arc::<str>::from(*name))
        .collect()
}

pub fn apply_default_include_tables_to_example_config(example: &str) -> Result<String, String> {
    let mut doc = example
        .parse::<DocumentMut>()
        .map_err(|e| format!("Failed to parse generated example config: {}", e))?;

    let system_backup = doc["system_backup"].or_insert(Item::Table(Default::default()));
    let Some(system_backup_table) = system_backup.as_table_mut() else {
        return Err("system_backup section is not a TOML table".to_string());
    };

    let mut include_tables = Array::default();
    for table in DEFAULT_BACKUP_INCLUDE_TABLES {
        include_tables.push(*table);
    }
    system_backup_table["include_tables"] = Item::Value(Value::Array(include_tables));

    Ok(doc.to_string())
}

#[derive(Debug, Serialize, Deserialize, PartialEq, ConfigDoc)]
pub struct SystemBackupConfig {
    #[config(
        desc_zh = "备份时包含的数据库表列表",
        desc_en = "List of database tables to include in backup",
        example = "[\"yh_users\", \"yh_roles\", \"yh_permissions\", \"yh_role_permissions\", \"yh_user_permissions\", \"yh_blacklist\", \"yh_vfs_user_settings\", \"yh_vfs_ssh_keys\", \"yh_vfs_file_index\", \"yh_vfs_file_shares\", \"yh_vfs_wal\", \"yh_notifications\", \"yh_notification_recipients\", \"yh_journal_logs\", \"yh_account_totp\", \"yh_client_passwords\"]"
    )]
    pub include_tables: Option<Vec<Arc<str>>>,
    #[config(
        desc_zh = "备份时包含的配置文件列表",
        desc_en = "List of configuration files to include in backup",
        example = "[\"{RUNTIMEDIR}/config.toml\"]"
    )]
    pub config_files: Option<Vec<Arc<str>>>,
    #[config(
        desc_zh = "备份时包含的目录列表",
        desc_en = "List of directories to include in backup",
        example = "[\"{RUNTIMEDIR}/uploads\"]"
    )]
    pub include_dirs: Option<Vec<Arc<str>>>,
    #[config(
        desc_zh = "排除的路径模式列表",
        desc_en = "List of path patterns to exclude from backup",
        example = "[\"*.tmp\", \"node_modules\"]"
    )]
    pub exclude_patterns: Option<Vec<Arc<str>>>,
    #[config(
        desc_zh = "服务器本地备份存储目录",
        desc_en = "Directory on the server to store local backups",
        example = "{RUNTIMEDIR}/backups"
    )]
    pub local_backup_dir: Option<Arc<str>>,
    #[config(
        desc_zh = "最大允许的备份文件大小(MB)",
        desc_en = "Maximum allowed backup file size (MB)",
        example = "1024"
    )]
    pub max_backup_size_mb: Option<u64>,
    #[config(
        desc_zh = "临时工作目录",
        desc_en = "Temporary working directory for backup operations",
        example = "{TEMPDIR}/backup"
    )]
    pub temp_dir: Option<Arc<str>>,
}

impl SystemBackupConfig {
    pub fn validate(&self, section: &str, errors: &mut Vec<String>) {
        let s = section;
        yh_config_infra::config_collect_not_empty_vec!(
            self.include_tables,
            s,
            "include_tables",
            errors
        );
        yh_config_infra::config_collect_not_empty_vec!(
            self.config_files,
            s,
            "config_files",
            errors
        );
        yh_config_infra::config_collect_not_empty_vec!(
            self.include_dirs,
            s,
            "include_dirs",
            errors
        );
        yh_config_infra::config_collect_not_empty_vec!(
            self.exclude_patterns,
            s,
            "exclude_patterns",
            errors
        );
        yh_config_infra::config_collect_not_empty!(
            self.local_backup_dir,
            s,
            "local_backup_dir",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.max_backup_size_mb,
            s,
            "max_backup_size_mb",
            errors
        );
        yh_config_infra::config_collect_range!(
            self.max_backup_size_mb,
            s,
            "max_backup_size_mb",
            64,
            102400,
            errors
        );
        yh_config_infra::config_collect_not_empty!(self.temp_dir, s, "temp_dir", errors);
    }
    pub fn get_include_tables(&self) -> &[Arc<str>] {
        yh_config_infra::config_require_slice!(
            self.include_tables,
            "system_backup",
            "include_tables"
        )
    }
    pub fn get_config_files(&self) -> &[Arc<str>] {
        yh_config_infra::config_require_slice!(self.config_files, "system_backup", "config_files")
    }
    pub fn get_include_dirs(&self) -> &[Arc<str>] {
        yh_config_infra::config_require_slice!(self.include_dirs, "system_backup", "include_dirs")
    }
    pub fn get_exclude_patterns(&self) -> &[Arc<str>] {
        yh_config_infra::config_require_slice!(
            self.exclude_patterns,
            "system_backup",
            "exclude_patterns"
        )
    }
    pub fn get_local_backup_dir(&self) -> &str {
        yh_config_infra::config_require_str!(
            self.local_backup_dir,
            "system_backup",
            "local_backup_dir"
        )
    }
    pub fn get_max_backup_size_mb(&self) -> u64 {
        yh_config_infra::config_require_clone!(
            self.max_backup_size_mb,
            "system_backup",
            "max_backup_size_mb"
        )
    }
    pub fn get_temp_dir(&self) -> &str {
        yh_config_infra::config_require_str!(self.temp_dir, "system_backup", "temp_dir")
    }
}

#[derive(Debug, Serialize, Deserialize, PartialEq, ConfigDoc)]
pub struct SystemBackupAppConfig {
    #[config(
        desc_zh = "系统备份与恢复配置",
        desc_en = "System backup and restore configuration"
    )]
    pub system_backup: SystemBackupConfig,
}

impl ConfigApp for SystemBackupAppConfig {
    fn get_section_name() -> &'static str {
        "system_backup"
    }
}

impl SystemBackupAppConfig {
    pub fn validate(&self, errors: &mut Vec<String>) {
        self.system_backup
            .validate(Self::get_section_name(), errors);
    }
}

pub struct SystemBackupConfigManager {
    pub inner: BaseConfigManager<SystemBackupAppConfig>,
}

impl SystemBackupConfigManager {
    pub async fn new(config_path: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let inner = BaseConfigManager::new(config_path).await?;
        Ok(SystemBackupConfigManager { inner })
    }
    pub fn get_config_arc(&self) -> Arc<RwLock<Arc<SystemBackupAppConfig>>> {
        self.inner.get_config_arc()
    }
    pub async fn validate(&self) -> Result<(), String> {
        self.inner
            .with_config(|cfg| {
                let mut errors = Vec::new();
                cfg.validate(&mut errors);
                if errors.is_empty() {
                    Ok(())
                } else {
                    Err(errors.join(", "))
                }
            })
            .await
    }
}

impl_config_manager_boilerplate!(
    SystemBackupConfigManager,
    SystemBackupAppConfig,
    SYSTEM_BACKUP_CONFIG_MANAGER,
    init_system_backup_config,
    get_system_backup_config_manager
);

pub fn get_system_backup_config() -> Option<Arc<RwLock<Arc<SystemBackupAppConfig>>>> {
    get_config_arc()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_get_section_name() {
        assert_eq!(SystemBackupAppConfig::get_section_name(), "system_backup");
    }

    #[test]
    fn test_validate_all_none_produces_errors() {
        let config = SystemBackupAppConfig {
            system_backup: SystemBackupConfig {
                include_tables: None,
                config_files: None,
                include_dirs: None,
                exclude_patterns: None,
                local_backup_dir: None,
                max_backup_size_mb: None,
                temp_dir: None,
            },
        };
        let mut errors = Vec::new();
        config.validate(&mut errors);

        assert_eq!(errors.len(), 8);
    }

    #[test]
    fn test_validate_all_valid_produces_no_errors() {
        let config = SystemBackupAppConfig {
            system_backup: SystemBackupConfig {
                include_tables: Some(vec!["yh_users".into()]),
                config_files: Some(vec!["{RUNTIMEDIR}/config.toml".into()]),
                include_dirs: Some(vec!["{RUNTIMEDIR}/uploads".into()]),
                exclude_patterns: Some(vec!["*.tmp".into()]),
                local_backup_dir: Some("{RUNTIMEDIR}/backups".into()),
                max_backup_size_mb: Some(1024),
                temp_dir: Some("{TEMPDIR}/backup".into()),
            },
        };
        let mut errors = Vec::new();
        config.validate(&mut errors);
        assert!(errors.is_empty());
    }

    #[test]
    fn test_apply_default_include_tables_to_example_config() {
        let patched = apply_default_include_tables_to_example_config(
            "[system_backup]\ninclude_tables = []\n",
        )
        .expect("patch should succeed");
        let doc = patched
            .parse::<toml_edit::DocumentMut>()
            .expect("patched TOML must parse");
        let tables = doc["system_backup"]["include_tables"]
            .as_array()
            .expect("include_tables should exist");

        assert_eq!(tables.len(), DEFAULT_BACKUP_INCLUDE_TABLES.len());
        assert_eq!(
            tables.get(0).and_then(|v| v.as_str()),
            Some(DEFAULT_BACKUP_INCLUDE_TABLES[0])
        );
    }
}
