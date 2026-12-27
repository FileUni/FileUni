#[macro_export]
macro_rules! config_collect_bool {
    ($val:expr, $section:expr, $field:expr, $errors:expr) => {
        if $val.is_none() {
            $errors.push(format!(
                "[{}] {} is required (boolean true/false)",
                $section, $field
            ));
        }
    };
}


#[macro_export]
macro_rules! config_collect_gt_zero {
    ($val:expr, $section:expr, $field:expr, $errors:expr) => {
        match $val {
            Some(v) if v > 0 => {}
            Some(_) => $errors.push(format!("[{}] {} must be greater than 0", $section, $field)),
            None => $errors.push(format!(
                "[{}] {} is required (number > 0)",
                $section, $field
            )),
        }
    };
}


#[macro_export]
macro_rules! config_val_gt_zero {
    ($val:expr, $section:expr, $field:expr, $errors:expr) => {
        if $val <= 0 {
            $errors.push(format!("[{}] {} must be greater than 0", $section, $field));
        }
    };
}


#[macro_export]
macro_rules! config_collect_not_empty {
    ($val:expr, $section:expr, $field:expr, $errors:expr) => {
        match &$val {
            Some(s) if !s.trim().is_empty() => {}
            Some(_) => $errors.push(format!("[{}] {} cannot be empty", $section, $field)),
            None => $errors.push(format!("[{}] {} is required (string)", $section, $field)),
        }
    };
}


#[macro_export]
macro_rules! config_val_not_empty {
    ($val:expr, $section:expr, $field:expr, $errors:expr) => {
        if $val.trim().is_empty() {
            $errors.push(format!("[{}] {} cannot be empty", $section, $field));
        }
    };
}


#[macro_export]
macro_rules! config_check_not_empty {
    ($val:expr, $section:expr, $field:expr) => {
        let _ = $crate::config_require_str!($val, $section, $field);
    };
}


#[macro_export]
macro_rules! config_check_gt_zero {
    ($val:expr, $section:expr, $field:expr) => {
        let _ = $crate::config_require_copy!($val, $section, $field);
    };
}


#[macro_export]
macro_rules! config_get_field {
    ($val:expr, $section:expr, $field:expr) => {
        $val.as_ref()
            .ok_or_else(|| format!("[{}] {} is missing in runtime", $section, $field))
    };
}


#[macro_export]
macro_rules! config_get_field_clone {
    ($val:expr, $section:expr, $field:expr) => {
        $val.as_ref()
            .map(std::borrow::ToOwned::to_owned)
            .ok_or_else(|| format!("[{}] {} is missing in runtime", $section, $field))
    };
}


#[macro_export]
macro_rules! config_collect_range {
    ($val:expr, $section:expr, $field:expr, $min:expr, $max:expr, $errors:expr) => {
        match $val {
            Some(v) if ($min..=$max).contains(&v) => {}
            Some(_) => $errors.push(format!(
                "[{}] {} must be between {} and {}",
                $section, $field, $min, $max
            )),
            None => $errors.push(format!(
                "[{}] {} is required (range {} to {})",
                $section, $field, $min, $max
            )),
        }
    };
}


#[macro_export]
macro_rules! config_collect_secret_key {
    ($val:expr, $section:expr, $field:expr, $min_len:expr, $errors:expr) => {
        match &$val {
            Some(s) if AsRef::<str>::as_ref(s) == "<REDACTED>" => {}
            Some(s) if AsRef::<str>::as_ref(s).trim().len() >= $min_len => {}
            Some(_) => $errors.push(format!(
                "[{}] {} must be at least {} characters for security",
                $section, $field, $min_len
            )),
            None => $errors.push(format!(
                "[{}] {} is required (secure string)",
                $section, $field
            )),
        }
    };
}


#[macro_export]
macro_rules! config_collect_min_len {
    ($val:expr, $section:expr, $field:expr, $min_len:expr, $errors:expr) => {
        match &$val {
            Some(s) if AsRef::<str>::as_ref(s).trim().len() >= $min_len => {}
            Some(_) => $errors.push(format!(
                "[{}] {} must be at least {} characters",
                $section, $field, $min_len
            )),
            None => $errors.push(format!(
                "[{}] {} is required (min length {})",
                $section, $field, $min_len
            )),
        }
    };
}


