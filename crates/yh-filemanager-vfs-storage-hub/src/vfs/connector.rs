use crate::config::VfsConnectorConfig;
use crate::vfs::{VfsError, VfsResult};
use opendal::Operator;
use opendal::layers::{LoggingLayer, RetryLayer};

use std::collections::BTreeMap;


pub async fn build_operator(config: &VfsConnectorConfig) -> VfsResult<Operator> {
    let driver = config.get_driver();
    if !matches!(
        driver,
        "fs" | "memory" | "s3" | "webdav" | "android_saf" | "ios_scoped_fs"
    ) {
        return Err(VfsError::Internal(format!(
            "unsupported storage driver: {driver}"
        )));
    }
    let op = match driver {
        "telegram" => {
            return Err(VfsError::Internal(
                "telegram connector is handled by the telegram storage backend, not OpenDAL"
                    .to_string(),
            ));
        }
        "android_saf" => {
            #[cfg(target_os = "android")]
            {
                let mut builder = crate::vfs::android_saf::AndroidSaf::default();
                if let Some(root) = &config.root {
                    builder = builder.root(root);
                }
                Operator::new(builder)?.finish()
            }
            #[cfg(not(target_os = "android"))]
            {
                return Err(VfsError::Internal(
                    "android_saf connector is supported only on Android".to_string(),
                ));
            }
        }
        "ios_scoped_fs" => {
            #[cfg(target_os = "ios")]
            {
                let mut builder = crate::vfs::ios_scoped_fs::IosScopedFs::default();
                if let Some(root) = &config.root {
                    builder = builder.root(root);
                }
                Operator::new(builder)?.finish()
            }
            #[cfg(not(target_os = "ios"))]
            {
                return Err(VfsError::Internal(
                    "ios_scoped_fs connector is supported only on iOS".to_string(),
                ));
            }
        }
        _ => {
            let mut opts: BTreeMap<String, String> = BTreeMap::new();

            if let Some(options) = &config.options {
                for (k, v) in options {
                    opts.insert(k.to_string(), v.to_string());
                }
            }


            if driver == "s3" {
                if !opts.contains_key("access_key_id")
                    && let Some(value) = opts.get("access_key").cloned()
                {
                    opts.insert("access_key_id".to_string(), value);
                }
                if !opts.contains_key("secret_access_key")
                    && let Some(value) = opts.get("secret_key").cloned()
                {
                    opts.insert("secret_access_key".to_string(), value);
                }

                opts.remove("access_key");
                opts.remove("secret_key");
            }

            if let Some(root) = &config.root {
                opts.insert("root".to_string(), root.as_ref().to_string());
            }

            Operator::via_iter(driver, opts)?
        }
    };


    Ok(op
        .layer(LoggingLayer::default())
        .layer(RetryLayer::default()))
}
