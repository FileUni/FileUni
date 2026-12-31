use serde::Deserialize;
use std::path::Path;

#[derive(Debug, Deserialize)]
struct AllocatorConfigFile {
    memory_allocator: Option<yh_config_infra::core_crate_config::MemoryAllocatorConfig>,
}

pub fn detect_compiled_allocator_backend() -> &'static str {
    if cfg!(feature = "allocator-jemalloc") {
        "jemalloc"
    } else if cfg!(feature = "allocator-mimalloc") {
        "mimalloc"
    } else {
        "system"
    }
}

fn read_profile(cfg: &yh_config_infra::core_crate_config::MemoryAllocatorConfig) -> Option<String> {
    Some(cfg.profile.as_ref().trim().to_ascii_lowercase())
}

fn read_policy(cfg: &yh_config_infra::core_crate_config::MemoryAllocatorConfig) -> Option<String> {
    Some(cfg.policy.as_ref().trim().to_ascii_lowercase())
}

fn set_env_force(key: &str, value: &str) {
    unsafe {
        std::env::set_var(key, value);
    }
}

fn apply_jemalloc_profile(
    profile: &str,
    cfg: &yh_config_infra::core_crate_config::MemoryAllocatorConfig,
) -> std::result::Result<(), String> {
    let mut background_thread = cfg.background_thread;
    let mut dirty_decay_ms = cfg.dirty_decay_ms;
    let mut muzzy_decay_ms = cfg.muzzy_decay_ms;
    let mut arena_max = cfg.arena_max;

    match profile {
        "low_memory" => {
            background_thread = Some(true);
            dirty_decay_ms = dirty_decay_ms.or(Some(1000));
            muzzy_decay_ms = muzzy_decay_ms.or(Some(1000));
            arena_max = arena_max.or(Some(2));
        }
        "balanced" => {
            background_thread = background_thread.or(Some(true));
            dirty_decay_ms = dirty_decay_ms.or(Some(5000));
            muzzy_decay_ms = muzzy_decay_ms.or(Some(10000));
            arena_max = arena_max.or(Some(4));
        }
        "throughput" => {
            background_thread = Some(true);
            dirty_decay_ms = dirty_decay_ms.or(Some(10000));
            muzzy_decay_ms = muzzy_decay_ms.or(Some(20000));
            arena_max = arena_max.or(Some(8));
        }
        _ => {
            return Err(format!(
                "Invalid memory_allocator.profile '{}': expected one of [low_memory, balanced, throughput]",
                profile
            ));
        }
    }

    let mut entries: Vec<String> = Vec::new();
    if let Some(v) = background_thread {
        entries.push(format!(
            "background_thread:{}",
            if v { "true" } else { "false" }
        ));
    }
    if let Some(v) = dirty_decay_ms {
        entries.push(format!("dirty_decay_ms:{}", v));
    }
    if let Some(v) = muzzy_decay_ms {
        entries.push(format!("muzzy_decay_ms:{}", v));
    }
    if let Some(v) = arena_max {
        entries.push(format!("narenas:{}", v));
    }

    if !entries.is_empty() {
        set_env_force("MALLOC_CONF", &entries.join(","));
    }
    Ok(())
}

fn apply_mimalloc_profile(
    profile: &str,
    cfg: &yh_config_infra::core_crate_config::MemoryAllocatorConfig,
) -> std::result::Result<(), String> {
    let mut allow_large_os_pages = cfg.enable_large_os_pages;
    let mut eager_commit = cfg.eager_commit;
    let mut purge_delay_ms = cfg.purge_delay_ms;

    match profile {
        "low_memory" => {
            allow_large_os_pages = Some(false);
            eager_commit = Some(false);
            purge_delay_ms = purge_delay_ms.or(Some(5));
        }
        "balanced" => {
            allow_large_os_pages = allow_large_os_pages.or(Some(false));
            eager_commit = eager_commit.or(Some(false));
            purge_delay_ms = purge_delay_ms.or(Some(10));
        }
        "throughput" => {
            allow_large_os_pages = Some(true);
            eager_commit = Some(true);
            purge_delay_ms = purge_delay_ms.or(Some(50));
        }
        _ => {
            return Err(format!(
                "Invalid memory_allocator.profile '{}': expected one of [low_memory, balanced, throughput]",
                profile
            ));
        }
    }

    if let Some(v) = allow_large_os_pages {
        set_env_force("MIMALLOC_ALLOW_LARGE_OS_PAGES", if v { "1" } else { "0" });
    }
    if let Some(v) = eager_commit {
        set_env_force("MIMALLOC_EAGER_COMMIT", if v { "1" } else { "0" });
    }
    if let Some(v) = purge_delay_ms {
        set_env_force("MIMALLOC_PURGE_DELAY", &v.to_string());
    }
    Ok(())
}

