use once_cell::sync::OnceCell;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio::sync::RwLock;
use utoipa::ToSchema;
pub use yh_config_infra::{
    BaseConfigManager, ConfigApp, ConfigDoc, impl_config_manager_boilerplate,
};
use yh_password_hash::{PasswordHashConfig, PasswordType};


pub static CACHED_ACCESS_KEY: OnceCell<Arc<RwLock<Option<[u8; 32]>>>> = OnceCell::new();
pub static CACHED_REFRESH_KEY: OnceCell<Arc<RwLock<Option<[u8; 32]>>>> = OnceCell::new();

pub async fn get_access_key() -> Option<[u8; 32]> {
    if let Some(lock) = CACHED_ACCESS_KEY.get() {
        *lock.read().await
    } else {
        None
    }
}
pub async fn get_refresh_key() -> Option<[u8; 32]> {
    if let Some(lock) = CACHED_REFRESH_KEY.get() {
        *lock.read().await
    } else {
        None
    }
}

#[derive(Debug, Serialize, Deserialize, Default, PartialEq, ToSchema, ConfigDoc)]
pub struct UserManagerConfig {
    #[config(
        desc_zh = "用户注册默认角色ID，超级管理员=0，普通用户=100，自定义角色请查看yh_roles表",
        desc_en = "Default role ID for user registration, superadmin=0, normal user=100, check yh_roles table for custom roles",
        example = "100"
    )]
    pub default_role_id: Option<i16>,
    #[config(
        desc_zh = "每用户允许同时登录的最大设备数，超出后旧设备将被强制下线",
        desc_en = "Maximum number of devices allowed to login simultaneously per user, old devices will be forced offline when exceeded",
        example = "5"
    )]
    pub max_devices: Option<u64>,
    #[config(
        desc_zh = "用户黑名单缓存存活时间（秒），缓存过期后从数据库重新加载",
        desc_en = "User blacklist cache survival time (seconds), reloads from database after cache expires",
        example = "86400"
    )]
    pub blacklist_cache_ttl: Option<u64>,
    #[config(
        desc_zh = "JWT令牌HTTP头名称，默认Authorization建议长度5-50字符，自定义时需前后端同步",
        desc_en = "JWT token HTTP header name, default Authorization, suggested length 5-50 characters, requires frontend-backend sync when customized",
        example = "Authorization"
    )]
    #[schema(value_type = String)]
    pub jwt_header: Option<Arc<str>>,
    #[config(
        desc_zh = "JWT令牌前缀，默认Bearer，建议长度3-50字符与jwt_header配合使用，格式：Bearer <token>",
        desc_en = "JWT token prefix, default Bearer, suggested length 3-50 characters, used with jwt_header, format: Bearer <token>",
        example = "Bearer"
    )]
    #[schema(value_type = String)]
    pub token_prefix: Option<Arc<str>>,
    #[config(
        desc_zh = "Access Token签名密钥，用于JWT令牌签名和验证",
        desc_en = "Access Token signing key for JWT token signing and verification",
        example = "CHANGE_ME_TO_A_SECURE_STRING_32_BYTES"
    )]
    #[schema(value_type = String)]
    pub access_token_secret: Option<Arc<str>>,
    #[config(
        desc_zh = "Refresh Token签名密钥，用于JWT令牌签名和验证",
        desc_en = "Refresh Token signing key for JWT token signing and verification",
        example = "CHANGE_ME_TO_A_SECURE_STRING_32_BYTES"
    )]
    #[schema(value_type = String)]
    pub refresh_token_secret: Option<Arc<str>>,
    #[config(
        desc_zh = "JWT访问令牌有效期（秒），建议范围：600(10分钟)-2592000(30天)，默认3600，需平衡安全性和用户体验",
        desc_en = "JWT access token validity period (seconds), suggested range: 600(10 mins)-2592000(30 days), default 3600, balance between security and user experience",
        example = "3600"
    )]
    pub access_token_expires_in: Option<u64>,
    #[config(
        desc_zh = "Refresh Token有效期（秒），建议范围：604800(7天)-2592000(30天)，默认604800，应长于访问令牌",
        desc_en = "Refresh Token validity period (seconds), suggested range: 604800(7 days)-2592000(30 days), default 604800, longer than access token",
        example = "604800"
    )]
    pub refresh_token_expires_in: Option<u64>,
    #[config(
        desc_zh = "是否允许新用户自行注册账号",
        desc_en = "Whether to allow new users to register accounts by themselves",
        example = "true"
    )]
    pub enable_registration: Option<bool>,
    #[config(
        desc_zh = "是否允许通过用户名加密码方式注册账号",
        desc_en = "Whether to allow account registration with username and password",
        example = "true"
    )]
    pub enable_username_registration: Option<bool>,
    #[config(
        desc_zh = "是否允许通过邮箱、密码与验证码方式注册账号",
        desc_en = "Whether to allow account registration with email, password, and verification code",
        example = "false"
    )]
    pub enable_email_registration: Option<bool>,
    #[config(
        desc_zh = "是否允许通过手机号、密码与验证码方式注册账号",
        desc_en = "Whether to allow account registration with phone number, password, and verification code",
        example = "false"
    )]
    pub enable_phone_registration: Option<bool>,
    #[config(
        desc_zh = "是否启用手机号+验证码登录/注册方式",
        desc_en = "Whether to enable mobile number + verification code login/registration method",
        example = "false"
    )]
    pub enable_mobile_auth: Option<bool>,
    #[config(
        desc_zh = "是否启用邮箱+验证码登录/注册方式",
        desc_en = "Whether to enable email + verification code login/registration method",
        example = "false"
    )]
    pub enable_email_auth: Option<bool>,
    #[config(
        desc_zh = "默认密码哈希算法：1=PBKDF2-SHA256，2=Bcrypt，3=Argon2id",
        desc_en = "Default password hash algorithm: 1=PBKDF2-SHA256, 2=Bcrypt, 3=Argon2id",
        example = "2"
    )]
    pub passwd_type: Option<u8>,
    #[config(
        desc_zh = "登录成功后是否自动把旧密码哈希升级到当前默认算法与参数",
        desc_en = "Whether to silently upgrade password hashes to the current default algorithm and parameters after successful login",
        example = "true"
    )]
    pub passwd_auto_upgrade: Option<bool>,
    #[config(
        desc_zh = "Argon2id 内存成本（KiB）",
        desc_en = "Argon2id memory cost in KiB",
        example = "32768"
    )]
    #[serde(alias = "passwd_Argon2_mem")]
    pub passwd_argon2_mem: Option<u32>,
    #[config(
        desc_zh = "Argon2id 时间成本",
        desc_en = "Argon2id time cost",
        example = "3"
    )]
    #[serde(alias = "passwd_Argon2_t")]
    pub passwd_argon2_t: Option<u32>,
    #[config(
        desc_zh = "Argon2id 并行度",
        desc_en = "Argon2id parallelism",
        example = "1"
    )]
    #[serde(alias = "passwd_Argon2_p")]
    pub passwd_argon2_p: Option<u32>,
    #[config(
        desc_zh = "Bcrypt cost 参数",
        desc_en = "Bcrypt cost parameter",
        example = "10"
    )]
    pub passwd_bcrypt_cost: Option<u32>,
    #[config(
        desc_zh = "PBKDF2-SHA256 迭代次数",
        desc_en = "PBKDF2-SHA256 iterations",
        example = "310000"
    )]
    pub passwd_sha256_iterations: Option<u32>,
}

