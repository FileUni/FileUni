mod auth;
mod file_ops;
mod meta;
mod nav;
mod transfer;
use crate::server::YhFtpServer;
use chrono::{Datelike, Utc};
use yh_filemanager_vfs_storage_hub::VfsFileInfo;
impl YhFtpServer {
    pub fn format_list_entry(&self, e: &VfsFileInfo, owner: &str) -> String {
        let mtime = match e.modified {
            Some(v) => v,
            None => Utc::now(),
        };
        let now = Utc::now();
        let time_str = if mtime.year() == now.year() {
            mtime.format("%b %d %H:%M")
        } else {
            mtime.format("%b %d  %Y")
        };
        let perms = if e.is_dir { "drwxr-xr-x" } else { "-rw-r--r--" };
        let hard_links = if e.is_dir { 2 } else { 1 };
        let group = "ftp";
        format!(
            "{:<10} {:>3} {:<8} {:<8} {:>10} {} {}\r\n",
            perms, hard_links, owner, group, e.size, time_str, e.name
        )
    }
}
