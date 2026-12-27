extern crate bindgen;

use std::env;
use std::path::{Path, PathBuf};

fn main() {
    println!("cargo:rerun-if-env-changed=LIBZT_LIB_DIR");
    println!("cargo:rerun-if-env-changed=LIBZT_INCLUDE_DIR");
    println!("cargo:rerun-if-changed=src/include/ZeroTierSockets.h");

    if let Ok(lib_dir) = env::var("LIBZT_LIB_DIR") {
        println!("cargo:rustc-link-search=native={}", lib_dir);
    }
    println!("cargo:rustc-link-lib=static=zt");
    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    match target_os.as_str() {
        "linux" | "android" | "freebsd" => {
            println!("cargo:rustc-link-lib=dylib=stdc++");
        }
        "macos" | "ios" => {
            println!("cargo:rustc-link-lib=dylib=c++");
        }
        _ => {}
    }

    let header_path = env::var("LIBZT_INCLUDE_DIR")
        .ok()
        .map(PathBuf::from)
        .map(|dir| dir.join("ZeroTierSockets.h"))
        .filter(|path| path.exists())
        .unwrap_or_else(|| Path::new("src/include/ZeroTierSockets.h").to_path_buf());

    let bindings = bindgen::Builder::default()
        .header(
            header_path
                .to_str()
                .expect("libzt header path is not valid UTF-8"),
        )
        .parse_callbacks(Box::new(bindgen::CargoCallbacks))
        .allowlist_function("zts_init_set_event_handler")
        .allowlist_function("zts_init_set_port")
        .allowlist_function("zts_init_from_storage")
        .allowlist_function("zts_node_start")
        .allowlist_function("zts_node_stop")
        .allowlist_function("zts_node_free")
        .allowlist_function("zts_net_join")
        .allowlist_function("zts_net_leave")
        .allowlist_function("zts_net_transport_is_ready")
        .allowlist_function("zts_node_is_online")
        .allowlist_function("zts_node_get_id")
        .allowlist_function("zts_node_get_id_pair")
        .allowlist_function("zts_util_delay")
        .allowlist_function("zts_addr_get_str")
        .allowlist_function("zts_id_new")
        .allowlist_function("zts_id_pair_is_valid")
        .allowlist_function("zts_bsd_socket")
        .allowlist_function("zts_bsd_accept")
        .allowlist_function("zts_bsd_recv")
        .allowlist_function("zts_bsd_recvfrom")
        .allowlist_function("zts_bsd_recvmsg")
        .allowlist_function("zts_bsd_write")
        .allowlist_function("zts_bsd_sendmsg")
        .allowlist_function("zts_bsd_setsockopt")
        .allowlist_function("zts_bsd_getsockopt")
        .allowlist_function("zts_bsd_shutdown")
        .allowlist_function("zts_bsd_getpeername")
        .allowlist_function("zts_bsd_getsockname")
        .allowlist_function("zts_bsd_listen")
        .allowlist_function("zts_bind")
        .allowlist_function("zts_connect")
        .allowlist_function("zts_set_reuse_addr")
        .allowlist_function("zts_set_no_delay")
        .allowlist_function("zts_get_no_delay")
        .allowlist_function("zts_set_blocking")
        .allowlist_function("zts_get_last_socket_error")
        .allowlist_var("ZTS_AF_INET")
        .allowlist_var("ZTS_AF_INET6")
        .allowlist_var("ZTS_INET6_ADDRSTRLEN")
        .allowlist_var("ZTS_ID_STR_BUF_LEN")
        .allowlist_var("ZTS_SOCK_STREAM")
        .allowlist_var("ZTS_SOL_SOCKET")
        .allowlist_var("ZTS_SO_RCVTIMEO")
        .allowlist_var("ZTS_SO_SNDTIMEO")
        .allowlist_var("ZTS_IPPROTO_IP")
        .allowlist_var("ZTS_IPPROTO_IPV6")
        .allowlist_var("ZTS_IP_TTL")
        .allowlist_var("ZTS_IPV6_V6ONLY")
        .allowlist_var("ZTS_MSG_PEEK")
        .allowlist_var("ZTS_SHUT_RD")
        .allowlist_var("ZTS_SHUT_WR")
        .allowlist_var("ZTS_SHUT_RDWR")
        .allowlist_type("zts_sockaddr")
        .allowlist_type("zts_sockaddr_storage")
        .allowlist_type("zts_sockaddr_in")
        .allowlist_type("zts_sockaddr_in6")
        .allowlist_type("zts_in_addr")
        .allowlist_type("zts_in6_addr")
        .allowlist_type("zts_msghdr")
        .allowlist_type("zts_iovec")
        .allowlist_type("zts_timeval")
        .allowlist_type("zts_socklen_t")
        .allowlist_type("zts_sa_family_t")
        .allowlist_type("zts_in_port_t")
        .default_enum_style(bindgen::EnumVariation::ModuleConsts)
        .anon_fields_prefix("__bindgen_anon_")
        .generate_comments(false)
        .layout_tests(false)
        .generate()
        .expect("Unable to generate bindings");

    let out_path = PathBuf::from(env::var("OUT_DIR").unwrap());
    bindings
        .write_to_file(out_path.join("libzt.rs"))
        .expect("Couldn't write bindings!");
}