impl UserManagerConfig {
    pub fn validate(&self, section: &str, errors: &mut Vec<String>) {
        let s = section;
        if self.default_role_id.is_none() {
            errors.push(format!("[{}] default_role_id is required", s));
        }
        yh_config_infra::config_collect_gt_zero!(self.max_devices, s, "max_devices", errors);
        yh_config_infra::config_collect_gt_zero!(
            self.blacklist_cache_ttl,
            s,
            "blacklist_cache_ttl",
            errors
        );
        yh_config_infra::config_collect_not_empty!(self.jwt_header, s, "jwt_header", errors);
        yh_config_infra::config_collect_not_empty!(self.token_prefix, s, "token_prefix", errors);
        yh_config_infra::config_collect_gt_zero!(
            self.access_token_expires_in,
            s,
            "access_token_expires_in",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.refresh_token_expires_in,
            s,
            "refresh_token_expires_in",
            errors
        );
        yh_config_infra::config_collect_bool!(
            self.enable_registration,
            s,
            "enable_registration",
            errors
        );
        yh_config_infra::config_collect_bool!(
            self.enable_username_registration,
            s,
            "enable_username_registration",
            errors
        );
        yh_config_infra::config_collect_bool!(
            self.enable_email_registration,
            s,
            "enable_email_registration",
            errors
        );
        yh_config_infra::config_collect_bool!(
            self.enable_phone_registration,
            s,
            "enable_phone_registration",
            errors
        );
        yh_config_infra::config_collect_bool!(
            self.enable_mobile_auth,
            s,
            "enable_mobile_auth",
            errors
        );
        yh_config_infra::config_collect_bool!(
            self.enable_email_auth,
            s,
            "enable_email_auth",
            errors
        );
        match self.passwd_type {
            Some(1..=3) => {}
            Some(value) => errors.push(format!(
                "[{}] passwd_type must be one of 1, 2, 3, got {}",
                s, value
            )),
            None => errors.push(format!("[{}] passwd_type is required", s)),
        }
        yh_config_infra::config_collect_bool!(
            self.passwd_auto_upgrade,
            s,
            "passwd_auto_upgrade",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.passwd_argon2_mem,
            s,
            "passwd_argon2_mem",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.passwd_argon2_t,
            s,
            "passwd_argon2_t",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.passwd_argon2_p,
            s,
            "passwd_argon2_p",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.passwd_bcrypt_cost,
            s,
            "passwd_bcrypt_cost",
            errors
        );
        yh_config_infra::config_collect_gt_zero!(
            self.passwd_sha256_iterations,
            s,
            "passwd_sha256_iterations",
            errors
        );
        if let (Some(_), Some(_), Some(_), Some(_), Some(_), Some(_), Some(_)) = (
            self.passwd_type,
            self.passwd_auto_upgrade,
            self.passwd_argon2_mem,
            self.passwd_argon2_t,
            self.passwd_argon2_p,
            self.passwd_bcrypt_cost,
            self.passwd_sha256_iterations,
        ) && let Err(error) = self
            .password_hash_config()
            .and_then(|config| config.validate().map_err(|inner| inner.to_string()))
        {
            errors.push(format!("[{}] {}", s, error));
        }
        yh_config_infra::config_collect_secret_key!(
            self.access_token_secret,
            s,
            "access_token_secret",
            32,
            errors
        );
        yh_config_infra::config_collect_secret_key!(
            self.refresh_token_secret,
            s,
            "refresh_token_secret",
            32,
            errors
        );
    }

