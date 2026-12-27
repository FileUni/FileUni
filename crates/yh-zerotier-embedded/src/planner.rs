use crate::config::ZeroTierEmbeddedConfig;
use crate::inventory::ProtocolInventory;
use crate::state::{ZeroTierExposurePlanItem, ZeroTierProtocolKind, ZeroTierSupportMatrixItem};

pub fn build_support_matrix() -> Vec<ZeroTierSupportMatrixItem> {
    vec![
        ZeroTierSupportMatrixItem {
            protocol: ZeroTierProtocolKind::Web,
            supported: true,
            reason: None,
        },
        ZeroTierSupportMatrixItem {
            protocol: ZeroTierProtocolKind::Api,
            supported: true,
            reason: None,
        },
        ZeroTierSupportMatrixItem {
            protocol: ZeroTierProtocolKind::WebDav,
            supported: true,
            reason: None,
        },
        ZeroTierSupportMatrixItem {
            protocol: ZeroTierProtocolKind::S3,
            supported: true,
            reason: None,
        },
        ZeroTierSupportMatrixItem {
            protocol: ZeroTierProtocolKind::Sftp,
            supported: true,
            reason: None,
        },
        ZeroTierSupportMatrixItem {
            protocol: ZeroTierProtocolKind::Ftp,
            supported: true,
            reason: None,
        },
    ]
}

pub fn build_plan(
    _config: &ZeroTierEmbeddedConfig,
    inventory: &ProtocolInventory,
) -> Vec<ZeroTierExposurePlanItem> {
    let support = build_support_matrix();
    inventory
        .items
        .iter()
        .map(|item| {
            let support_item = support
                .iter()
                .find(|candidate| candidate.protocol == item.protocol);
            let supported = support_item.map(|value| value.supported).unwrap_or(false);
            let enabled = supported && item.enabled;
            let reason = if !supported {
                support_item.and_then(|value| value.reason.clone())
            } else if !item.enabled {
                Some("Target service is disabled in current backend configuration".to_string())
            } else {
                None
            };
            ZeroTierExposurePlanItem {
                protocol: item.protocol,
                enabled,
                supported,
                target_host: item.host.clone(),
                target_port: item.port,
                path_hint: item.path_hint.clone(),
                reason,
            }
        })
        .collect()
}
