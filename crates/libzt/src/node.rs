/*
 * Copyright (c)2013-2021 ZeroTier, Inc.
 *
 * Use of this software is governed by the Business Source License included
 * in the LICENSE.TXT file in the project's root directory.
 *
 * Change Date: 2026-01-01
 *
 * On the date above, in accordance with the Business Source License, use
 * of this software will be governed by version 2.0 of the Apache License.
 */
/****/

#![allow(non_upper_case_globals)]
#![allow(non_camel_case_types)]
#![allow(non_snake_case)]
#![allow(unused_variables)]

include!(concat!(env!("OUT_DIR"), "/libzt.rs"));

use std::ffi::{c_void, CStr, CString};
use std::net::{AddrParseError, IpAddr};
use std::str::FromStr;

extern "C" fn native_event_handler(_msg: *mut c_void) {
}

pub struct ZeroTierNode {
    // TODO
}

pub struct ZeroTierIdentityPair {
    pub public_key: String,
    pub secret_key: String,
    pub node_id: String,
}

fn parse_identity_pair(pair: &str) -> Result<ZeroTierIdentityPair, String> {
    let fields: Vec<&str> = pair.trim().split(':').collect();
    if fields.len() != 4 {
        return Err("libzt returned an invalid identity pair format".to_string());
    }

    let node_id = fields[0].trim();
    let identity_type = fields[1].trim();
    let public_component = fields[2].trim();
    let private_component = fields[3].trim();

    if node_id.len() != 10
        || identity_type.is_empty()
        || public_component.is_empty()
        || private_component.is_empty()
    {
        return Err("libzt returned an invalid identity pair format".to_string());
    }

    Ok(ZeroTierIdentityPair {
        public_key: format!("{}:{}:{}", node_id, identity_type, public_component),
        secret_key: format!(
            "{}:{}:{}:{}",
            node_id, identity_type, public_component, private_component
        ),
        node_id: node_id.to_string(),
    })
}

impl ZeroTierNode {
    pub fn init_set_event_handler(&self, user_event_handler: impl Fn(i16) -> ()) -> i32 {
        unsafe {
            return zts_init_set_event_handler(Some(native_event_handler));
        }
    }

    pub fn init_set_port(&self, port: u16) -> i32 {
        unsafe {
            return zts_init_set_port(port);
        }
    }

    pub fn init_from_storage(&self, storage_path: &str) -> i32 {
        unsafe {
            // This is a false-positive by the linter
            // See: https://github.com/rust-lang/rust/issues/78691
            #[allow(dangling_pointers_from_temporaries)]
            return zts_init_from_storage(CString::new(storage_path).unwrap().as_ptr());
        }
    }

    pub fn start(&self) -> i32 {
        unsafe {
            return zts_node_start();
        }
    }

    pub fn stop(&self) -> i32 {
        unsafe {
            return zts_node_stop();
        }
    }

    pub fn free(&self) -> i32 {
        unsafe {
            return zts_node_free();
        }
    }

    pub fn net_join(&self, net_id: u64) -> i32 {
        unsafe {
            return zts_net_join(net_id);
        }
    }

    pub fn net_leave(&self, net_id: u64) -> i32 {
        unsafe {
            return zts_net_leave(net_id);
        }
    }

    pub fn net_transport_is_ready(&self, net_id: u64) -> bool {
        unsafe {
            return zts_net_transport_is_ready(net_id) == 1;
        }
    }

    pub fn is_online(&self) -> bool {
        unsafe {
            return zts_node_is_online() == 1;
        }
    }

    pub fn id(&self) -> u64 {
        unsafe {
            return zts_node_get_id();
        }
    }

    pub fn delay(&self, interval_ms: u64) -> () {
        unsafe { zts_util_delay(interval_ms) }
    }

    pub fn addr_get(&self, net_id: u64) -> Result<IpAddr, AddrParseError> {
        unsafe {
            let mut v = vec![0; (ZTS_INET6_ADDRSTRLEN as usize) + 1];
            let ptr = v.as_mut_ptr() as *mut i8;
            zts_addr_get_str(net_id, ZTS_AF_INET, ptr, ZTS_INET6_ADDRSTRLEN);
            let c_str = CStr::from_ptr(ptr);
            return IpAddr::from_str(&c_str.to_string_lossy().into_owned());
        }
    }
}

pub fn generate_keypair() -> Result<ZeroTierIdentityPair, String> {
    unsafe {
        let mut key = vec![0_i8; ZTS_ID_STR_BUF_LEN as usize];
        let mut key_buf_len = ZTS_ID_STR_BUF_LEN;
        let result = zts_id_new(key.as_mut_ptr(), &mut key_buf_len);
        if result != 0 {
            return Err(format!("libzt zts_id_new failed with code {}", result));
        }

        let c_str = CStr::from_ptr(key.as_ptr());
        let pair = c_str.to_string_lossy().into_owned();
        if pair.trim().is_empty() {
            return Err("libzt returned an empty identity pair".to_string());
        }
        let valid = zts_id_pair_is_valid(key.as_ptr(), ZTS_ID_STR_BUF_LEN);
        if valid != 1 {
            return Err("libzt generated an identity pair that failed validation".to_string());
        }
        parse_identity_pair(&pair)
    }
}

#[cfg(test)]
mod tests {
    use super::parse_identity_pair;

    #[test]
    fn parse_identity_pair_returns_public_and_secret_identities() {
        let pair =
            "8056c2e21c:0:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef:abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789";
        let parsed = parse_identity_pair(pair).expect("pair should parse");
        assert_eq!(
            parsed.public_key,
            "8056c2e21c:0:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
        );
        assert_eq!(parsed.secret_key, pair);
        assert_eq!(parsed.node_id, "8056c2e21c");
    }
}