    pub fn get_default_role_id(&self) -> i16 {
        *yh_config_infra::config_require!(self.default_role_id, "user_center", "default_role_id")
    }

    pub fn get_max_devices(&self) -> u64 {
        *yh_config_infra::config_require!(self.max_devices, "user_center", "max_devices")
    }

    pub fn get_jwt_header(&self) -> Arc<str> {
        Arc::clone(yh_config_infra::config_require!(
            self.jwt_header,
            "user_center",
            "jwt_header"
        ))
    }

    pub fn get_token_prefix(&self) -> Arc<str> {
        Arc::clone(yh_config_infra::config_require!(
            self.token_prefix,
            "user_center",
            "token_prefix"
        ))
    }

    pub fn get_access_token_expires_in(&self) -> u64 {
        *yh_config_infra::config_require!(
            self.access_token_expires_in,
            "user_center",
            "access_token_expires_in"
        )
    }

    pub fn get_refresh_token_expires_in(&self) -> u64 {
        *yh_config_infra::config_require!(
            self.refresh_token_expires_in,
            "user_center",
            "refresh_token_expires_in"
        )
    }

    pub fn is_enable_registration(&self) -> bool {
        *yh_config_infra::config_require!(
            self.enable_registration,
            "user_center",
            "enable_registration"
        )
    }

