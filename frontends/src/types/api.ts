export interface paths {
    "/api/v1/admin/about/latest-release": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["admin_check_latest_release"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/externalize-net/assets/certs": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["list_cert_assets"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/externalize-net/assets/domains": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["list_domain_assets"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/externalize-net/certs": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["list_certs"];
        put?: never;
        post: operations["create_cert"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/externalize-net/certs/plan": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["plan_certs"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/externalize-net/certs/run-all-check": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["run_certs_check_now"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/externalize-net/certs/{id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put: operations["update_cert"];
        post?: never;
        delete: operations["delete_cert"];
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/externalize-net/certs/{id}/check": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["check_cert_now"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/externalize-net/certs/{id}/download": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["download_cert"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/externalize-net/certs/{id}/export": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["export_cert"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/externalize-net/certs/{id}/logs": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["list_cert_logs"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/externalize-net/certs/{id}/run": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["run_cert_now"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/externalize-net/certs/{id}/test-dns01": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["test_cert_dns01"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/externalize-net/ddns/entries": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["list_ddns_entries"];
        put?: never;
        post: operations["create_ddns_entry"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/externalize-net/ddns/entries/{id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put: operations["update_ddns_entry"];
        post?: never;
        delete: operations["delete_ddns_entry"];
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/externalize-net/ddns/entries/{id}/check": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["check_ddns_entry_now"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/externalize-net/ddns/entries/{id}/inspect": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["inspect_ddns_entry_now"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/externalize-net/ddns/entries/{id}/logs": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["list_ddns_entry_logs"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/externalize-net/ddns/entries/{id}/run": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["run_ddns_entry_now"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/externalize-net/ddns/plan": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["plan_ddns"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/externalize-net/ddns/run-all": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["run_ddns_all_now"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/externalize-net/providers/accounts": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["list_provider_accounts"];
        put?: never;
        post: operations["create_provider_account"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/externalize-net/providers/accounts/{id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put: operations["update_provider_account"];
        post?: never;
        delete: operations["delete_provider_account"];
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/externalize-net/providers/accounts/{id}/test-auth": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["test_provider_auth"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/externalize-net/providers/accounts/{id}/test-dns": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["test_provider_dns"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/externalize-net/providers/profiles": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["list_provider_profiles"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/externalize-net/reload": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["reload_runtime"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/externalize-net/sites": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["list_sites"];
        put?: never;
        post: operations["create_site"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/externalize-net/sites/{id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put: operations["update_site"];
        post?: never;
        delete: operations["delete_site"];
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/externalize-net/test-upstream": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["test_upstream"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/externalize-net/zerossl/accounts": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["list_zerossl_accounts"];
        put?: never;
        post: operations["create_zerossl_account"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/externalize-net/zerossl/accounts/{id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put: operations["update_zerossl_account"];
        post?: never;
        delete: operations["delete_zerossl_account"];
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/journal/logs": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };

        get: operations["admin_list_logs"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/notifications": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;

        post: operations["admin_send_notification"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/plugins/audit": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["list_audit_logs"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/plugins/market/catalog": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["get_market_catalog"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/plugins/market/install": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["install_from_market_url"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/plugins/registry": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["list_registry"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/plugins/registry/{plugin_id}/versions": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["list_versions"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/plugins/runtimes": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["list_active_runtimes"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/plugins/status": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["get_status"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/plugins/{plugin_id}/config": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["get_plugin_config"];
        put?: never;
        post: operations["update_plugin_config"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/plugins/{plugin_id}/nav-items": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["list_plugin_nav_items"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/plugins/{plugin_id}/permissions": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["list_permission_grants"];
        put?: never;
        post: operations["update_permission_grants"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/plugins/{plugin_id}/runtime": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["get_plugin_runtime_handle"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/plugins/{plugin_id}/start": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["start_plugin_runtime"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/plugins/{plugin_id}/stop": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["stop_plugin_runtime"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/plugins/{plugin_id}/tasks": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["list_plugin_tasks"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/plugins/{plugin_id}/uninstall": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["uninstall_plugin"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/system/backup/export": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["export_backup"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/system/backup/import": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["import_backup"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/system/backup/run-local": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["run_local_backup"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/system/config": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["get_all_configs"];
        put: operations["update_config"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/system/config/check-db": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["check_db_connection_handler"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/system/config/check-kv": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["check_kv_connection_handler"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/system/config/external-tools/diagnose": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["diagnose_external_tools_handler"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/system/config/external-tools/probe": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["probe_external_tool_handler"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/system/config/media-backend/probe": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["probe_media_backend_handler"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/system/config/notes": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["get_config_notes"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/system/config/raw": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["get_config_raw"];
        put: operations["update_config_raw"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/system/config/save": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["config_save"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/system/config/test": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["config_test"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/system/tasks/cancel/{id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;

        post: operations["admin_cancel_task"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/system/tasks/query": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;

        post: operations["admin_query_tasks"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/system/tasks/scheduled": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };

        get: operations["admin_get_scheduled_jobs"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/zerotier-embedded/disconnect": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["disconnect_handler"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/zerotier-embedded/join": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["join_handler"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/zerotier-embedded/keypair/generate": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["generate_keypair_handler"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/zerotier-embedded/plan-preview": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["get_plan_preview_handler"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/zerotier-embedded/reconnect": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["reconnect_handler"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/zerotier-embedded/status": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["get_status_handler"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/admin/zerotier-embedded/support-matrix": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["get_support_matrix_handler"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/cache": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };

        get: operations["cache_status"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/client-id": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };

        get: operations["get_client_id"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/admin/file-manager/performance/vfs-snapshot": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["get_vfs_performance_snapshot"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/admin/file-manager/task/{id}/continue": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;


        post: operations["continue_batch_operation"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/admin/file-manager/wal/export": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["export_wal_records"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/admin/file-manager/wal/issues": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["list_wal_issues"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/admin/file-manager/wal/mark-handled-batch": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["mark_wal_issue_handled_batch"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/admin/file-manager/wal/replay-batch": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["replay_wal_issue_batch"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/admin/file-manager/wal/terminate": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;

        post: operations["terminate_wal"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/admin/file-manager/wal/{id}/diagnostics": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["diagnose_wal_issue"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/admin/file-manager/wal/{id}/mark-handled": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["mark_wal_issue_handled"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/admin/file-manager/wal/{id}/replay": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["replay_wal_issue"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/admin/full-index-sync": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["full_index_recalibration"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/admin/index-rebuild/{user_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["admin_rebuild_index_for_user"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/admin/index-sync/{user_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["admin_sync_index_for_user"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/admin/maintenance/locked-users": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["get_locked_users"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/admin/maintenance/status": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["get_maintenance_status"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/admin/mounts": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["admin_list_remote_mounts"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/admin/mounts/{user_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["admin_create_mount"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/admin/mounts/{user_id}/{mount_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put: operations["admin_update_mount"];
        post?: never;
        delete: operations["admin_delete_mount"];
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/admin/mounts/{user_id}/{mount_id}/sync": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["admin_sync_mount"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/admin/quota/recalibrate": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["recalibrate_all_quotas"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/admin/recalibrate/{user_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["recalibrate_storage_usage"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/admin/storage-stats": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["get_storage_stats"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/admin/thumbnail/clear-all": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;

        post: operations["clear_thumbnail_cache_all_users"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/admin/user-dirs": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["get_all_user_dirs"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/admin/user-settings/{user_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["admin_get_user_file_settings"];
        put: operations["admin_update_user_file_settings"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/archive/list": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };

        get: operations["list_archive"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/batch-compress": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["batch_compress"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/batch-compress-all": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["batch_compress_all"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/batch-copy": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["batch_copy"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/batch-decompress": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["batch_decompress"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/batch-delete": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["batch_delete"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/batch-delete-permanent": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["delete_files_permanent_direct"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/batch-move": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["batch_move"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/compress": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["compress_file"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/compress-download": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["compress_download"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/content": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put: operations["update_file_content"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/copy": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["copy_file"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/create": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["create_file"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/create-dir": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["create_directory"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/decompress": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["decompress_file"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/delete": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post?: never;
        delete: operations["delete_file"];
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/delete-permanent": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["delete_file_permanent_direct"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/extract-archive-file": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };

        get: operations["download_archive_item"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/favorites/clear-all": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["clear_favorites"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/favorites/clear-invalid": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["clear_invalid_favorites"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/favorites/list": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["list_favorites"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/favorites/set-color": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["set_favorite_color"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/get-content": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["get_content"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/get-file-download-token": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["get_file_download_token"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/integration/apps": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };


        get: operations["get_available_apps"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/integration/wopi/host": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };


        get: operations["get_wopi_host"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/integration/wopi/open": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };


        get: operations["wopi_open"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/list": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["list_files"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/mounts": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["list_private_remote_mounts"];
        put?: never;
        post: operations["create_mount"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/mounts/{mount_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put: operations["update_mount"];
        post?: never;
        delete: operations["delete_mount"];
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/mounts/{mount_id}/sync": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["sync_mount"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/move": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["move_file"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/preview/latex": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["preview_latex"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/protected-storage/enable": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["enable_user_protected_storage"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/protected-storage/status": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["get_user_protected_storage_status"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/public/direct/{id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["get_share_direct_root"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/public/direct/{id}/{path}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["get_share_direct"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/public/share/{id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["get_public_share"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/public/share/{id}/content": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["get_share_content"];
        put: operations["update_share_raw_stream"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/public/share/{id}/entry": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post?: never;
        delete: operations["delete_share_entry"];
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/public/share/{id}/list": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["list_share_contents"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/public/share/{id}/upload-raw": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["upload_share_raw_stream"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/recycle-bin/clear-all": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["clear_recycle_bin"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/recycle-bin/delete-permanent": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["delete_recycle_items_permanent"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/recycle-bin/list": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["list_recycle_bin"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/recycle-bin/restore": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["restore_recycle_item"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/rename": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["rename_file"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/s3-keys": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["get_s3_keys"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/s3-keys/regenerate": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["regenerate_s3_keys"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/search": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["search_files"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/shares/clear-all": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["clear_all_shares"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/shares/create": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["create_share"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/shares/my": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["list_my_shares"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/shares/{id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post?: never;
        delete: operations["delete_share"];
        options?: never;
        head?: never;
        patch: operations["update_share"];
        trace?: never;
    };
    "/api/v1/file/ssh-key": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["get_ssh_key"];
        put?: never;
        post: operations["set_ssh_key"];
        delete: operations["delete_ssh_key"];
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/stat": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["get_file_stat"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/storage-stats": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["get_my_storage_stats"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/sync-index": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["manual_sync_index"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/task/{id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };

        get: operations["get_task_status"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/task/{id}/events": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };

        get: operations["watch_task_events"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/task/{id}/export": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };

        get: operations["export_batch_report"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/task/{id}/statistics": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };

        get: operations["get_batch_statistics"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/thumbnail": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };

        get: operations["get_thumbnail"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/thumbnail/clear": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;

        post: operations["clear_thumbnail_cache"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/thumbnail/disable": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;

        post: operations["set_thumbnail_disabled"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/thumbnail/status": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };

        get: operations["get_thumbnail_status"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/upload-raw": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["upload_raw_stream"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/user-settings": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["get_user_file_settings"];
        put: operations["update_user_file_settings"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/video-compress": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["video_compress"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/web-media/hls/{session_id}/{asset}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["get_web_video_hls_asset"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/file/web-playback/video": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["get_web_video_playback_entry"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/notifications": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };

        get: operations["list_notifications"];
        put?: never;
        post?: never;

        delete: operations["delete_notifications"];
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/notifications/read": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;

        post: operations["mark_as_read"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/notifications/read-all": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;

        post: operations["mark_all_as_read"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/notifications/unread-count": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };

        get: operations["get_unread_count"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/ping": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };

        get: operations["ping"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/plugin-host/auth/has-permission": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["check_permission"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/plugin-host/config/ensure": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["ensure_plugin_config_file"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/plugin-host/db/info": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["get_db_info"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/plugin-host/db/migrations/execute": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["execute_migration"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/plugin-host/db/migrations/get": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["get_migration_state"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/plugin-host/db/migrations/list": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["list_migration_states"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/plugin-host/db/migrations/upsert": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["upsert_migration_state"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/plugin-host/db/shared/delete": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post?: never;
        delete: operations["delete_shared_record"];
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/plugin-host/db/shared/get": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["get_shared_record"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/plugin-host/db/shared/list": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["list_shared_records"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/plugin-host/db/shared/upsert": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["upsert_shared_record"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/plugin-host/db/sqlite/ensure": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["ensure_sqlite_database"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/plugin-host/identity": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["get_identity"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/plugin-host/kv/namespace": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["build_kv_namespace"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/plugin-host/kv/set": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["set_kv"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/plugin-host/kv/{key}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["get_kv"];
        put?: never;
        post?: never;
        delete: operations["delete_kv"];
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/plugin-host/nav/list": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["list_nav_items"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/plugin-host/nav/upsert": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["upsert_nav_item"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/plugin-host/tasks/list": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["list_tasks"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/plugin-host/tasks/upsert": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["upsert_task"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/plugin-host/users/{user_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["get_user_by_id"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/plugin-host/vfs/read-text": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["read_vfs_text"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/plugin-host/vfs/write-bytes": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["write_vfs_bytes"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/plugin-host/vfs/write-text": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["write_vfs_text"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/showip": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };

        get: operations["showip"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/system/backend-capabilities-handshake": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["get_capabilities"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/system/os-info": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["get_system_os_info"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/system/version": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["get_public_version"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/users/admin/blacklist": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["admin_list_blacklist"];
        put?: never;
        post: operations["admin_add_blacklist"];
        delete: operations["admin_remove_blacklist"];
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/users/admin/roles": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["admin_list_roles"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/users/admin/roles/{role_id}/permissions": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put: operations["admin_update_role_permissions"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/users/admin/users": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["admin_list_users"];
        put?: never;
        post: operations["admin_create_user"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/users/admin/users/{user_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["admin_get_user"];
        put: operations["admin_update_user"];
        post?: never;
        delete: operations["admin_delete_user"];
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/users/admin/users/{user_id}/permissions": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["admin_get_user_permissions"];
        put: operations["admin_update_user_permissions"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/users/admin/users/{user_id}/reset-password": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["admin_reset_password"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/users/admin/users/{user_id}/reset-totp": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["admin_reset_totp"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/users/admin/users/{user_id}/restore": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["admin_restore_user"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/users/admin/users/{user_id}/role": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put: operations["admin_update_user_role"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/users/auth/me": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["me"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/users/auth/me/entitlements": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["me_entitlements"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/users/auth/security-question": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["update_security_question"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/users/auth/sessions": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["get_sessions"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/users/auth/sessions/batch-delete": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["batch_delete_sessions"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/users/auth/sessions/{session_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post?: never;
        delete: operations["delete_session"];
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/users/auth/{user_id}/change-password": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["change_password"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/users/auth/{user_id}/delete-account": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post?: never;
        delete: operations["delete_account"];
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/users/auth/{user_id}/profile": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put: operations["update_profile"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/users/auth/{user_id}/username": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put: operations["change_username"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/users/me/client-passwords": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["list_client_passwords"];
        put?: never;
        post: operations["create_client_password"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };

    "/api/v1/users/me/client-passwords/{id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post?: never;
        delete: operations["revoke_client_password"];
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };

    "/api/v1/users/me/totp/begin": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["totp_begin"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/users/me/totp/confirm": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["totp_confirm"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/users/me/totp/disable": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["totp_disable"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/users/me/totp/regenerate": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["totp_regenerate"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/users/me/totp/status": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["totp_status"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/users/public/captcha": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["get_captcha"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/users/public/captcha/policy": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["get_captcha_policy"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/users/public/forgot-password": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["forgot_password"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/users/public/forgot-password/options": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["forgot_password_options"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/users/public/forgot-password/reset": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["forgot_password_reset"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/users/public/forgot-password/verify-code": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["verify_captcha_code_forgot"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/users/public/forgot-password/verify-security": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["verify_security_question_forgot"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/users/public/login": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["login"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/users/public/register": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["register"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/users/public/reset-password-by-security": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["reset_password_by_security"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/users/public/send-code": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["send_verification_code"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/users/public/sessions/delete": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["public_delete_session"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/users/public/sessions/delete-all": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["public_delete_all_sessions"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/users/public/sessions/list": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["public_get_sessions"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/users/public/verify-security-question": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["verify_security_question"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/users/public/{user_id}/verify-email": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["verify_email"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/users/public/{user_id}/verify-phone": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["verify_phone"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
}
export type webhooks = Record<string, never>;
export interface components {
    schemas: {
        AcmeRunResult: {
            id: string;
            status: string;
        };
        AddBlacklistRequest: {
            blacklist_type: string;
            expires_at?: string | null;
            guard_type?: string | null;
            reason?: string | null;
            value: string;
        };
        AdminCreateUserRequest: {
            bio?: string | null;
            email?: string | null;
            full_name: string;
            nickname?: string | null;
            other_phones?: string[] | null;
            password: string;
            phone?: string | null;

            role_id: number;
            security_answer?: string | null;
            security_question?: string | null;
            username: string;
        };
        AdminRemoteMountListDto: {
            items: components["schemas"]["AdminRemoteMountRecordDto"][];
        };
        AdminRemoteMountRecordDto: {
            mount: components["schemas"]["RemoteMountDto"];
            policy: components["schemas"]["RemoteMountPolicyDto"];
            user: components["schemas"]["AdminRemoteMountUserDto"];
        };
        AdminRemoteMountUserDto: {

            role_id: number;
            user_id: string;
            username: string;
        };
        AdminResetPasswordRequest: {
            new_password: string;
        };
        AdminResetTotpRequest: {
            totp_code?: string | null;
        };
        AdminSendRequest: {
            content: string;
            extra_data?: unknown;
            level: string;
            msg_type: string;
            recipient_ids?: number[] | null;
            role_ids?: number[] | null;
            title: string;
        };
        AdminUpdateRoleQuery: {

            role_id: number;
        };
        AdminUpdateUserRequest: {
            bio?: string | null;
            email?: string | null;
            full_name?: string | null;
            nickname?: string | null;
            other_phones?: string[] | null;
            phone?: string | null;

            role_id?: number | null;
            status?: string | null;
        };
        AdminUserListQuery: {
            include_deleted?: boolean | null;
            keyword?: string | null;

            page?: number | null;

            page_size?: number | null;

            role_id?: number | null;
            status?: string | null;
        };
        AppInfo: {
            app_type: components["schemas"]["AppType"];

            icon?: string | null;

            id: string;

            name: string;

            protocol?: string | null;

            url_template?: string | null;
        };

        AppType: "internal" | "web" | "local";
        AppsQuery: {

            ext: string;
        };
        ArchiveExtractQuery: {
            archive_path: string;
            file_download_token?: string | null;
            file_path: string;
            password?: string | null;
        };
        ArchiveListQuery: {
            password?: string | null;
            path: string;
        };

        AuthRecommendation: "Allow" | "ChallengeCaptcha" | "DenyBruteForce" | "DenyIpBlocked";
        BackupUpload: {
            _file: number[];
        };

        BaseListQuery: {
            keyword?: string | null;
            order?: string | null;
            page?: string | null;
            page_size?: string | null;
            sort_by?: string | null;
        };
        BatchCompressRequest: {
            delete_source?: boolean | null;
            encrypt_filenames?: boolean | null;
            format?: string | null;

            level?: number | null;
            password?: string | null;
            paths: string[];
        };
        BatchCopyRequest: {
            paths: string[];
            target_path: string;
        };
        BatchDecompressRequest: {
            delete_archive?: boolean | null;
            overwrite?: boolean | null;
            password?: string | null;
            paths: string[];
            target_path?: string | null;
        };
        BatchDeleteRequest: {
            paths: string[];
        };
        BatchDeleteSessionsRequest: {
            session_ids: string[];
        };

        BatchFailedItem: {

            error_message?: string | null;

            file_path: string;
        };
        BatchLogoutSessionsRequest: {
            session_ids: string[];
        };
        BatchMoveRequest: {
            paths: string[];
            target_path: string;
        };

        BatchOperationStatistics: {

            failed: number;

            failed_items: components["schemas"]["BatchFailedItem"][];

            pending: number;

            skipped: number;

            success: number;

            total: number;


            total_size: number;


            total_time_ms: number;
        };
        BlacklistItemResponse: {
            blacklist_type: string;
            created_at: string;
            created_by: string;
            expires_at?: string | null;
            guard_type: string;

            id: number;
            reason?: string | null;
            value: string;
        };
        BlacklistQuery: {
            blacklist_type?: string | null;
            guard_type?: string | null;

            page?: number | null;

            page_size?: number | null;
        };
        BlacklistResponse: {
            items: components["schemas"]["BlacklistItemResponse"][];

            page: number;

            page_size: number;

            total: number;
        };

        BrandingConfig: {


            footer_text: string | null;


            logo_name: string | null;


            logo_url: string | null;
        };

        CaptchaDifficulty: "Easy" | "Medium" | "Hard";
        CaptchaPolicyRequest: {
            risk_target?: string | null;
            risk_target_type?: string | null;
            risk_user_id?: string | null;
            scene: string;
        };
        CaptchaPolicyResponse: {
            deny_request: boolean;
            difficulty: components["schemas"]["CaptchaDifficulty"];
            require_captcha: boolean;
            risk_level: components["schemas"]["RiskLevel"];
        };
        CertPlanItem: {
            action: string;
            auto_renew: boolean;
            ca_provider: string;
            challenge_type: string;

            due_at?: string | null;
            enabled: boolean;

            expires_at?: string | null;
            id: string;
            name: string;
            reason: string;
        };
        CertPlanPayload: {
            force_update?: boolean;
        };
        CertPlanResponse: {
            items: components["schemas"]["CertPlanItem"][];

            need_renew: number;

            skipped: number;

            total: number;
        };
        CertPreflightItem: {
            key: string;
            message: string;
            status: string;
        };
        CertPreflightResult: {
            cert_id: string;
            items: components["schemas"]["CertPreflightItem"][];
            name: string;
            overall_status: string;
        };
        CertRunAllCheckPayload: {
            force_update?: boolean;
        };
        CertTestDns01Result: {
            fqdn: string;
            message: string;
            observed: boolean;
            status: string;
        };
        CertificateAssetItem: {
            domains_json: string;

            expires_at?: string | null;
            id: string;
            name: string;
            status?: string | null;
        };
        CertificatePayload: {
            account_email: string;
            auto_renew: boolean;
            ca_provider: string;
            challenge_type: string;
            dns_config_json: string;
            domains_json: string;
            enabled: boolean;
            export_path?: string | null;
            name: string;
            provider_account_id?: string | null;
        };
        ChangePasswordRequest: {
            new_password: string;
            old_password: string;
        };

        ClientIdInfo: {

            client_id: string;
        };
        ClientPasswordCreatedResponse: {
            created_at: string;
            id: string;
            last_used_at?: string | null;
            name: string;
            password: string;
        };

        ClientPasswordItem: {
            created_at: string;
            id: string;
            last_used_at?: string | null;
            name: string;
        };

        ClientPasswordListResponse: {
            items: components["schemas"]["ClientPasswordItem"][];
        };

        CompressRequest: {
            delete_source?: boolean | null;
            encrypt_filenames?: boolean | null;
            format?: string | null;

            level?: number | null;
            password?: string | null;
            source_path: string;
            target_name?: string | null;
        };
        ConfigNoteEntry: {

            desc_en: string;

            desc_zh: string;

            example: string;
        };
        ConfigNotesResponse: {

            notes: {
                [key: string]: components["schemas"]["ConfigNoteEntry"];
            };
        };
        ConfigOpReq: {

            toml_content: string;
        };
        ConfigRawResponse: {

            config_path: string;

            toml_content: string;
        };

        ConfigSaveResponse: {

            message: string;
        };

        ConfigTestResponse: {

            message: string;
        };
        CopyFileQuery: {
            dest_path: string;
            source_path: string;
        };
        CreateClientPasswordRequest: {
            name: string;
            password: string;
        };

        CreateFileQuery: {
            content?: string | null;
            is_base64?: boolean | null;
            path: string;
        };
        CreateSessionRequest: {
            client_id: string;
            device_name?: string | null;
            user_agent?: string | null;
        };
        DbCheckRequest: {
            connection_string: string;
            db_type: string;
        };
        DdnsCheckResult: {
            desired_ipv4?: string | null;
            desired_ipv6?: string | null;
            dns_error_ipv4?: string | null;
            dns_error_ipv6?: string | null;
            dns_ipv4: string[];
            dns_ipv6: string[];
            dns_mismatch_ipv4: boolean;
            dns_mismatch_ipv6: boolean;
            dns_used_server?: string | null;
            fqdn: string;
            id: string;
            ip_changed_ipv4: boolean;
            ip_changed_ipv6: boolean;
            ipv4_enabled: boolean;
            ipv6_enabled: boolean;
            need_update_ipv4: boolean;
            need_update_ipv6: boolean;
        };
        DdnsEntryInspectResult: {
            detect_error_v4?: string | null;
            detect_error_v6?: string | null;
            detected_ipv4?: string | null;
            detected_ipv6?: string | null;
            dns_error_v4?: string | null;
            dns_error_v6?: string | null;
            dns_ipv4: string[];
            dns_ipv6: string[];
            dns_used_server?: string | null;
            fqdn: string;
            id: string;
            ipv4_enabled: boolean;
            ipv6_enabled: boolean;
            last_error?: string | null;
            last_ipv4?: string | null;
            last_ipv6?: string | null;

            last_run_at?: string | null;
            last_status?: string | null;
            need_update_v4: boolean;
            need_update_v6: boolean;
        };
        DdnsEntryPayload: {
            enabled: boolean;
            force_update: boolean;
            fqdn: string;
            host: string;
            ipv4_enabled: boolean;
            ipv4_source_json: string;
            ipv6_enabled: boolean;
            ipv6_source_json: string;
            name: string;
            provider_account_id: string;
            proxied: boolean;

            ttl: number;
            webhook_json: string;
            zone: string;
        };
        DdnsPlanItem: {
            action: string;
            credential_error?: string | null;
            credential_ok: boolean;
            desired_ipv4?: string | null;
            desired_ipv6?: string | null;
            detect_error_v4?: string | null;
            detect_error_v6?: string | null;
            dns_error_ipv4?: string | null;
            dns_error_ipv6?: string | null;
            dns_ipv4: string[];
            dns_ipv6: string[];
            dns_mismatch_ipv4: boolean;
            dns_mismatch_ipv6: boolean;
            dns_used_server?: string | null;
            enabled: boolean;
            fqdn: string;
            has_credential: boolean;
            id: string;
            ip_changed_ipv4: boolean;
            ip_changed_ipv6: boolean;
            name: string;
            need_update_ipv4: boolean;
            need_update_ipv6: boolean;
            provider_account_id: string;
            provider_enabled: boolean;
            provider_key: string;
            reasons: string[];
        };
        DdnsPlanPayload: {
            ids?: string[] | null;

            limit?: number | null;
        };
        DdnsPlanRequest: {
            ids?: string[] | null;

            limit?: number | null;
        };
        DdnsPlanResponse: {

            failed: number;
            items: components["schemas"]["DdnsPlanItem"][];

            need_update: number;

            skipped: number;

            total: number;
        };
        DdnsRunResult: {
            id: string;
            status: string;
        };
        DecompressRequest: {
            archive_path: string;
            delete_archive?: boolean | null;
            overwrite?: boolean | null;
            password?: string | null;
            target_path?: string | null;
        };
        DeleteAccountRequest: {
            password: string;
        };
        DomainAssetItem: {
            fqdn: string;
            status?: string | null;
        };
        ExternalToolDiagnoseReq: {
            configured_values: {
                [key: string]: string;
            };
        };
        ExternalToolDiagnoseResponse: {
            is_mobile_platform: boolean;
            runtime_os: string;
            supported: boolean;
            tools: components["schemas"]["ExternalToolDiagnosticItem"][];
        };
        ExternalToolDiagnosticItem: {
            available: boolean;
            candidates: string[];
            config_key: string;
            current_value?: string | null;
            current_value_works: boolean;
            display_name: string;
            group: string;
            message: string;
            recommendation: string;
            resolved_path?: string | null;
            status_code: string;
            suggested_value?: string | null;
            suggestion_source: string;
            supported: boolean;
            tool_id: string;
            version_line?: string | null;
            warnings: string[];
        };
        ExternalToolProbeReq: {
            tool_id: string;
            value: string;
        };
        ExternalToolProbeResponse: {
            available: boolean;
            current_value: string;
            display_name: string;
            message: string;
            resolved_path?: string | null;
            tool_id: string;
            version_line?: string | null;
        };
        FavoriteActionRequest: {

            color?: number | null;
            is_dir?: boolean | null;
            name?: string | null;
            path: string;
        };
        FileInfo: {
            delete_behavior?: string;

            favorite_color?: number;
            has_active_direct?: boolean | null;
            has_active_share?: boolean | null;
            is_dir: boolean;
            is_mount_root?: boolean;
            modified: string;
            mount_dir?: string | null;
            mount_driver?: string | null;
            mount_id?: string | null;
            mount_last_error?: string | null;
            mount_last_sync_at?: string | null;
            mount_name?: string | null;
            mount_next_sync_at?: string | null;
            mount_sync_status?: string | null;
            name: string;
            original_path?: string | null;
            path: string;
            preview_kind?: string;

            size: number;
            trashed_at?: string | null;
        };
        FilePathQuery: {
            path: string;
        };
        FileQuery: components["schemas"]["BaseListQuery"] & {
            check_share?: boolean | null;

            color?: number | null;
            path: string;
        };
        FileSearchQuery: {
            keyword: string;
            order?: string | null;
            page?: string | null;
            page_size?: string | null;
            path?: string | null;
            sort_by?: string | null;
        };
        ForgotPasswordOptionsResponse: {
            email?: string | null;
            has_security_question: boolean;
            phone?: string | null;
            security_question?: string | null;
            user_id: string;
            username: string;
        };
        ForgotPasswordRequest: {
            captcha_code?: string | null;
            captcha_token?: string | null;
            username_or_email_or_phone_or_uid: string;
        };
        GraphicCaptcha: {
            captcha_type: string;
            image_base64: string;
            token: string;
            turnstile_site_key?: string | null;
        };

        GuardListType: "Blacklist" | "HighRisk";
        HostDbInfoResponse: {
            access_mode: string;
            connection_available: boolean;
            recommended_table_prefix: string;
        };
        HostIdentityResponse: {

            role_id: number;
            user_id: string;
            username?: string | null;
        };
        HostKvDeleteResponse: {
            deleted: boolean;
            key: string;
        };
        HostKvGetResponse: {
            key: string;
            value?: string | null;
        };
        HostKvNamespaceRequest: {
            key: string;
            plugin_id: string;
        };
        HostKvNamespaceResponse: {
            namespaced_key: string;
        };
        HostKvSetRequest: {
            key: string;

            ttl_secs?: number | null;
            value: string;
        };
        HostMigrationExecuteRequest: {
            description?: string | null;
            migration_key: string;
            plugin_id: string;
            scope: string;
        };
        HostMigrationExecuteResponse: {
            executed_statements: number;
            migration_key: string;
            plugin_id: string;
            scope: string;
            state_json: string;
            status: string;
        };
        HostMigrationStateListQuery: {
            plugin_id: string;
            scope: string;
        };
        HostMigrationStateListResponse: {
            states: components["schemas"]["HostMigrationStateResponse"][];
        };
        HostMigrationStateQuery: {
            migration_key: string;
            plugin_id: string;
            scope: string;
        };
        HostMigrationStateResponse: {
            migration_key: string;
            plugin_id: string;
            scope: string;
            state_json: string;
        };
        HostMigrationStateUpsertRequest: {
            migration_key: string;
            plugin_id: string;
            scope: string;
            state_json: string;
        };
        HostNavItemListQuery: {
            plugin_id?: string | null;
        };
        HostNavItemListResponse: {
            items: components["schemas"]["HostNavItemResponse"][];
        };
        HostNavItemResponse: {
            group_key?: string | null;
            icon: string;
            item_key: string;
            label: string;
            plugin_id: string;
            position?: string | null;
            required_permission?: string | null;
            route: string;

            sort_order: number;
            visibility: string;
        };
        HostNavItemUpsertRequest: {
            group_key?: string | null;
            icon: string;
            item_key: string;
            label: string;
            plugin_id: string;
            position?: string | null;
            required_permission?: string | null;
            route: string;

            sort_order: number;
            visibility: string;
        };
        HostPermissionCheckRequest: {
            permission_key: string;
        };
        HostPermissionCheckResponse: {
            allowed: boolean;
        };
        HostPluginConfigEnsureRequest: {
            file_name: string;
            plugin_id: string;
        };
        HostPluginConfigEnsureResponse: {
            config_dir: string;
            config_file: string;
            plugin_id: string;
        };
        HostSharedRecordDeleteResponse: {
            deleted: boolean;
        };
        HostSharedRecordListQuery: {
            collection: string;
            plugin_id: string;
        };
        HostSharedRecordListResponse: {
            records: components["schemas"]["HostSharedRecordResponse"][];
        };
        HostSharedRecordQuery: {
            collection: string;
            plugin_id: string;
            record_key: string;
        };
        HostSharedRecordResponse: {
            collection: string;
            owner_user_id?: string | null;
            payload_json: string;
            plugin_id: string;
            record_key: string;
        };
        HostSharedRecordUpsertRequest: {
            collection: string;
            payload_json: string;
            plugin_id: string;
            record_key: string;
        };
        HostSqliteEnsureRequest: {
            database_name: string;
            plugin_id: string;
        };
        HostSqliteEnsureResponse: {
            database_name: string;
            dsn: string;
            logical_path: string;
            physical_path: string;
            plugin_id: string;
        };
        HostTaskListQuery: {
            plugin_id: string;
        };
        HostTaskListResponse: {
            tasks: components["schemas"]["HostTaskResponse"][];
        };
        HostTaskResponse: {
            cron?: string | null;
            last_error?: string | null;
            mode: string;
            plugin_id: string;
            status: string;
            task_key: string;
        };
        HostTaskUpsertRequest: {
            cron?: string | null;
            last_error?: string | null;
            mode: string;
            plugin_id: string;
            status: string;
            task_key: string;
        };
        HostUserLookupResponse: {

            role_id: number;
            status: string;
            user_id: string;
            username: string;
        };
        HostVfsReadTextQuery: {
            logical_path: string;
        };
        HostVfsReadTextResponse: {
            content: string;
            logical_path: string;
        };
        HostVfsWriteBytesRequest: {
            content_base64: string;
            logical_path: string;
        };
        HostVfsWriteTextRequest: {
            content: string;
            logical_path: string;
        };
        IndexRebuildRequest: {


            max_directories?: number | null;


            path?: string | null;
        };
        InstallSourceInfo: {
            confidence: string;
            evidence: string[];
            source: string;
        };

        IpInfo: {

            ip: string;
        };
        JournalListResponse: {
            items: components["schemas"]["Model"][];

            page: number;

            page_size: number;

            total: number;
        };
        JwtTokens: {
            access_token: string;

            at_expires_in: number;
            refresh_token: string;

            rt_expires_in: number;
            token_type: string;
        };
        KvCheckRequest: {
            connection_string: string;
            kv_type: string;
        };
        LatestReleaseInfo: {
            artifact_kind: string;
            current_channel: string;
            current_version: string;
            has_update: boolean;
            install_source: components["schemas"]["InstallSourceInfo"];
            prerelease?: null | components["schemas"]["ReleaseChannelInfo"];
            stable?: null | components["schemas"]["ReleaseChannelInfo"];
            target_arch: string;
            target_libc?: string | null;
            target_os: string;
        };
        LatexRenderRequest: {
            content: string;
            path: string;
        };
        LatexRenderResponse: {
            content_base64: string;
            content_type: string;
            log?: string | null;
        };
        ListParams: {
            only_unread?: boolean | null;

            page?: number | null;

            page_size?: number | null;
        };
        LoginRequest: {
            captcha_code?: string | null;
            captcha_token?: string | null;
            password: string;
            totp_code?: string | null;
            username_or_email_or_phone_or_uid: string;
        };
        LoginResponse: {
            tokens: components["schemas"]["JwtTokens"];
            user: components["schemas"]["UserResponse"];
        };
        LogoutSessionRequest: {
            session_id: string;
        };
        MarketCatalogResponse: {
            generated_at: string;
            plugin_count: number;

            schema_version: number;
            source: string;
            stats: components["schemas"]["RegistryStats"];
        };
        MarketInstallFromUrlRequest: {
            download_url: string;
        };
        MarketInstallFromUrlResponse: {
            package_dir: string;
            plugin_id: string;
            status: string;
            version: string;
        };
        MediaBackendProbeReq: {
            backend: string;
            device?: string | null;
            ffmpeg_path: string;
        };
        MediaBackendProbeResponse: {
            backend: string;
            backend_available: boolean;
            backend_supported: boolean;
            encoder_name?: string | null;
            ffmpeg_available: boolean;
            ffmpeg_version_line?: string | null;
            message: string;
            warnings: string[];
        };
        Model: {

            created_at: string;
            group_key?: string | null;
            icon: string;
            id: string;
            item_key: string;
            label: string;
            plugin_id: string;
            position?: string | null;
            required_permission?: string | null;
            route: string;

            sort_order: number;

            updated_at: string;
            visibility: string;
        };
        NotificationDto: {
            content: string;
            created_at: string;
            extra_data?: unknown;

            id: string;
            is_read: boolean;
            level: string;
            msg_type: string;
            read_at?: string | null;

            sender_id?: number | null;
            title: string;
        };
        NotificationSelectionRequest: {
            ids: string[];
        };
        OSInfo: {
            arch: string;
            is_mobile: boolean;
            kernel_version?: string | null;
            logical_cpu_count: number;
            nixos_hint: boolean;
            os_type: string;
            os_version?: string | null;
            physical_cpu_count?: number | null;
            suggested_performance_template: string;
            support_service: boolean;

            total_memory_bytes: number;
        };
        PaginatedResponse_FileInfo: {
            data: {
                delete_behavior?: string;

                favorite_color?: number;
                has_active_direct?: boolean | null;
                has_active_share?: boolean | null;
                is_dir: boolean;
                is_mount_root?: boolean;
                modified: string;
                mount_dir?: string | null;
                mount_driver?: string | null;
                mount_id?: string | null;
                mount_last_error?: string | null;
                mount_last_sync_at?: string | null;
                mount_name?: string | null;
                mount_next_sync_at?: string | null;
                mount_sync_status?: string | null;
                name: string;
                original_path?: string | null;
                path: string;
                preview_kind?: string;

                size: number;
                trashed_at?: string | null;
            }[];
            pagination: components["schemas"]["PaginationInfo"];
        };
        PaginatedResponse_ShareListItem: {
            data: {
                attributes?: string | null;

                can_delete: boolean;

                can_update_no_create: boolean;

                can_upload: boolean;

                created_at: string;

                enable_direct: boolean;
                expire_at?: string | null;


                favorite_color: number;

                file_index_id: string;

                file_name: string;

                file_path: string;

                has_password: boolean;

                hide_download: boolean;

                id: string;

                is_deleted: boolean;

                is_dir: boolean;

                is_public: boolean;
                label?: string | null;

                max_downloads?: number | null;

                modified: string;

                name: string;
                note?: string | null;

                path: string;


                size: number;
                snapshot_is_dir?: boolean | null;
                snapshot_name?: string | null;
                snapshot_path?: string | null;

                user_id: string;


                view_count: number;
            }[];
            pagination: components["schemas"]["PaginationInfo"];
        };
        PaginationInfo: {
            has_next: boolean;
            has_prev: boolean;

            page: number;

            page_size: number;

            total: number;

            total_pages: number;
        };
        PermissionCatalogItem: {
            desc_en: string;
            desc_zh: string;
            module_key: string;
            perm_key: string;
        };
        PluginAdminStatus: {
            runtime: components["schemas"]["PluginRuntimeStatusSnapshot"];
            stats: components["schemas"]["RegistryStats"];
        };
        PluginConfigResponse: {
            config_dir: string;
            config_file: string;
            content: string;
            plugin_id: string;
        };
        PluginNavItemListResponse: {
            items: components["schemas"]["Model"][];
        };
        PluginPermissionGrantItem: {
            granted: boolean;
            permission_key: string;
        };
        PluginRuntimeActionResponse: {
            handle: components["schemas"]["RuntimeHandle"];
        };
        PluginRuntimeListResponse: {
            runtimes: components["schemas"]["RuntimeHandle"][];
        };
        PluginRuntimeStatusSnapshot: {
            allow_sideload: boolean;
            docker_engine_command: string;
            enable_docker_runtime: boolean;
            enable_process_runtime: boolean;
            enable_wasm_runtime: boolean;
            enabled: boolean;
            host_api_base_url: string;
            initialized: boolean;
            layout: components["schemas"]["RuntimeDirectoryLayout"];

            market_request_timeout_sec: number;
            temp_dir: string;
        };
        PluginTaskListResponse: {
            tasks: components["schemas"]["Model"][];
        };
        PreviewSizeLimits: {

            default_mb: number;

            image_mb: number;

            markdown_mb: number;

            office_mb: number;

            pdf_mb: number;

            tex_mb: number;

            text_mb: number;
        };
        ProtectedStorageCapabilities: {
            global_mode: string;
            subdir_thumbnail_disabled: boolean;
            subdir_trash_disabled: boolean;
        };
        ProtectedStorageEnableRequest: {

            root: string;
        };
        ProtectedStorageStatusResponse: {
            enabled: boolean;
            global_mode: string;
            protected_enabled_at?: string | null;
            protected_key_slot_id?: string | null;
            protected_mode?: string | null;
            protected_root?: string | null;
            protected_updated_at?: string | null;
            subdir_thumbnail_disabled: boolean;
            subdir_trash_disabled: boolean;
        };
        ProviderAccountPayload: {
            config_json: string;
            credential_json_enc: string;
            enabled: boolean;
            name: string;
            provider_key: string;
        };
        ProviderField: {
            field_type: components["schemas"]["ProviderFieldType"];
            helper?: string | null;
            key: string;
            label: string;
            placeholder?: string | null;
            required: boolean;
        };

        ProviderFieldType: "text" | "password";
        ProviderProfile: {
            config_fields?: components["schemas"]["ProviderField"][] | null;
            credential_fields?: components["schemas"]["ProviderField"][] | null;
            key: string;
            name: string;
            supports_acme_dns01: boolean;
            supports_ddns: boolean;
            vendor_type: components["schemas"]["ProviderVendorType"];
        };
        ProviderTestAuthResult: {
            message: string;
            status: string;
        };
        ProviderTestDnsPayload: {
            host?: string | null;
            zone: string;
        };
        ProviderTestDnsResult: {
            fqdn: string;
            message: string;
            observed: boolean;
            status: string;
        };

        ProviderVendorType: "domain" | "ddns_only";
        PublicSessionDeleteRequest: {
            password: string;
            session_id: string;
            totp_code?: string | null;
            username_or_email_or_phone_or_uid: string;
        };
        PublicSessionRequest: {
            password: string;
            totp_code?: string | null;
            username_or_email_or_phone_or_uid: string;
        };
        PublicShareInfo: {
            can_delete: boolean;
            can_update_no_create: boolean;
            can_upload: boolean;
            created_at: string;
            enable_direct: boolean;
            expire_at?: string | null;
            file_name: string;
            id: string;
            is_dir: boolean;
            is_public: boolean;
            seo_noindex: boolean;
        };
        PublicShareWriteQuery: {
            password?: string | null;
            path: string;
        };
        RecalibrateQuotaRequest: {
            user_ids?: string[] | null;
        };
        RecycleBinQuery: components["schemas"]["BaseListQuery"];
        RegisterUserRequest: {
            captcha_code?: string | null;
            captcha_token?: string | null;
            email?: string | null;
            method?: string | null;
            password: string;
            phone?: string | null;
            username?: string | null;
            verification_code?: string | null;
            verification_token?: string | null;
        };
        RegistrationMethodCapabilities: {
            email: boolean;
            email_configured: boolean;
            phone: boolean;
            phone_configured: boolean;
            username: boolean;
        };
        RegistryStats: {

            audit_log_count: number;

            plugin_count: number;

            version_count: number;
        };
        ReleaseChannelInfo: {
            channel: string;
            has_update: boolean;
            published_at?: string | null;
            release_page_url: string;
            target_download_url?: string | null;
            version: string;
        };
        ReloadResult: {
            success: boolean;
        };
        RemoteMountDto: {
            created_at: string;
            driver: string;
            enable: boolean;
            id: string;
            last_error?: string | null;
            last_sync_at?: string | null;
            last_sync_status?: string | null;
            mount_dir: string;
            name: string;
            next_sync_at?: string | null;
            options: {
                [key: string]: string;
            };
            root: string;

            sync_interval_minutes: number;

            sync_mode: number;
            sync_peer_dir?: string | null;

            sync_timeout_secs: number;
            updated_at: string;
        };
        RemoteMountListDto: {
            mounts: components["schemas"]["RemoteMountDto"][];
            policy: components["schemas"]["RemoteMountPolicyDto"];
        };
        RemoteMountPolicyDto: {
            current_mounts: number;
            max_private_mounts: number;

            max_sync_timeout_secs: number;

            min_sync_interval_minutes: number;
        };
        RemoteMountUpsertRequest: {
            driver: string;
            enable: boolean;
            mount_dir: string;
            name: string;
            options: {
                [key: string]: string;
            };
            root: string;

            sync_interval_minutes: number;

            sync_mode: number;
            sync_peer_dir?: string | null;

            sync_timeout_secs: number;
        };
        RemoveBlacklistRequest: {
            blacklist_type: string;
            guard_type?: string | null;
            value: string;
        };
        RenameFileQuery: {
            new_path: string;
            old_path: string;
        };
        ResetPasswordBySecurityRequest: {
            captcha_code?: string | null;
            captcha_token?: string | null;
            new_password: string;
            security_answer: string;
            security_question: string;
            username_or_email_or_phone_or_uid: string;
        };
        ResetPasswordRequest: {
            new_password: string;
            token: string;
            user_id: string;
        };
        Resp: {
            biz_code?: string | null;
            cip?: string;

            code: number;
            data: Record<string, never>;
            msg?: string;
            req_id?: string;
            success: boolean;
        };
        RespFileInfoList: {
            cip: string;

            code: number;
            data?: components["schemas"]["FileInfo"][] | null;
            msg: string;
            req_id: string;
            success: boolean;
        };
        RespStorageStats: {
            cip: string;

            code: number;
            data?: null | components["schemas"]["StorageStatsResponse"];
            msg: string;
            req_id: string;
            success: boolean;
        };
        RiskAssessment: {
            recommendation: components["schemas"]["AuthRecommendation"];

            retry_after_secs: number;
            risk_level: components["schemas"]["RiskLevel"];
        };

        RiskLevel: "Low" | "Medium" | "High" | "Critical";
        RolePermissionView: {

            default_storage_quota: number;
            description?: string | null;
            is_system: boolean;
            name: string;
            permission_keys: string[];

            role_id: number;
            role_key: string;
        };
        RuntimeDirectoryLayout: {
            cache_dir: string;
            config_dir: string;
            logs_dir: string;
            packages_dir: string;
            root_dir: string;
            runtime_dir: string;
            shared_dir: string;
            state_dir: string;
        };
        RuntimeHandle: {
            detail: string;
            instance_ref?: string | null;

            pid?: number | null;
            plugin_id: string;
            route_base_url?: string | null;
            runtime_kind: string;
            status: components["schemas"]["RuntimeStatus"];
        };

        RuntimeStatus: "Prepared" | "Running" | "Stopped" | "Failed";
        RuntimeVersionInfo: {
            version: string;
        };
        ScheduledJobStatus: {
            cron: string;
            id: string;

            last_run?: string | null;

            next_run?: string | null;
        };
        SendCaptchaCodeResponse: {
            message: string;
            target: string;
            target_type: string;
            token: string;
        };
        SendCaptchaCodeResult: {
            code_length: number;
            target: string;
            target_type: components["schemas"]["TargetType"];
            token: string;
        };
        SendVerificationCodeRequest: {
            captcha_code?: string | null;
            captcha_token?: string | null;
            scene?: string | null;
            target?: string | null;
            target_type: string;
            user_id?: string | null;
        };
        SessionListResponse: {
            can_add_more: boolean;

            max_devices: number;
            sessions: components["schemas"]["UserSession"][];

            total: number;
        };
        SessionStats: {
            can_add_more: boolean;

            current_device_count: number;

            max_devices: number;
            newest_session?: string | null;
            oldest_session?: string | null;

            total_sessions: number;
        };
        SetSshKeyRequest: {
            key_name: string;
            public_key: string;
        };
        ShareListItem: {
            attributes?: string | null;

            can_delete: boolean;

            can_update_no_create: boolean;

            can_upload: boolean;

            created_at: string;

            enable_direct: boolean;
            expire_at?: string | null;


            favorite_color: number;

            file_index_id: string;

            file_name: string;

            file_path: string;

            has_password: boolean;

            hide_download: boolean;

            id: string;

            is_deleted: boolean;

            is_dir: boolean;

            is_public: boolean;
            label?: string | null;

            max_downloads?: number | null;

            modified: string;

            name: string;
            note?: string | null;

            path: string;


            size: number;
            snapshot_is_dir?: boolean | null;
            snapshot_name?: string | null;
            snapshot_path?: string | null;

            user_id: string;


            view_count: number;
        };
        ShareRequest: {
            can_delete?: boolean | null;
            can_update_no_create?: boolean | null;
            can_upload?: boolean | null;
            enable_direct?: boolean | null;

            expire_days?: number | null;

            max_downloads?: number | null;
            password?: string | null;
            path: string;
        };
        ShareVerifyQuery: {
            password?: string | null;
            path?: string | null;
        };
        SiteBindingView: {
            hostnames: string[];
            is_default: boolean;
            listen_ip: string;

            listen_port: number;
        };
        SitePayload: {
            bindings: components["schemas"]["SiteBindingView"][];
            enabled: boolean;
            name: string;
            proxy_headers_json?: string | null;
            proxy_tls_insecure_skip_verify: boolean;
            proxy_upstream?: string | null;
            route_mode: string;
            static_root?: string | null;
            tls_acme_cert_id?: string | null;
            tls_cert_path?: string | null;
            tls_enabled: boolean;
            tls_key_path?: string | null;
        };
        SiteView: {
            bindings: components["schemas"]["SiteBindingView"][];

            created_at: string;
            enabled: boolean;
            id: string;
            name: string;
            proxy_headers_json?: string | null;
            proxy_tls_insecure_skip_verify: boolean;
            proxy_upstream?: string | null;
            route_mode: string;
            static_root?: string | null;
            tls_acme_cert_id?: string | null;
            tls_cert_path?: string | null;
            tls_enabled: boolean;
            tls_key_path?: string | null;

            updated_at: string;
        };
        StorageStatsResponse: {

            quota: number;

            used: number;
        };
        StreamFileQuery: {
            file_download_token: string;
            format?: string | null;
            inline?: boolean | null;
            mode?: string | null;
        };

        SubjectType: "Ip" | "Uid" | "Cid" | "Target";
        SystemCapabilities: {
            allocator_compiled: string;
            allocator_effective: string;
            allocator_profile: string;
            allocator_requested: string;
            branding?: null | components["schemas"]["BrandingConfig"];

            captcha_max_attempts: number;

            compression_max_level?: number | null;
            config_set_reason?: string | null;
            decompression_formats?: string[] | null;
            default_compression_format?: string | null;
            default_login_route: string;
            enable_api: boolean;
            enable_archive_browser?: boolean | null;
            enable_captcha: boolean;
            enable_codemirror: boolean;
            enable_email_auth: boolean;
            enable_ftp: boolean;
            enable_google_viewer: boolean;
            enable_latexjs: boolean;
            enable_latexmk: boolean;
            enable_markdown_vditor: boolean;
            enable_media_transcoding: boolean;
            enable_microsoft_viewer: boolean;
            enable_mobile_auth: boolean;
            enable_quota: boolean;
            enable_registration: boolean;
            enable_s3: boolean;
            enable_sftp: boolean;
            enable_video_transcoding: boolean;
            enable_webdav: boolean;
            enable_wopi: boolean;
            ftp_passive_host?: string | null;

            ftp_passive_ports_end?: number | null;

            ftp_passive_ports_start?: number | null;

            ftp_port?: number | null;
            has_7z: boolean;
            is_config_set_mode: boolean;
            jsdelivr_mirror_base: string;
            latex_preview_mode: string;
            media_transcoding_backend?: string | null;
            preview_size_limits: components["schemas"]["PreviewSizeLimits"];
            protected_storage: components["schemas"]["ProtectedStorageCapabilities"];
            registration_methods: components["schemas"]["RegistrationMethodCapabilities"];
            runtime_arch: string;

            runtime_bits: number;
            runtime_os: string;

            s3_port?: number | null;
            s3_use_https?: boolean | null;

            sftp_port?: number | null;
            thumbnail: components["schemas"]["ThumbnailCapabilities"];
            webdav_path?: string | null;
        };

        TargetType: "Phone" | "Email" | "Graphic";

        TaskQueryRequest: {

            page: number;

            page_size: number;
            status?: string | null;
            task_type?: string | null;
            user_id?: string | null;
        };
        TestUpstreamPayload: {
            upstream: string;
        };
        TestUpstreamResult: {
            message: string;
            success: boolean;
        };
        ThumbnailCapabilities: {
            allow_user_directory_mode_override: boolean;
            allow_user_show_hidden_thumbnail_dirs: boolean;
            allowed_directory_modes: string[];
            cache_mode: string;
            default_directory_mode: string;
            default_show_thumbnail_directories: boolean;
            enabled: boolean;
            image: boolean;
            model3d: boolean;
            office: boolean;
            pdf: boolean;
            tex: boolean;
            text: boolean;
            thumb_format: string;

            thumb_size_px: number;
            video: boolean;
        };
        ThumbnailClearRequest: {
            path?: string | null;
        };
        ThumbnailStatusQuery: {
            path: string;
        };
        ThumbnailStatusResponse: {
            disabled: boolean;
        };
        ThumbnailToggleRequest: {
            disabled: boolean;
            path: string;
        };
        ThumbnailTokenQuery: {
            file_download_token: string;
        };
        TotpBackupCodesResponse: {
            backup_codes: string[];
        };
        TotpBeginRequest: {
            password: string;
        };
        TotpBeginResponse: {
            otpauth_url: string;
            secret: string;
            setup_token: string;
        };
        TotpCodeRequest: {
            code: string;
        };
        TotpConfirmRequest: {
            code: string;
            setup_token: string;
        };
        TotpStatusResponse: {
            backup_remaining: number;
            enabled: boolean;
        };
        UpdateConfigRawReq: {
            toml_content: string;
        };
        UpdateConfigReq: {
            keys: string[];
            value: unknown;
        };
        UpdatePluginConfigRequest: {
            content: string;
        };
        UpdatePluginPermissionGrantsRequest: {
            grants: components["schemas"]["PluginPermissionGrantItem"][];
        };
        UpdateProfileRequest: {
            bio?: string | null;
            email?: string | null;
            full_name?: string | null;
            nickname?: string | null;
            other_phones?: string[] | null;
            phone?: string | null;
        };
        UpdateRolePermissionsRequest: {

            default_storage_quota?: number | null;
            permission_keys: string[];
        };
        UpdateSecurityQuestionRequest: {
            security_answer: string;
            security_question: string;
        };
        UpdateShareRequest: {
            can_delete?: boolean | null;
            can_update_no_create?: boolean | null;
            can_upload?: boolean | null;
            enable_direct?: boolean | null;

            expire_days?: number | null;

            max_downloads?: number | null;
            password?: string | null;
        };
        UpdateUserPermissionsRequest: {
            overrides: components["schemas"]["UserPermissionOverrideItem"][];
        };
        UpdateUsernameRequest: {
            new_username: string;
        };
        UploadFileRequest: {
            content?: string | null;
            is_base64?: boolean | null;
            path: string;
        };
        UserEntitlementsResponse: {
            allow_overrides: string[];
            deny_overrides: string[];
            effective_permissions: string[];

            role_id: number;
            user_id: string;
        };
        UserFileSettings: {
            base_dir: string;
            pool_name: string;
            s3_access_key?: string | null;
            s3_secret_key?: string | null;
            sftp_enable_password: boolean;

            storage_quota: number;
            storage_type: string;

            storage_used: number;

            thumbnail_disable_audio: boolean;

            thumbnail_disable_image: boolean;

            thumbnail_disable_markdown: boolean;

            thumbnail_disable_office: boolean;

            thumbnail_disable_pdf: boolean;

            thumbnail_disable_tex: boolean;

            thumbnail_disable_text: boolean;

            thumbnail_disable_video: boolean;
            user_id: string;
        };
        UserFileSettingsUpdate: {

            pool_name?: string | null;

            show_thumbnail_directories?: boolean | null;


            storage_quota?: number | null;

            thumbnail_directory_mode?: string | null;

            thumbnail_disable_audio?: boolean | null;

            thumbnail_disable_image?: boolean | null;

            thumbnail_disable_markdown?: boolean | null;

            thumbnail_disable_office?: boolean | null;

            thumbnail_disable_pdf?: boolean | null;

            thumbnail_disable_tex?: boolean | null;

            thumbnail_disable_text?: boolean | null;

            thumbnail_disable_video?: boolean | null;
        };
        UserPermissionOverrideItem: {

            effect: number;
            perm_key: string;
        };
        UserResponse: {
            bio?: string | null;
            created_at: string;
            email?: string | null;
            email_verified: boolean;
            full_name: string;
            id: string;
            is_deleted: boolean;
            last_login_at?: string | null;
            nickname?: string | null;
            other_phones?: string[] | null;
            phone?: string | null;
            phone_verified: boolean;

            role_id: number;
            status: components["schemas"]["UserStatus"];
            updated_at: string;
            username: string;
        };
        UserSession: {
            client_id: string;
            created_at: string;
            device_name?: string | null;
            expires_at: string;
            id: string;
            ip_address?: string | null;
            is_current: boolean;
            last_accessed_at: string;
            user_agent?: string | null;
            user_id: string;
        };
        UserStatus: {
            Active: string;
        } | {
            Inactive: string;
        } | {
            Banned: string;
        };
        VerifyCaptchaCodeRequest: {
            code: string;
            token: string;
        };
        VerifySecurityQuestionRequest: {
            captcha_code?: string | null;
            captcha_token?: string | null;
            security_answer: string;
            security_question: string;
            username_or_email_or_phone_or_uid: string;
        };
        VerifySecurityQuestionResponse: {
            message: string;
            success: boolean;
            user_id?: string | null;
        };
        VfsPerformanceSnapshotResponse: {

            index_sync_chunks: number;

            index_sync_completed: number;

            index_sync_failed: number;

            index_sync_rows: number;

            index_sync_skipped_debounce: number;

            index_sync_skipped_inflight: number;

            index_sync_spawned: number;

            quota_sync_failed: number;

            quota_sync_scheduled: number;

            quota_sync_success: number;

            read_cache_hits: number;

            read_cache_misses: number;

            read_cache_put_bytes: number;

            read_cache_puts: number;

            write_cache_abnormal_spills: number;

            write_cache_bypasses: number;

            write_cache_enqueues: number;

            write_cache_flush_failures: number;

            write_cache_flush_success: number;

            write_cache_pending_reads: number;
        };
        VideoCompressRequest: {

            crf?: number | null;
            delete_source?: boolean | null;
            include_subdirectories?: boolean | null;

            max_fps?: number | null;

            max_height?: number | null;

            max_width?: number | null;
            output_container?: string | null;
            output_suffix?: string | null;
            overwrite_existing?: boolean | null;
            paths: string[];
            profile?: string | null;
            video_codec?: string | null;
        };
        WalIssueActionResponse: {
            failure_reason?: string | null;

            id: number;
            status: string;
        };
        WalIssueBatchActionItemResponse: {
            error?: string | null;
            failure_reason?: string | null;

            id: number;
            status?: string | null;
            success: boolean;
        };
        WalIssueBatchActionResponse: {
            failed: number;
            items: components["schemas"]["WalIssueBatchActionItemResponse"][];
            succeeded: number;
            total: number;
        };
        WalIssueBatchMarkHandledRequest: {
            ids: number[];

            note?: string | null;
        };
        WalIssueBatchReplayRequest: {
            ids: number[];
        };
        WalIssueDiagnosticsResponse: {
            diagnostics: components["schemas"]["WalPathDiagnosticResponse"][];
            issue: components["schemas"]["WalIssueEntryResponse"];
            recommended_actions: components["schemas"]["WalRecommendedActionResponse"][];
        };
        WalIssueEntryResponse: {
            completed_at?: string | null;
            created_at: string;
            failure_reason?: string | null;

            id: number;
            operation_data: string;
            operation_type: string;
            status: string;
            updated_at: string;
            user_id: string;
        };
        WalIssueExportResponse: {
            exported_at: string;
            items: components["schemas"]["WalIssueEntryResponse"][];
            operation_type?: string | null;
            scope: string;
            status: string;
            total: number;
            updated_from?: string | null;
            updated_to?: string | null;
            user_id?: string | null;
        };
        WalIssueListQuery: {

            operation_type?: string | null;


            page?: number | null;


            page_size?: number | null;

            scope?: string | null;

            status?: string | null;

            updated_from?: string | null;

            updated_to?: string | null;

            user_id?: string | null;
        };
        WalIssueListResponse: {
            items: components["schemas"]["WalIssueEntryResponse"][];
            operation_type?: string | null;

            page: number;

            page_size: number;
            scope: string;
            status: string;

            total: number;
            updated_from?: string | null;
            updated_to?: string | null;
            user_id?: string | null;
        };
        WalIssueMarkHandledRequest: {

            note?: string | null;
        };
        WalPathDiagnosticResponse: {
            index: components["schemas"]["WalPathIndexStateResponse"];
            logical_path: string;
            mismatch_flags: string[];
            physical: components["schemas"]["WalPathPhysicalStateResponse"];
            physical_path: string;
            role: string;
        };
        WalPathIndexStateResponse: {
            backend_key?: string | null;
            backend_type?: string | null;
            exists: boolean;
            is_dir?: boolean | null;
            original_path?: string | null;
            path: string;

            physical_size?: number | null;
            protected_meta?: string | null;

            size?: number | null;
            storage_id?: string | null;
            trashed_at?: string | null;
        };
        WalPathPhysicalStateResponse: {
            error?: string | null;
            exists: boolean;
            is_dir?: boolean | null;
            modified_at?: string | null;
            path: string;

            size?: number | null;
        };
        WalRecommendedActionResponse: {
            action: string;
            reason_code: string;
            signals: string[];
        };
        WebVideoHlsAssetPath: {
            asset: string;
            session_id: string;
        };
        WebVideoPlaybackQuery: {
            path: string;
        };
        WebVideoPlaybackResponse: {
            content_type?: string | null;
            mode: string;

            retry_after_ms?: number | null;
            url?: string | null;
        };
        WopiHostResponse: {


            allowed_hosts: string[];

            discovery_url: string;

            enabled: boolean;
        };
        WopiOpenQuery: {

            mode?: string | null;

            path: string;
        };
        WopiQueryParams: {

            access_token: string;
        };
        ZeroSslAccountPayload: {
            eab_hmac_key: string;
            eab_kid: string;
            enabled: boolean;
            name: string;
        };
        ZeroSslAccountView: {

            created_at: string;
            eab_kid: string;
            enabled: boolean;
            has_eab_hmac_key: boolean;
            id: string;
            name: string;

            updated_at: string;
        };
        ZeroTierExposurePlanItem: {
            enabled: boolean;
            path_hint?: string | null;
            protocol: components["schemas"]["ZeroTierProtocolKind"];
            reason?: string | null;
            supported: boolean;
            target_host: string;

            target_port: number;
        };
        ZeroTierGenerateKeypairResponse: {
            identity_public: string;
            identity_secret: string;
            node_id: string;
        };

        ZeroTierProtocolKind: "web" | "api" | "web_dav" | "s3" | "sftp" | "ftp";
        ZeroTierRuntimeSnapshot: {
            assigned_ip?: string | null;
            configured: boolean;
            enabled: boolean;
            joined: boolean;
            last_error?: string | null;
            network_id?: string | null;
            node_id?: string | null;
            online: boolean;
            plan: components["schemas"]["ZeroTierExposurePlanItem"][];
            runtime_state: components["schemas"]["ZeroTierRuntimeState"];
            started: boolean;
        };

        ZeroTierRuntimeState: "disabled" | "action_required" | "waiting_config" | "reconnect_pending" | "joining" | "waiting_assigned_ip" | "ready" | "error";
        ZeroTierSupportMatrixItem: {
            protocol: components["schemas"]["ZeroTierProtocolKind"];
            reason?: string | null;
            supported: boolean;
        };
    };
    responses: never;
    parameters: never;
    requestBodies: never;
    headers: never;
    pathItems: never;
}
export type $defs = Record<string, never>;
export interface operations {
    list_client_passwords: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Client passwords */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ClientPasswordListResponse"];
                };
            };
            /** @description Unauthorized */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };

    create_client_password: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["CreateClientPasswordRequest"];
            };
        };
        responses: {
            /** @description Client password created */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ClientPasswordCreatedResponse"];
                };
            };
            /** @description Invalid name, invalid password, or limit reached */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
            /** @description Unauthorized */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };

    revoke_client_password: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Client password ID */
                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Client password revoked */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
            /** @description Unauthorized */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
            /** @description Client password not found */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };

    admin_check_latest_release: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    list_cert_assets: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: never;
    };
    list_domain_assets: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: never;
    };
    list_certs: {
        parameters: {
            query?: {
                page?: number | null;
                page_size?: number | null;
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: never;
    };
    create_cert: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["CertificatePayload"];
            };
        };
        responses: never;
    };
    plan_certs: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["CertPlanPayload"];
            };
        };
        responses: never;
    };
    run_certs_check_now: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["CertRunAllCheckPayload"];
            };
        };
        responses: never;
    };
    update_cert: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["CertificatePayload"];
            };
        };
        responses: never;
    };
    delete_cert: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: never;
    };
    check_cert_now: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: never;
    };
    download_cert: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: never;
    };
    export_cert: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: never;
    };
    list_cert_logs: {
        parameters: {
            query?: {
                page?: number | null;
                page_size?: number | null;
            };
            header?: never;
            path: {

                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: never;
    };
    run_cert_now: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: never;
    };
    test_cert_dns01: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: never;
    };
    list_ddns_entries: {
        parameters: {
            query?: {
                page?: number | null;
                page_size?: number | null;
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: never;
    };
    create_ddns_entry: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["DdnsEntryPayload"];
            };
        };
        responses: never;
    };
    update_ddns_entry: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["DdnsEntryPayload"];
            };
        };
        responses: never;
    };
    delete_ddns_entry: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: never;
    };
    check_ddns_entry_now: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: never;
    };
    inspect_ddns_entry_now: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: never;
    };
    list_ddns_entry_logs: {
        parameters: {
            query?: {
                page?: number | null;
                page_size?: number | null;
            };
            header?: never;
            path: {

                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: never;
    };
    run_ddns_entry_now: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: never;
    };
    plan_ddns: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["DdnsPlanRequest"];
            };
        };
        responses: never;
    };
    run_ddns_all_now: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: never;
    };
    list_provider_accounts: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: never;
    };
    create_provider_account: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["ProviderAccountPayload"];
            };
        };
        responses: never;
    };
    update_provider_account: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["ProviderAccountPayload"];
            };
        };
        responses: never;
    };
    delete_provider_account: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: never;
    };
    test_provider_auth: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: never;
    };
    test_provider_dns: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["ProviderTestDnsPayload"];
            };
        };
        responses: never;
    };
    list_provider_profiles: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: never;
    };
    reload_runtime: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ReloadResult"];
                };
            };
        };
    };
    list_sites: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["SiteView"][];
                };
            };
        };
    };
    create_site: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["SitePayload"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["SiteView"];
                };
            };
        };
    };
    update_site: {
        parameters: {
            query?: never;
            header?: never;
            path: {

                id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["SitePayload"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["SiteView"];
                };
            };
        };
    };
    delete_site: {
        parameters: {
            query?: never;
            header?: never;
            path: {

                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "text/plain": boolean;
                };
            };
        };
    };
    test_upstream: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["TestUpstreamPayload"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["TestUpstreamResult"];
                };
            };
        };
    };
    list_zerossl_accounts: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: never;
    };
    create_zerossl_account: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["ZeroSslAccountPayload"];
            };
        };
        responses: never;
    };
    update_zerossl_account: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["ZeroSslAccountPayload"];
            };
        };
        responses: never;
    };
    delete_zerossl_account: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: never;
    };
    admin_list_logs: {
        parameters: {
            query?: {

                page?: number | null;

                page_size?: number | null;

                user_id?: string | null;

                journal_type?: string | null;

                action?: string | null;

                status?: string | null;
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    admin_send_notification: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["AdminSendRequest"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    list_audit_logs: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Model"][];
                };
            };
        };
    };
    get_market_catalog: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": unknown;
                };
            };
        };
    };
    install_from_market_url: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["MarketInstallFromUrlRequest"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": unknown;
                };
            };
        };
    };
    list_registry: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Model"][];
                };
            };
        };
    };
    list_versions: {
        parameters: {
            query?: never;
            header?: never;
            path: {

                plugin_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Model"][];
                };
            };
        };
    };
    list_active_runtimes: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["PluginRuntimeListResponse"];
                };
            };
        };
    };
    get_status: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["PluginAdminStatus"];
                };
            };
        };
    };
    get_plugin_config: {
        parameters: {
            query?: never;
            header?: never;
            path: {

                plugin_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["PluginConfigResponse"];
                };
            };
        };
    };
    update_plugin_config: {
        parameters: {
            query?: never;
            header?: never;
            path: {

                plugin_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["UpdatePluginConfigRequest"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["PluginConfigResponse"];
                };
            };
        };
    };
    list_plugin_nav_items: {
        parameters: {
            query?: never;
            header?: never;
            path: {

                plugin_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["PluginNavItemListResponse"];
                };
            };
        };
    };
    list_permission_grants: {
        parameters: {
            query?: never;
            header?: never;
            path: {

                plugin_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["PluginPermissionGrantItem"][];
                };
            };
        };
    };
    update_permission_grants: {
        parameters: {
            query?: never;
            header?: never;
            path: {

                plugin_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["UpdatePluginPermissionGrantsRequest"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["PluginPermissionGrantItem"][];
                };
            };
        };
    };
    get_plugin_runtime_handle: {
        parameters: {
            query?: never;
            header?: never;
            path: {

                plugin_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["PluginRuntimeActionResponse"];
                };
            };
        };
    };
    start_plugin_runtime: {
        parameters: {
            query?: never;
            header?: never;
            path: {

                plugin_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["PluginRuntimeActionResponse"];
                };
            };
        };
    };
    stop_plugin_runtime: {
        parameters: {
            query?: never;
            header?: never;
            path: {

                plugin_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["PluginRuntimeActionResponse"];
                };
            };
        };
    };
    list_plugin_tasks: {
        parameters: {
            query?: never;
            header?: never;
            path: {

                plugin_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["PluginTaskListResponse"];
                };
            };
        };
    };
    totp_begin: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["TotpBeginRequest"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["TotpBeginResponse"];
                };
            };
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    totp_confirm: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["TotpConfirmRequest"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["TotpBackupCodesResponse"];
                };
            };
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    totp_disable: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["TotpCodeRequest"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    totp_regenerate: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["TotpCodeRequest"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["TotpBackupCodesResponse"];
                };
            };
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    totp_status: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["TotpStatusResponse"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    uninstall_plugin: {
        parameters: {
            query?: never;
            header?: never;
            path: {

                plugin_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["PluginRuntimeActionResponse"];
                };
            };
        };
    };
    export_backup: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/gzip": number[];
                };
            };
        };
    };
    import_backup: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };

        requestBody: {
            content: {
                "multipart/form-data": components["schemas"]["BackupUpload"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    run_local_backup: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    get_all_configs: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            500: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    update_config: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["UpdateConfigReq"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    check_db_connection_handler: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["DbCheckRequest"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    check_kv_connection_handler: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["KvCheckRequest"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    diagnose_external_tools_handler: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["ExternalToolDiagnoseReq"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    probe_external_tool_handler: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["ExternalToolProbeReq"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    probe_media_backend_handler: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["MediaBackendProbeReq"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    get_config_notes: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            500: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    get_config_raw: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            500: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    update_config_raw: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["UpdateConfigRawReq"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    config_save: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["ConfigOpReq"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    config_test: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["ConfigOpReq"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    admin_cancel_task: {
        parameters: {
            query?: never;
            header?: never;
            path: {

                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    admin_query_tasks: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["TaskQueryRequest"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    admin_get_scheduled_jobs: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    disconnect_handler: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ZeroTierRuntimeSnapshot"];
                };
            };

            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    join_handler: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ZeroTierRuntimeSnapshot"];
                };
            };

            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    generate_keypair_handler: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ZeroTierGenerateKeypairResponse"];
                };
            };
        };
    };
    get_plan_preview_handler: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ZeroTierExposurePlanItem"][];
                };
            };
        };
    };
    reconnect_handler: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ZeroTierRuntimeSnapshot"];
                };
            };

            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    get_status_handler: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ZeroTierRuntimeSnapshot"];
                };
            };
        };
    };
    get_support_matrix_handler: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ZeroTierSupportMatrixItem"][];
                };
            };
        };
    };
    cache_status: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    get_client_id: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    get_vfs_performance_snapshot: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };

            500: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    continue_batch_operation: {
        parameters: {
            query?: never;
            header?: never;
            path: {

                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {


                    "application/json": components["schemas"]["Resp"];
                };
            };

            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {


                    "application/json": components["schemas"]["Resp"];
                };
            };

            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {


                    "application/json": components["schemas"]["Resp"];
                };
            };

            500: {
                headers: {
                    [name: string]: unknown;
                };
                content: {


                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    export_wal_records: {
        parameters: {
            query?: {
                page?: number | null;
                page_size?: number | null;
                scope?: string | null;
                status?: string | null;
                user_id?: string | null;
                operation_type?: string | null;
                updated_from?: string | null;
                updated_to?: string | null;
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };

            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };

            500: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    list_wal_issues: {
        parameters: {
            query?: {
                page?: number | null;
                page_size?: number | null;
                scope?: string | null;
                status?: string | null;
                user_id?: string | null;
                operation_type?: string | null;
                updated_from?: string | null;
                updated_to?: string | null;
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };

            500: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    mark_wal_issue_handled_batch: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["WalIssueBatchMarkHandledRequest"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            400: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };

            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };

            500: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    replay_wal_issue_batch: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["WalIssueBatchReplayRequest"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            400: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };

            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };

            500: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    terminate_wal: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };

            500: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    diagnose_wal_issue: {
        parameters: {
            query?: never;
            header?: never;
            path: {

                id: number;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };

            404: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };

            500: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    mark_wal_issue_handled: {
        parameters: {
            query?: never;
            header?: never;
            path: {

                id: number;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["WalIssueMarkHandledRequest"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };

            404: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };

            500: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    replay_wal_issue: {
        parameters: {
            query?: never;
            header?: never;
            path: {

                id: number;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };

            404: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };

            500: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    full_index_recalibration: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    admin_rebuild_index_for_user: {
        parameters: {
            query?: never;
            header?: never;
            path: {

                user_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["IndexRebuildRequest"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    admin_sync_index_for_user: {
        parameters: {
            query?: never;
            header?: never;
            path: {

                user_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    get_locked_users: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    get_maintenance_status: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    admin_list_remote_mounts: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    admin_create_mount: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                user_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["RemoteMountUpsertRequest"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    admin_update_mount: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                user_id: string;
                mount_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["RemoteMountUpsertRequest"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    admin_delete_mount: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                user_id: string;
                mount_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    admin_sync_mount: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                user_id: string;
                mount_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    recalibrate_all_quotas: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["RecalibrateQuotaRequest"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    recalibrate_storage_usage: {
        parameters: {
            query?: never;
            header?: never;
            path: {

                user_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    get_storage_stats: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    clear_thumbnail_cache_all_users: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    get_all_user_dirs: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    admin_get_user_file_settings: {
        parameters: {
            query?: never;
            header?: never;
            path: {

                user_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    admin_update_user_file_settings: {
        parameters: {
            query?: never;
            header?: never;
            path: {

                user_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["UserFileSettings"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    list_archive: {
        parameters: {
            query: {
                path: string;
                password?: string | null;
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    batch_compress: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["BatchCompressRequest"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    batch_compress_all: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["BatchCompressRequest"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    batch_copy: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["BatchCopyRequest"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    batch_decompress: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["BatchDecompressRequest"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    batch_delete: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["BatchDeleteRequest"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    delete_files_permanent_direct: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["BatchDeleteRequest"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    batch_move: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["BatchMoveRequest"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    compress_file: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["CompressRequest"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    compress_download: {
        parameters: {
            query: {
                file_download_token: string;
                mode?: string | null;
                format?: string | null;
                inline?: boolean | null;
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };

            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };

            429: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    update_file_content: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["UploadFileRequest"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    copy_file: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["CopyFileQuery"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    create_file: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["UploadFileRequest"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    create_directory: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["UploadFileRequest"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    decompress_file: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["DecompressRequest"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    delete_file: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["FilePathQuery"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    delete_file_permanent_direct: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["FilePathQuery"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    download_archive_item: {
        parameters: {
            query: {
                archive_path: string;
                file_path: string;
                password?: string | null;
                file_download_token?: string | null;
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    clear_favorites: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    clear_invalid_favorites: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    list_favorites: {
        parameters: {
            query: {
                base: components["schemas"]["BaseListQuery"];

                color?: number | null;
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    set_favorite_color: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["FavoriteActionRequest"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    get_content: {
        parameters: {
            query: {
                file_download_token: string;
                mode?: string | null;
                format?: string | null;
                inline?: boolean | null;
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };

            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "text/plain": string;
                };
            };

            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "text/plain": string;
                };
            };
        };
    };
    get_file_download_token: {
        parameters: {
            query: {
                path: string;
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            500: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    get_available_apps: {
        parameters: {
            query: {
                ext: string;
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    get_wopi_host: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    wopi_open: {
        parameters: {
            query: {
                path: string;
                mode?: string | null;
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    list_files: {
        parameters: {
            query: {
                path: string;
                base: components["schemas"]["BaseListQuery"];
                check_share?: boolean | null;
                color?: number | null;
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    list_private_remote_mounts: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    create_mount: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["RemoteMountUpsertRequest"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    update_mount: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                mount_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["RemoteMountUpsertRequest"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    delete_mount: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                mount_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    sync_mount: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                mount_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    move_file: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["RenameFileQuery"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    preview_latex: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["LatexRenderRequest"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["LatexRenderResponse"];
                };
            };

            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    enable_user_protected_storage: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["ProtectedStorageEnableRequest"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    get_user_protected_storage_status: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    get_share_direct_root: {
        parameters: {
            query?: never;
            header?: never;
            path: {

                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    get_share_direct: {
        parameters: {
            query?: never;
            header?: never;
            path: {

                id: string;

                path: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    get_public_share: {
        parameters: {
            query?: {
                password?: string | null;
                path?: string | null;
            };
            header?: never;
            path: {

                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    get_share_content: {
        parameters: {
            query?: {
                password?: string | null;
                path?: string | null;
            };
            header?: never;
            path: {

                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    update_share_raw_stream: {
        parameters: {
            query: {
                password?: string | null;
                path: string;
            };
            header?: never;
            path: {

                id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/octet-stream": string;
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    delete_share_entry: {
        parameters: {
            query: {
                password?: string | null;
                path: string;
            };
            header?: never;
            path: {

                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    list_share_contents: {
        parameters: {
            query?: {
                password?: string | null;
                path?: string | null;
            };
            header?: never;
            path: {

                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    upload_share_raw_stream: {
        parameters: {
            query: {
                password?: string | null;
                path: string;
            };
            header?: never;
            path: {

                id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/octet-stream": string;
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    clear_recycle_bin: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    delete_recycle_items_permanent: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["BatchDeleteRequest"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    list_recycle_bin: {
        parameters: {
            query: {
                base: components["schemas"]["BaseListQuery"];
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    restore_recycle_item: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["BatchDeleteRequest"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    rename_file: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["RenameFileQuery"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    get_s3_keys: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    regenerate_s3_keys: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    search_files: {
        parameters: {
            query: {
                keyword: string;
                path?: string | null;
                page?: string | null;
                page_size?: string | null;
                sort_by?: string | null;
                order?: string | null;
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    clear_all_shares: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    create_share: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["ShareRequest"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    list_my_shares: {
        parameters: {
            query: {
                base: components["schemas"]["BaseListQuery"];

                has_password?: boolean | null;

                enable_direct?: boolean | null;
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    delete_share: {
        parameters: {
            query?: never;
            header?: never;
            path: {

                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    update_share: {
        parameters: {
            query?: never;
            header?: never;
            path: {

                id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["UpdateShareRequest"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    get_ssh_key: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    set_ssh_key: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": unknown;
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    delete_ssh_key: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": unknown;
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    get_file_stat: {
        parameters: {
            query: {
                path: string;
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    get_my_storage_stats: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["RespStorageStats"];
                };
            };

            500: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    manual_sync_index: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["FilePathQuery"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["RespFileInfoList"];
                };
            };
        };
    };
    get_task_status: {
        parameters: {
            query?: never;
            header?: never;
            path: {

                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            404: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };

            500: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    watch_task_events: {
        parameters: {
            query?: never;
            header?: never;
            path: {

                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };

            403: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };

            404: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    export_batch_report: {
        parameters: {
            query?: never;
            header?: never;
            path: {

                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };

            404: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    get_batch_statistics: {
        parameters: {
            query?: never;
            header?: never;
            path: {

                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            404: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };

            500: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    get_thumbnail: {
        parameters: {
            query: {
                file_download_token: string;
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };

            404: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };

            429: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    clear_thumbnail_cache: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["ThumbnailClearRequest"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    set_thumbnail_disabled: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["ThumbnailToggleRequest"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    get_thumbnail_status: {
        parameters: {
            query: {
                path: string;
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    upload_raw_stream: {
        parameters: {
            query: {

                path: string;
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            500: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    get_user_file_settings: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    update_user_file_settings: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["UserFileSettingsUpdate"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    video_compress: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["VideoCompressRequest"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    get_web_video_hls_asset: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                session_id: string;
                asset: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };

            404: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    get_web_video_playback_entry: {
        parameters: {
            query: {
                path: string;
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    list_notifications: {
        parameters: {
            query?: {
                page?: number | null;
                page_size?: number | null;
                only_unread?: boolean | null;
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    delete_notifications: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["NotificationSelectionRequest"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    mark_as_read: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["NotificationSelectionRequest"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    mark_all_as_read: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    get_unread_count: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    ping: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    check_permission: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["HostPermissionCheckRequest"];
            };
        };
        responses: never;
    };
    ensure_plugin_config_file: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["HostPluginConfigEnsureRequest"];
            };
        };
        responses: never;
    };
    get_db_info: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: never;
    };
    execute_migration: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["HostMigrationExecuteRequest"];
            };
        };
        responses: never;
    };
    get_migration_state: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: never;
    };
    list_migration_states: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: never;
    };
    upsert_migration_state: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["HostMigrationStateUpsertRequest"];
            };
        };
        responses: never;
    };
    delete_shared_record: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: never;
    };
    get_shared_record: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: never;
    };
    list_shared_records: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: never;
    };
    upsert_shared_record: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["HostSharedRecordUpsertRequest"];
            };
        };
        responses: never;
    };
    ensure_sqlite_database: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["HostSqliteEnsureRequest"];
            };
        };
        responses: never;
    };
    get_identity: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: never;
    };
    build_kv_namespace: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["HostKvNamespaceRequest"];
            };
        };
        responses: never;
    };
    set_kv: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["HostKvSetRequest"];
            };
        };
        responses: never;
    };
    get_kv: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                key: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: never;
    };
    delete_kv: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                key: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: never;
    };
    list_nav_items: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: never;
    };
    upsert_nav_item: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["HostNavItemUpsertRequest"];
            };
        };
        responses: never;
    };
    list_tasks: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: never;
    };
    upsert_task: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["HostTaskUpsertRequest"];
            };
        };
        responses: never;
    };
    get_user_by_id: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                user_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: never;
    };
    read_vfs_text: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: never;
    };
    write_vfs_bytes: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["HostVfsWriteBytesRequest"];
            };
        };
        responses: never;
    };
    write_vfs_text: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["HostVfsWriteTextRequest"];
            };
        };
        responses: never;
    };
    showip: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    get_capabilities: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    get_system_os_info: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    get_public_version: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    admin_list_blacklist: {
        parameters: {
            query?: {
                guard_type?: string | null;
                blacklist_type?: string | null;
                page?: number | null;
                page_size?: number | null;
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            500: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    admin_add_blacklist: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["AddBlacklistRequest"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            500: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    admin_remove_blacklist: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["RemoveBlacklistRequest"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            500: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    admin_list_roles: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    admin_update_role_permissions: {
        parameters: {
            query?: never;
            header?: never;
            path: {

                role_id: number;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["UpdateRolePermissionsRequest"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    admin_list_users: {
        parameters: {
            query?: {
                page?: number | null;
                page_size?: number | null;
                include_deleted?: boolean | null;
                keyword?: string | null;
                status?: string | null;
                role_id?: number | null;
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    admin_create_user: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["AdminCreateUserRequest"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    admin_get_user: {
        parameters: {
            query?: never;
            header?: never;
            path: {

                user_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    admin_update_user: {
        parameters: {
            query?: never;
            header?: never;
            path: {

                user_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["AdminUpdateUserRequest"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    admin_delete_user: {
        parameters: {
            query?: never;
            header?: never;
            path: {

                user_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    admin_get_user_permissions: {
        parameters: {
            query?: never;
            header?: never;
            path: {

                user_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    admin_update_user_permissions: {
        parameters: {
            query?: never;
            header?: never;
            path: {

                user_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["UpdateUserPermissionsRequest"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    admin_reset_password: {
        parameters: {
            query?: never;
            header?: never;
            path: {

                user_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["AdminResetPasswordRequest"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    admin_reset_totp: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                user_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["AdminResetTotpRequest"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    admin_restore_user: {
        parameters: {
            query?: never;
            header?: never;
            path: {

                user_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    admin_update_user_role: {
        parameters: {
            query: {
                role_id: number;
            };
            header?: never;
            path: {

                user_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    me: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["UserResponse"];
                };
            };

            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    me_entitlements: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    update_security_question: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["UpdateSecurityQuestionRequest"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["UserResponse"];
                };
            };

            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    get_sessions: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            500: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    batch_delete_sessions: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["BatchDeleteSessionsRequest"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            500: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    delete_session: {
        parameters: {
            query?: never;
            header?: never;
            path: {

                session_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            500: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    change_password: {
        parameters: {
            query?: never;
            header?: never;
            path: {

                user_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["ChangePasswordRequest"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    delete_account: {
        parameters: {
            query?: never;
            header?: never;
            path: {

                user_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["DeleteAccountRequest"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    update_profile: {
        parameters: {
            query?: never;
            header?: never;
            path: {

                user_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["UpdateProfileRequest"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["UserResponse"];
                };
            };

            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    change_username: {
        parameters: {
            query?: never;
            header?: never;
            path: {

                user_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["UpdateUsernameRequest"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    get_captcha: {
        parameters: {
            query?: {


                old_captcha_id?: string | null;


                scene?: string | null;

                risk_target?: string | null;


                risk_target_type?: string | null;


                risk_user_id?: string | null;
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["GraphicCaptcha"];
                };
            };

            429: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            500: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    get_captcha_policy: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["CaptchaPolicyRequest"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["CaptchaPolicyResponse"];
                };
            };

            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    forgot_password: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["ForgotPasswordRequest"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    forgot_password_options: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["ForgotPasswordRequest"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    forgot_password_reset: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["ResetPasswordRequest"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    verify_captcha_code_forgot: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["VerifyCaptchaCodeRequest"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    verify_security_question_forgot: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["VerifySecurityQuestionRequest"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    login: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["LoginRequest"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["LoginResponse"];
                };
            };

            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            429: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    register: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["RegisterUserRequest"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["LoginResponse"];
                };
            };

            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    reset_password_by_security: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["ResetPasswordBySecurityRequest"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            500: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    send_verification_code: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["SendVerificationCodeRequest"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            500: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    public_delete_session: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PublicSessionDeleteRequest"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            500: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    public_delete_all_sessions: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PublicSessionRequest"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            500: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    public_get_sessions: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PublicSessionRequest"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            500: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    verify_security_question: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["VerifySecurityQuestionRequest"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            500: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    verify_email: {
        parameters: {
            query?: never;
            header?: never;
            path: {

                user_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["VerifyCaptchaCodeRequest"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            500: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
    verify_phone: {
        parameters: {
            query?: never;
            header?: never;
            path: {

                user_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["VerifyCaptchaCodeRequest"];
            };
        };
        responses: {

            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };

            500: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Resp"];
                };
            };
        };
    };
}
