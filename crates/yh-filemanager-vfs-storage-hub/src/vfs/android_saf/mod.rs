mod backend;
mod core;
mod deleter;
mod jni;
mod lister;
mod reader;
mod writer;

pub use backend::AndroidSafBuilder as AndroidSaf;

pub(super) const ANDROID_SAF_SCHEME: &str = "android_saf";
pub(super) const ANDROID_SAF_MIME_DIR: &str = "vnd.android.document/directory";
