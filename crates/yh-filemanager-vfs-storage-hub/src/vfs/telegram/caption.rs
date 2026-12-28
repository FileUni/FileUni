use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartCaption {
    pub file_id: String,
    pub user_id: String,
    pub path: String,
    pub file_size: u64,
    pub file_sha256: String,
    pub part_index: u64,
    pub part_count: u64,
    pub part_size: u64,
    pub part_sha256: String,
}

pub fn build_caption(caption: &PartCaption) -> String {
    let file_name = caption
        .path
        .rsplit('/')
        .next()
        .filter(|name| !name.is_empty())
        .unwrap_or("file");
    format!(
        "FileUni Telegram storage\nFile: {file_name}\nPath: {}\nPart: {}/{}\nPart size: {} bytes\nPart SHA256: {}\nFile size: {} bytes\nFile SHA256: {}\nFileUni-Part: v1 file_id={} user_id={} path_b64={} file_size={} file_sha256={} index={} count={} part_size={} part_sha256={}",
        caption.path,
        caption.part_index + 1,
        caption.part_count,
        caption.part_size,
        caption.part_sha256,
        caption.file_size,
        caption.file_sha256,
        caption.file_id,
        caption.user_id,
        URL_SAFE_NO_PAD.encode(caption.path.as_bytes()),
        caption.file_size,
        caption.file_sha256,
        caption.part_index,
        caption.part_count,
        caption.part_size,
        caption.part_sha256,
    )
}

pub fn parse_caption(text: &str) -> Option<PartCaption> {
    let line = text
        .lines()
        .find(|line| line.starts_with("FileUni-Part: v1 "))?;
    let mut file_id = None;
    let mut user_id = None;
    let mut path = None;
    let mut file_size = None;
    let mut file_sha256 = None;
    let mut part_index = None;
    let mut part_count = None;
    let mut part_size = None;
    let mut part_sha256 = None;
    for token in line.trim_start_matches("FileUni-Part: v1 ").split_whitespace() {
        let (key, value) = token.split_once('=')?;
        match key {
            "file_id" => file_id = Some(value.to_string()),
            "user_id" => user_id = Some(value.to_string()),
            "path_b64" => {
                path = Some(String::from_utf8(URL_SAFE_NO_PAD.decode(value).ok()?).ok()?);
            }
            "file_size" => file_size = value.parse().ok(),
            "file_sha256" => file_sha256 = Some(value.to_string()),
            "index" => part_index = value.parse().ok(),
            "count" => part_count = value.parse().ok(),
            "part_size" => part_size = value.parse().ok(),
            "part_sha256" => part_sha256 = Some(value.to_string()),
            _ => {}
        }
    }
    Some(PartCaption {
        file_id: file_id?,
        user_id: user_id?,
        path: path?,
        file_size: file_size?,
        file_sha256: file_sha256?,
        part_index: part_index?,
        part_count: part_count?,
        part_size: part_size?,
        part_sha256: part_sha256?,
    })
}