    pub fn is_enable_username_registration(&self) -> bool {
        *yh_config_infra::config_require!(
            self.enable_username_registration,
            "user_center",
            "enable_username_registration"
        )
    }

    pub fn is_enable_email_registration(&self) -> bool {
        *yh_config_infra::config_require!(
            self.enable_email_registration,
            "user_center",
            "enable_email_registration"
        )
    }

    pub fn is_enable_phone_registration(&self) -> bool {
        *yh_config_infra::config_require!(
            self.enable_phone_registration,
            "user_center",
            "enable_phone_registration"
        )
    }

    pub fn is_enable_mobile_auth(&self) -> bool {
        *yh_config_infra::config_require!(
            self.enable_mobile_auth,
            "user_center",
            "enable_mobile_auth"
        )
    }

    pub fn is_enable_email_auth(&self) -> bool {
        *yh_config_infra::config_require!(
            self.enable_email_auth,
            "user_center",
            "enable_email_auth"
        )
    }

    pub fn password_hash_config(&self) -> Result<PasswordHashConfig, String> {
        let default_password_type = PasswordType::try_from(i16::from(
            *yh_config_infra::config_require!(self.passwd_type, "user_center", "passwd_type"),
        ))
        .map_err(|error| error.to_string())?;

        Ok(PasswordHashConfig {
            default_password_type,
            auto_upgrade: *yh_config_infra::config_require!(
                self.passwd_auto_upgrade,
                "user_center",
                "passwd_auto_upgrade"
            ),
            argon2_mem_kib: *yh_config_infra::config_require!(
                self.passwd_argon2_mem,
                "user_center",
                "passwd_argon2_mem"
            ),
            argon2_time_cost: *yh_config_infra::config_require!(
                self.passwd_argon2_t,
                "user_center",
                "passwd_argon2_t"
            ),
            argon2_parallelism: *yh_config_infra::config_require!(
                self.passwd_argon2_p,
                "user_center",
                "passwd_argon2_p"
            ),
            bcrypt_cost: *yh_config_infra::config_require!(
                self.passwd_bcrypt_cost,
                "user_center",
                "passwd_bcrypt_cost"
            ),
            pbkdf2_iterations: *yh_config_infra::config_require!(
                self.passwd_sha256_iterations,
                "user_center",
                "passwd_sha256_iterations"
            ),
        })
    }
}

#[derive(Debug, Serialize, Deserialize, Default, PartialEq, ConfigDoc)]
pub struct UserManagerAppConfig {
    #[config(
        desc_zh = "用户中心与认证配置",
        desc_en = "User center and authentication configuration"
    )]
    pub user_center: UserManagerConfig,
}

impl ConfigApp for UserManagerAppConfig {
    fn get_section_name() -> &'static str {
        "user_center"
    }
}

impl UserManagerAppConfig {
    pub fn validate(&self, errors: &mut Vec<String>) {
        self.user_center.validate(Self::get_section_name(), errors);
    }
}

pub struct UserManagerConfigManager {
    pub inner: BaseConfigManager<UserManagerAppConfig>,
}