#[macro_export]
macro_rules! config_collect_any {
    ($val:expr, $section:expr, $field:expr, $errors:expr) => {
        if $val.is_none() {
            $errors.push(format!(
                "[{}] {} is required (can be empty string \"\")",
                $section, $field
            ));
        }
    };
}


#[macro_export]
macro_rules! config_collect_not_empty_vec {
    ($val:expr, $section:expr, $field:expr, $errors:expr) => {
        match &$val {
            Some(v) if !v.is_empty() => {}
            Some(_) => $errors.push(format!("[{}] {} cannot be empty", $section, $field)),
            None => $errors.push(format!(
                "[{}] {} is required (non-empty list)",
                $section, $field
            )),
        }
    };
}


#[macro_export]
macro_rules! config_require {
    ($val:expr, $section:expr, $field:expr) => {
        match $val.as_ref() {
            Some(v) => v,
            None => {
                eprintln!(
                    "[FATAL] [{}] {} was not validated. Logic error.",
                    $section, $field
                );
                std::process::exit(78);
            }
        }
    };
}


#[macro_export]
macro_rules! config_require_copy {
    ($val:expr, $section:expr, $field:expr) => {
        match $val {
            Some(v) => v,
            None => {
                eprintln!(
                    "[FATAL] [{}] {} was not validated. Logic error.",
                    $section, $field
                );
                std::process::exit(78);
            }
        }
    };
}


#[macro_export]
macro_rules! config_require_clone {
    ($val:expr, $section:expr, $field:expr) => {
        match $val.as_ref().map(::std::clone::Clone::clone) {
            Some(v) => v,
            None => {
                eprintln!(
                    "[FATAL] [{}] {} was not validated. Logic error.",
                    $section, $field
                );
                std::process::exit(78);
            }
        }
    };
}


#[macro_export]
macro_rules! config_require_ref {
    ($val:expr, $section:expr, $field:expr) => {
        match $val.as_ref() {
            Some(v) => v,
            None => {
                eprintln!(
                    "[FATAL] [{}] {} was not validated. Logic error.",
                    $section, $field
                );
                std::process::exit(78);
            }
        }
    };
}


#[macro_export]
macro_rules! config_require_str {
    ($val:expr, $section:expr, $field:expr) => {
        match $val.as_deref() {
            Some(v) => v,
            None => {
                eprintln!(
                    "[FATAL] [{}] {} was not validated. Logic error.",
                    $section, $field
                );
                std::process::exit(78);
            }
        }
    };
}


#[macro_export]
macro_rules! config_require_manager {
    ($manager:expr, $crate_name:expr) => {
        match $manager {
            Some(m) => m,
            None => {
                eprintln!(
                    "[FATAL] [{}] ConfigManager not initialized. Logic error.",
                    $crate_name
                );
                std::process::exit(78);
            }
        }
    };
}


#[macro_export]
macro_rules! config_require_slice {
    ($val:expr, $section:expr, $field:expr) => {
        match $val.as_deref() {
            Some(v) => v,
            None => {
                eprintln!(
                    "[FATAL] [{}] {} was not validated. Logic error.",
                    $section, $field
                );
                std::process::exit(78);
            }
        }
    };
}


#[macro_export]
macro_rules! impl_config_manager_boilerplate {
    ($manager_struct:ident, $app_config_struct:ident, $static_name:ident, $init_fn:ident, $get_manager_fn:ident) => {
        pub static $static_name: $crate::once_cell::sync::OnceCell<
            ::std::sync::Arc<$manager_struct>,
        > = $crate::once_cell::sync::OnceCell::new();


        pub async fn $init_fn(config_path: &str) -> Result<(), Box<dyn ::std::error::Error>> {

            if $static_name.get().is_some() {
                return Ok(());
            }
            let manager = $manager_struct::new(config_path).await?;
            let manager_arc = ::std::sync::Arc::new(manager);
            let _ = $static_name.set(manager_arc);
            Ok(())
        }


        pub fn $get_manager_fn() -> Option<::std::sync::Arc<$manager_struct>> {
            $static_name.get().map(::std::sync::Arc::clone)
        }


        pub fn get_config_arc() -> Option<
            ::std::sync::Arc<$crate::tokio::sync::RwLock<::std::sync::Arc<$app_config_struct>>>,
        > {
            $static_name.get().map(|m| m.get_config_arc())
        }
    };
}