fn apply_system_allocator_profile(profile: &str) -> std::result::Result<(), String> {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        match profile {
            "low_memory" => set_env_force("MALLOC_ARENA_MAX", "2"),
            "balanced" => set_env_force("MALLOC_ARENA_MAX", "4"),
            "throughput" => set_env_force("MALLOC_ARENA_MAX", "8"),
            _ => {
                return Err(format!(
                    "Invalid memory_allocator.profile '{}': expected one of [low_memory, balanced, throughput]",
                    profile
                ));
            }
        }
    }
    #[cfg(not(all(target_os = "linux", target_env = "gnu")))]
    {
        match profile {
            "low_memory" | "balanced" | "throughput" => {}
            _ => {
                return Err(format!(
                    "Invalid memory_allocator.profile '{}': expected one of [low_memory, balanced, throughput]",
                    profile
                ));
            }
        }
    }
    Ok(())
}

fn choose_effective_policy(requested_policy: &str) -> std::result::Result<&'static str, String> {
    let compiled = detect_compiled_allocator_backend();
    if requested_policy == "auto" {
        return Ok(compiled);
    }
    if requested_policy != compiled {
        return Err(format!(
            "memory_allocator.policy '{}' does not match current compiled allocator '{}'",
            requested_policy, compiled
        ));
    }
    Ok(compiled)
}

pub fn configure_allocator_env_from_config(
    cli_config_path: Option<&str>,
    _app_dir: Option<&str>,
) -> std::result::Result<(), String> {
    let requested_path = if let Some(path) = cli_config_path {
        std::path::PathBuf::from(path)
    } else {
        yh_config_infra::utils::default_runtime_dir()?.join(yh_config_infra::DEFAULT_CONFIG_FILE)
    };
    let resolved_path = yh_config_infra::format::resolve_config_path(&requested_path)?;
    if !resolved_path.exists() {
        return Err(format!(
            "Allocator tuning config file not found at resolved path '{}'",
            resolved_path.display()
        ));
    }

    let content = match std::fs::read_to_string(&resolved_path) {
        Ok(v) => v,
        Err(err) => {
            return Err(format!(
                "Unable to read config for allocator tuning [{}]: {}",
                resolved_path.display(),
                err
            ));
        }
    };

    let format = yh_config_infra::format::ConfigFormat::from_path(&resolved_path)
        .ok_or_else(|| format!("Unsupported config file format: {}", resolved_path.display()))?;
    let value = yh_config_infra::format::parse_config_content(&content, format).map_err(|err| {
        format!(
            "Unable to parse allocator section from config [{}]: {}",
            resolved_path.display(),
            err
        )
    })?;
    let parsed: AllocatorConfigFile = serde_json::from_value(value).map_err(|err| {
        format!(
            "Unable to parse allocator section from config [{}]: {}",
            resolved_path.display(),
            err
        )
    })?;

    let Some(cfg) = parsed.memory_allocator else {
        return Err(format!(
            "Missing required memory_allocator section in config [{}]",
            resolved_path.display()
        ));
    };

    let Some(requested_policy) = read_policy(&cfg) else {
        return Err(format!(
            "Missing required memory_allocator.policy in config [{}]",
            resolved_path.display()
        ));
    };
    let Some(profile) = read_profile(&cfg) else {
        return Err(format!(
            "Missing required memory_allocator.profile in config [{}]",
            resolved_path.display()
        ));
    };
    let compiled = detect_compiled_allocator_backend();
    let effective_policy = choose_effective_policy(&requested_policy)?;
    yh_config_infra::utils::set_current_hardware_profile(&profile)?;

    match effective_policy {
        "jemalloc" => apply_jemalloc_profile(&profile, &cfg)?,
        "mimalloc" => apply_mimalloc_profile(&profile, &cfg)?,
        _ => apply_system_allocator_profile(&profile)?,
    };
    yh_config_infra::utils::set_allocator_runtime_state(compiled, effective_policy)?;

    let config_path = Path::new(&resolved_path).display().to_string();
    yh_console_log::yhlog(
        "info",
        &format!(
            "Allocator tuning applied. compiled='{}', policy='{}', profile='{}', config='{}'",
            compiled, effective_policy, profile, config_path
        ),
    );
    Ok(())
}