impl UserManagerConfigManager {
    pub async fn new(config_path: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let inner = BaseConfigManager::new(config_path).await?;
        Ok(UserManagerConfigManager { inner })
    }
    pub fn get_config_arc(&self) -> Arc<RwLock<Arc<UserManagerAppConfig>>> {
        self.inner.get_config_arc()
    }
    pub async fn validate(&self) -> Result<(), String> {
        self.inner
            .with_config(|config| {
                let mut errors = Vec::new();
                config.validate(&mut errors);
                if errors.is_empty() {
                    Ok(())
                } else {
                    Err(errors.join(", "))
                }
            })
            .await
    }
    pub async fn normalize_secrets(&self) -> Result<(), Box<dyn std::error::Error>> {
        let lock = self.inner.get_config_arc();
        let mut guard = lock.write().await;

        let mut next_config_inner = UserManagerConfig {
            default_role_id: guard.user_center.default_role_id,
            max_devices: guard.user_center.max_devices,
            blacklist_cache_ttl: guard.user_center.blacklist_cache_ttl,
            jwt_header: guard.user_center.jwt_header.as_ref().map(Arc::clone),
            token_prefix: guard.user_center.token_prefix.as_ref().map(Arc::clone),
            access_token_secret: guard
                .user_center
                .access_token_secret
                .as_ref()
                .map(Arc::clone),
            refresh_token_secret: guard
                .user_center
                .refresh_token_secret
                .as_ref()
                .map(Arc::clone),
            access_token_expires_in: guard.user_center.access_token_expires_in,
            refresh_token_expires_in: guard.user_center.refresh_token_expires_in,
            enable_registration: guard.user_center.enable_registration,
            enable_username_registration: guard.user_center.enable_username_registration,
            enable_email_registration: guard.user_center.enable_email_registration,
            enable_phone_registration: guard.user_center.enable_phone_registration,
            enable_mobile_auth: guard.user_center.enable_mobile_auth,
            enable_email_auth: guard.user_center.enable_email_auth,
            passwd_type: guard.user_center.passwd_type,
            passwd_auto_upgrade: guard.user_center.passwd_auto_upgrade,
            passwd_argon2_mem: guard.user_center.passwd_argon2_mem,
            passwd_argon2_t: guard.user_center.passwd_argon2_t,
            passwd_argon2_p: guard.user_center.passwd_argon2_p,
            passwd_bcrypt_cost: guard.user_center.passwd_bcrypt_cost,
            passwd_sha256_iterations: guard.user_center.passwd_sha256_iterations,
        };

        if let Some(s) = &next_config_inner.access_token_secret
            && &**s != "<REDACTED>"
        {
            let key = yh_config_infra::utils::normalize_and_hash_secret(
                &mut next_config_inner.access_token_secret,
            )?;
            let lock = CACHED_ACCESS_KEY.get_or_init(|| Arc::new(RwLock::new(None)));
            *lock.write().await = Some(key);
        }
        if let Some(s) = &next_config_inner.refresh_token_secret
            && &**s != "<REDACTED>"
        {
            let key = yh_config_infra::utils::normalize_and_hash_secret(
                &mut next_config_inner.refresh_token_secret,
            )?;
            let lock = CACHED_REFRESH_KEY.get_or_init(|| Arc::new(RwLock::new(None)));
            *lock.write().await = Some(key);
        }

        *guard = Arc::new(UserManagerAppConfig {
            user_center: next_config_inner,
        });
        Ok(())
    }
}

pub static USER_MANAGER_CONFIG_MANAGER: OnceCell<Arc<UserManagerConfigManager>> = OnceCell::new();

pub async fn init_user_center_config(config_path: &str) -> Result<(), Box<dyn std::error::Error>> {
    if USER_MANAGER_CONFIG_MANAGER.get().is_some() {
        return Ok(());
    }
    let manager = UserManagerConfigManager::new(config_path).await?;
    manager.normalize_secrets().await?;
    let _ = USER_MANAGER_CONFIG_MANAGER.set(Arc::new(manager));
    Ok(())
}

pub fn get_user_center_config_manager() -> Option<Arc<UserManagerConfigManager>> {
    USER_MANAGER_CONFIG_MANAGER.get().map(Arc::clone)
}

pub fn get_user_center_config() -> Option<Arc<RwLock<Arc<UserManagerAppConfig>>>> {
    USER_MANAGER_CONFIG_MANAGER
        .get()
        .map(|m| m.get_config_arc())
}
