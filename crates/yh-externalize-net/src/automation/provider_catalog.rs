use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ProviderFieldType {
    Text,
    Password,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ProviderField {
    pub key: String,
    pub label: String,
    pub required: bool,
    pub field_type: ProviderFieldType,
    pub placeholder: Option<String>,
    pub helper: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ProviderVendorType {
    Domain,
    DdnsOnly,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ProviderProfile {
    pub key: String,
    pub name: String,
    pub vendor_type: ProviderVendorType,
    pub supports_acme_dns01: bool,
    pub supports_ddns: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub credential_fields: Option<Vec<ProviderField>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub config_fields: Option<Vec<ProviderField>>,
}

fn f(
    key: &str,
    label: &str,
    required: bool,
    field_type: ProviderFieldType,
    placeholder: Option<&str>,
    helper: Option<&str>,
) -> ProviderField {
    ProviderField {
        key: key.to_string(),
        label: label.to_string(),
        required,
        field_type,
        placeholder: placeholder.map(|v| v.to_string()),
        helper: helper.map(|v| v.to_string()),
    }
}

pub fn builtin_provider_profiles() -> Vec<ProviderProfile> {
    vec![
        ProviderProfile {
            key: "cloudflare".to_string(),
            name: "Cloudflare".to_string(),
            vendor_type: ProviderVendorType::Domain,
            supports_acme_dns01: true,
            supports_ddns: true,
            credential_fields: Some(vec![f(
                "api_token",
                "API Token",
                true,
                ProviderFieldType::Password,
                Some("Cloudflare API Token"),
                Some("One token with Zone:Read and DNS:Edit is enough."),
            )]),
            config_fields: None,
        },
        ProviderProfile {
            key: "aliyun".to_string(),
            name: "Aliyun DNS (beta)".to_string(),
            vendor_type: ProviderVendorType::Domain,
            supports_acme_dns01: true,
            supports_ddns: true,
            credential_fields: Some(vec![
                f(
                    "access_key_id",
                    "AccessKey ID",
                    true,
                    ProviderFieldType::Text,
                    None,
                    None,
                ),
                f(
                    "access_key_secret",
                    "AccessKey Secret",
                    true,
                    ProviderFieldType::Password,
                    None,
                    None,
                ),
            ]),
            config_fields: None,
        },
        ProviderProfile {
            key: "dnspod".to_string(),
            name: "DNSPod (beta)".to_string(),
            vendor_type: ProviderVendorType::Domain,
            supports_acme_dns01: true,
            supports_ddns: true,
            credential_fields: Some(vec![f(
                "api_key",
                "Login Token",
                true,
                ProviderFieldType::Password,
                Some("id,key"),
                Some("Supports DNSPOD_API_KEY or legacy token_id + token_key aliases."),
            )]),
            config_fields: Some(vec![f(
                "record_line",
                "Record Line",
                false,
                ProviderFieldType::Text,
                Some("默认"),
                Some("Optional. Defaults to the provider default record line."),
            )]),
        },
        ProviderProfile {
            key: "tencentcloud".to_string(),
            name: "TencentCloud DNS (beta)".to_string(),
            vendor_type: ProviderVendorType::Domain,
            supports_acme_dns01: true,
            supports_ddns: true,
            credential_fields: Some(vec![
                f(
                    "secret_id",
                    "SecretId",
                    true,
                    ProviderFieldType::Text,
                    None,
                    None,
                ),
                f(
                    "secret_key",
                    "SecretKey",
                    true,
                    ProviderFieldType::Password,
                    None,
                    None,
                ),
            ]),
            config_fields: None,
        },
        ProviderProfile {
            key: "aws".to_string(),
            name: "AWS Route53 (beta)".to_string(),
            vendor_type: ProviderVendorType::Domain,
            supports_acme_dns01: true,
            supports_ddns: true,
            credential_fields: Some(vec![
                f(
                    "access_key_id",
                    "AccessKey ID",
                    true,
                    ProviderFieldType::Text,
                    None,
                    None,
                ),
                f(
                    "secret_access_key",
                    "Secret Access Key",
                    true,
                    ProviderFieldType::Password,
                    None,
                    None,
                ),
                f(
                    "session_token",
                    "Session Token",
                    false,
                    ProviderFieldType::Password,
                    Some("Optional"),
                    Some("Required for temporary credentials."),
                ),
            ]),
            config_fields: Some(vec![
                f(
                    "hosted_zone_id",
                    "Hosted Zone ID",
                    false,
                    ProviderFieldType::Text,
                    Some("Z1234567890"),
                    Some("Optional. Auto resolved by domain when omitted."),
                ),
                f(
                    "private_zone",
                    "Private Zone",
                    false,
                    ProviderFieldType::Text,
                    Some("true / false"),
                    Some("Optional. Set true to prefer private hosted zones during auto resolve."),
                ),
            ]),
        },
        ProviderProfile {
            key: "azure".to_string(),
            name: "Azure DNS (beta)".to_string(),
            vendor_type: ProviderVendorType::Domain,
            supports_acme_dns01: true,
            supports_ddns: true,
            credential_fields: Some(vec![
                f(
                    "subscription_id",
                    "Subscription ID",
                    true,
                    ProviderFieldType::Text,
                    None,
                    None,
                ),
                f(
                    "access_token",
                    "Access Token",
                    false,
                    ProviderFieldType::Password,
                    Some("Token mode"),
                    Some(
                        "Recommended for direct bearer token mode. Otherwise use tenant_id + client_id + client_secret.",
                    ),
                ),
                f(
                    "auth_method",
                    "Auth Method",
                    false,
                    ProviderFieldType::Text,
                    Some("access_token / service_principal / oidc"),
                    Some("Optional. Limits Azure auth flow to one supported mode."),
                ),
                f(
                    "tenant_id",
                    "Tenant ID",
                    false,
                    ProviderFieldType::Text,
                    Some("SP mode"),
                    Some("Required for service principal and OIDC auth modes."),
                ),
                f(
                    "client_id",
                    "Client ID",
                    false,
                    ProviderFieldType::Text,
                    Some("SP mode"),
                    Some("Required for service principal and OIDC auth modes."),
                ),
                f(
                    "client_secret",
                    "Client Secret",
                    false,
                    ProviderFieldType::Password,
                    Some("SP mode"),
                    Some("Only used by service principal mode."),
                ),
                f(
                    "oidc_token",
                    "OIDC Token",
                    false,
                    ProviderFieldType::Password,
                    Some("OIDC mode"),
                    Some("Use a workload identity token directly for Azure token exchange."),
                ),
                f(
                    "oidc_token_file_path",
                    "OIDC Token File",
                    false,
                    ProviderFieldType::Text,
                    Some("OIDC mode"),
                    Some("Optional alternative to inline oidc_token."),
                ),
                f(
                    "oidc_request_url",
                    "OIDC Request URL",
                    false,
                    ProviderFieldType::Text,
                    Some("OIDC mode"),
                    Some("Optional GitHub/Azure pipeline OIDC request URL."),
                ),
                f(
                    "oidc_request_token",
                    "OIDC Request Token",
                    false,
                    ProviderFieldType::Password,
                    Some("OIDC mode"),
                    Some("Bearer token used when fetching an OIDC token from oidc_request_url."),
                ),
                f(
                    "resource_group",
                    "Resource Group",
                    false,
                    ProviderFieldType::Text,
                    Some("Optional"),
                    Some("Optional. If omitted, FileUni resolves it by querying zones."),
                ),
                f(
                    "zone_name",
                    "Zone Name",
                    false,
                    ProviderFieldType::Text,
                    Some("Optional"),
                    Some(
                        "Optional. Use when the managed DNS zone differs from the requested record zone.",
                    ),
                ),
            ]),
            config_fields: None,
        },
        ProviderProfile {
            key: "google".to_string(),
            name: "Google Cloud DNS (beta)".to_string(),
            vendor_type: ProviderVendorType::Domain,
            supports_acme_dns01: true,
            supports_ddns: true,
            credential_fields: Some(vec![f(
                "access_token",
                "Access Token",
                true,
                ProviderFieldType::Password,
                None,
                None,
            )]),
            config_fields: Some(vec![
                f(
                    "project_id",
                    "Project ID",
                    true,
                    ProviderFieldType::Text,
                    None,
                    None,
                ),
                f(
                    "managed_zone",
                    "Managed Zone",
                    true,
                    ProviderFieldType::Text,
                    None,
                    None,
                ),
            ]),
        },
        ProviderProfile {
            key: "huaweicloud".to_string(),
            name: "Huawei Cloud DNS (beta)".to_string(),
            vendor_type: ProviderVendorType::Domain,
            supports_acme_dns01: true,
            supports_ddns: true,
            credential_fields: Some(vec![
                f(
                    "token",
                    "IAM Token",
                    false,
                    ProviderFieldType::Password,
                    Some("Token mode"),
                    Some(
                        "Direct token mode. Alternatively use access_key_id + secret_access_key, or username + password + domain_name.",
                    ),
                ),
                f(
                    "access_key_id",
                    "Access Key ID",
                    false,
                    ProviderFieldType::Text,
                    Some("AK/SK mode"),
                    Some("Recommended for long-lived Huawei Cloud API credentials."),
                ),
                f(
                    "secret_access_key",
                    "Secret Access Key",
                    false,
                    ProviderFieldType::Password,
                    Some("AK/SK mode"),
                    Some("Used together with access_key_id."),
                ),
                f(
                    "username",
                    "Username",
                    false,
                    ProviderFieldType::Text,
                    Some("Password mode"),
                    None,
                ),
                f(
                    "password",
                    "Password",
                    false,
                    ProviderFieldType::Password,
                    Some("Password mode"),
                    None,
                ),
                f(
                    "domain_name",
                    "Domain Name",
                    false,
                    ProviderFieldType::Text,
                    Some("Password mode"),
                    None,
                ),
                f(
                    "zone_id",
                    "Zone ID",
                    false,
                    ProviderFieldType::Text,
                    Some("Optional"),
                    Some("If omitted, will be resolved by querying zones."),
                ),
            ]),
            config_fields: Some(vec![
                f(
                    "iam_endpoint",
                    "IAM Endpoint",
                    false,
                    ProviderFieldType::Text,
                    Some("e.g. https://iam.myhuaweicloud.com"),
                    Some("Optional. Uses the official endpoint when omitted."),
                ),
                f(
                    "dns_endpoint",
                    "DNS Endpoint",
                    false,
                    ProviderFieldType::Text,
                    Some("e.g. https://dns.myhuaweicloud.com"),
                    Some("Optional. Uses the official endpoint when omitted."),
                ),
            ]),
        },
        ProviderProfile {
            key: "volcengine".to_string(),
            name: "Volcengine DNS (beta)".to_string(),
            vendor_type: ProviderVendorType::Domain,
            supports_acme_dns01: true,
            supports_ddns: true,
            credential_fields: Some(vec![
                f(
                    "access_key_id",
                    "AccessKey ID",
                    true,
                    ProviderFieldType::Text,
                    None,
                    None,
                ),
                f(
                    "secret_access_key",
                    "Secret Access Key",
                    true,
                    ProviderFieldType::Password,
                    None,
                    None,
                ),
            ]),
            config_fields: None,
        },
        ProviderProfile {
            key: "godaddy".to_string(),
            name: "GoDaddy (beta)".to_string(),
            vendor_type: ProviderVendorType::Domain,
            supports_acme_dns01: true,
            supports_ddns: true,
            credential_fields: Some(vec![
                f("key", "API Key", true, ProviderFieldType::Text, None, None),
                f(
                    "secret",
                    "API Secret",
                    true,
                    ProviderFieldType::Password,
                    None,
                    None,
                ),
            ]),
            config_fields: None,
        },
        ProviderProfile {
            key: "gandi".to_string(),
            name: "Gandi LiveDNS (beta)".to_string(),
            vendor_type: ProviderVendorType::Domain,
            supports_acme_dns01: true,
            supports_ddns: true,
            credential_fields: Some(vec![
                f(
                    "personal_access_token",
                    "Personal Access Token",
                    false,
                    ProviderFieldType::Password,
                    Some("Recommended"),
                    Some("Recommended. Also accepts GANDIV5 and GANDI_LIVEDNS token aliases."),
                ),
                f(
                    "api_key",
                    "API Key",
                    false,
                    ProviderFieldType::Password,
                    Some("Alternative"),
                    Some("Deprecated fallback. Provide personal_access_token or api_key."),
                ),
            ]),
            config_fields: None,
        },
        ProviderProfile {
            key: "digitalocean".to_string(),
            name: "DigitalOcean (beta)".to_string(),
            vendor_type: ProviderVendorType::Domain,
            supports_acme_dns01: true,
            supports_ddns: true,
            credential_fields: Some(vec![f(
                "api_token",
                "API Token",
                true,
                ProviderFieldType::Password,
                None,
                None,
            )]),
            config_fields: None,
        },
        ProviderProfile {
            key: "vultr".to_string(),
            name: "Vultr (beta)".to_string(),
            vendor_type: ProviderVendorType::Domain,
            supports_acme_dns01: true,
            supports_ddns: true,
            credential_fields: Some(vec![f(
                "api_key",
                "API Key",
                true,
                ProviderFieldType::Password,
                None,
                None,
            )]),
            config_fields: None,
        },
        ProviderProfile {
            key: "linode".to_string(),
            name: "Linode (beta)".to_string(),
            vendor_type: ProviderVendorType::Domain,
            supports_acme_dns01: true,
            supports_ddns: true,
            credential_fields: Some(vec![f(
                "api_token",
                "API Token",
                true,
                ProviderFieldType::Password,
                None,
                None,
            )]),
            config_fields: None,
        },
        ProviderProfile {
            key: "duckdns".to_string(),
            name: "DuckDNS (beta)".to_string(),
            vendor_type: ProviderVendorType::DdnsOnly,
            supports_acme_dns01: false,
            supports_ddns: true,
            credential_fields: Some(vec![
                f(
                    "token",
                    "Token",
                    true,
                    ProviderFieldType::Password,
                    None,
                    None,
                ),
                f(
                    "domain",
                    "Domain",
                    false,
                    ProviderFieldType::Text,
                    Some("Optional"),
                    Some("Optional default domain when fqdn is under duckdns.org."),
                ),
            ]),
            config_fields: None,
        },
        ProviderProfile {
            key: "callback".to_string(),
            name: "Callback/Webhook (beta)".to_string(),
            vendor_type: ProviderVendorType::DdnsOnly,
            supports_acme_dns01: false,
            supports_ddns: true,
            credential_fields: Some(vec![
                f(
                    "url",
                    "Webhook URL",
                    true,
                    ProviderFieldType::Text,
                    None,
                    None,
                ),
                f(
                    "method",
                    "Method",
                    false,
                    ProviderFieldType::Text,
                    Some("POST"),
                    Some("Optional. Defaults to POST. Supports GET or POST."),
                ),
            ]),
            config_fields: None,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_provider_profiles_contains_common_providers() {
        let profiles = builtin_provider_profiles();
        assert!(profiles.iter().any(|p| p.key == "cloudflare"));
        assert!(profiles.iter().any(|p| p.key == "aliyun"));
        assert!(profiles.iter().any(|p| p.key == "aws"));
        assert!(profiles.iter().any(|p| p.key == "volcengine"));
        assert!(profiles.iter().any(|p| p.key == "godaddy"));
        assert!(profiles.iter().any(|p| p.key == "gandi"));
        assert!(profiles.iter().any(|p| p.key == "digitalocean"));
        assert!(profiles.iter().all(|p| !p.name.trim().is_empty()));
        assert!(
            profiles
                .iter()
                .any(|p| p.key == "cloudflare" && p.vendor_type == ProviderVendorType::Domain)
        );
        assert!(
            profiles
                .iter()
                .any(|p| p.key == "duckdns" && p.vendor_type == ProviderVendorType::DdnsOnly)
        );

        let cloudflare = profiles
            .iter()
            .find(|p| p.key == "cloudflare")
            .expect("cloudflare profile should exist");
        assert_eq!(
            cloudflare
                .credential_fields
                .as_ref()
                .map(std::vec::Vec::len),
            Some(1)
        );
        assert_eq!(
            cloudflare
                .credential_fields
                .as_ref()
                .and_then(|fields| fields.first())
                .map(|field| field.key.as_str()),
            Some("api_token")
        );
        assert!(
            cloudflare
                .credential_fields
                .as_ref()
                .and_then(|fields| fields.first())
                .is_some_and(|field| field.required)
        );
        assert!(cloudflare.config_fields.is_none());
    }
}
