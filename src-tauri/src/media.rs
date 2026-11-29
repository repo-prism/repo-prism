//! 媒体临时文件边界（TASK-025 / ADR-004）。
//!
//! 这一层不碰 Git：它只负责「文件写哪儿、什么时候删、浏览器怎么拿到它」。
//! 字节的流式写出在 core 的 `Git::write_blob_to`，本模块与 Tauri 命令层都不读内容。
//!
//! 三条不可让渡的边界（ADR-004）：
//! 1. 目标目录永远由 `std::env::temp_dir()` 派生，不会落在被查看的仓库里；
//! 2. 同一句柄再次播放先删旧文件，切换仓库 / 退出时按记录清理；
//! 3. 前端拿到的是本地文件 URL；asset protocol 的授权逐个文件动态授予、撤销，
//!    不用一个覆盖整个临时目录的静态 scope。

use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use url::Url;

/// 临时目录名前缀。诊断时一眼能认出哪些目录属于本应用。
pub const MEDIA_DIR_PREFIX: &str = "repoprism-media-";

/// 只有这两类扩展名会走播放路径；其它文件继续用既有的 blob 预览。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaKind {
    Video,
    Audio,
}

impl MediaKind {
    /// 根据**原始仓库路径**的扩展名给出 MIME。
    ///
    /// 参数用仓库里的名字而不是临时文件名：后者可能被清理成 ASCII 安全名，
    /// 但 MIME 必须反映作者写的真实扩展名。
    pub fn mime(self, file: &str) -> &'static str {
        let ext = Path::new(file)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        match (self, ext.as_str()) {
            (Self::Video, "webm") => "video/webm",
            (Self::Video, "ogv") => "video/ogg",
            (Self::Video, "mov") => "video/quicktime",
            (Self::Video, "avi") => "video/x-msvideo",
            (Self::Video, "mkv") => "video/x-matroska",
            (Self::Video, _) => "video/mp4",
            (Self::Audio, "wav") => "audio/wav",
            (Self::Audio, "ogg" | "opus") => "audio/ogg",
            (Self::Audio, "m4a") => "audio/mp4",
            (Self::Audio, "aac") => "audio/aac",
            (Self::Audio, "flac") => "audio/flac",
            (Self::Audio, _) => "audio/mpeg",
        }
    }
}

/// 扩展名分类。**不读文件内容**，只决定要不要走播放器。
///
/// 内容是否真是视频由 webview 的解码器裁决；这里认不出就退回普通预览，
/// 而不是把一个二进制乱塞进 `<video>`。
pub fn classify_media(file: &str) -> Option<MediaKind> {
    let ext = Path::new(file)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "mp4" | "m4v" | "webm" | "mov" | "ogv" | "avi" | "mkv" => Some(MediaKind::Video),
        "mp3" | "wav" | "ogg" | "opus" | "m4a" | "aac" | "flac" => Some(MediaKind::Audio),
        _ => None,
    }
}

/// 同一个 `rev` + `file` 复用同一个临时句柄。
///
/// 用 NUL 分隔而不是拼接：版本名理论上可以含冒号，直接拼会让两组不同输入
/// 落到同一个 key。结果固定 64 位小写十六进制，可直接当目录名。
pub fn cache_key(rev: &str, file: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(rev.as_bytes());
    hasher.update([0]);
    hasher.update(file.as_bytes());
    let digest = hasher.finalize();
    let mut out = String::with_capacity(64);
    for byte in digest {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

/// 临时目录下的文件名。只取 basename 并把非安全字符改写掉，
/// 防止仓库里的 `../../x` 之类路径逃出那一个临时目录。
pub fn safe_name(file: &str) -> String {
    let base = Path::new(file)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("blob");
    let mut name: String = base
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    name = name.trim_matches('.').to_string();
    if name.is_empty() {
        "blob".to_string()
    } else {
        name
    }
}

/// 给 webview 用的本地文件 URL。用标准库之外的 `url` crate 做百分号编码，
/// 因为中文文件名、空格、`#` 在 file URL 里都不能原样出现。
pub fn file_url(path: &Path) -> Option<String> {
    Url::from_file_path(path).ok().map(|url| url.to_string())
}

/// 一个已写出的文件的全部记账信息。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaEntry {
    pub key: String,
    /// 用户传入的仓库路径（可能与根不同，例如选了子目录）。
    pub repo: PathBuf,
    /// 解析后的仓库根。切换仓库时两个形状都要能命中。
    pub repo_root: PathBuf,
    pub rev: String,
    pub file: String,
    /// 只含这一个文件的目录；删除时整目录删，不留空壳。
    pub dir: PathBuf,
    pub path: PathBuf,
    pub size: u64,
}

/// 临时文件的生命周期账本。
///
/// `gate` 是给命令层用的串行锁：同一个 key 的两次 `stream_blob` 必须排队，
/// 否则「删旧 → 写新」会交错，旧文件可能残留在新文件写出之后。
#[derive(Debug, Default)]
pub struct MediaCache {
    entries: Mutex<HashMap<String, MediaEntry>>,
    gate: Mutex<()>,
}

impl MediaCache {
    pub fn new() -> Self {
        Self::default()
    }

    /// 串行化整个「删旧 → 量大小 → 写盘 → 入账」过程。
    pub fn gate(&self) -> MutexGuard<'_, ()> {
        self.gate.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// 删除同一句柄的旧文件，返回其路径供调用方撤销 asset scope 授权。
    pub fn evict(&self, key: &str) -> Option<PathBuf> {
        let entry = self
            .entries
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(key)?;
        let path = entry.path.clone();
        let _ = fs::remove_dir_all(&entry.dir);
        Some(path)
    }

    pub fn remember(&self, entry: MediaEntry) {
        self.entries
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(entry.key.clone(), entry);
    }

    /// 切换 / 关闭仓库时清掉它的全部媒体文件。
    pub fn clear_for_repo(&self, repo: &Path) -> Vec<PathBuf> {
        let mut entries = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        let mut removed = Vec::new();
        let keys: Vec<String> = entries
            .values()
            .filter(|entry| entry.repo == repo || entry.repo_root == repo)
            .map(|entry| entry.key.clone())
            .collect();
        for key in keys {
            if let Some(entry) = entries.remove(&key) {
                let path = entry.path.clone();
                let _ = fs::remove_dir_all(&entry.dir);
                removed.push(path);
            }
        }
        removed
    }

    /// 退出时清空。返回被删文件的路径，供调用方逐个撤销 asset scope。
    pub fn clear_all(&self) -> Vec<PathBuf> {
        let mut entries = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        let mut removed = Vec::new();
        for (_, entry) in entries.drain() {
            let path = entry.path.clone();
            let _ = fs::remove_dir_all(&entry.dir);
            removed.push(path);
        }
        removed
    }

    pub fn len(&self) -> usize {
        self.entries.lock().unwrap_or_else(|e| e.into_inner()).len()
    }
}

impl Drop for MediaCache {
    fn drop(&mut self) {
        // 正常退出由 RunEvent::Exit 显式清理；这里是兜底（例如 state 构造失败）。
        for (_, entry) in self
            .entries
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .drain()
        {
            let _ = fs::remove_dir_all(&entry.dir);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("repoprism-media-unit-{tag}-{nanos}"));
        fs::create_dir_all(&path).unwrap();
        path
    }

    fn entry(dir: &Path, key: &str, repo: &Path) -> MediaEntry {
        let path = dir.join("clip.mp4");
        fs::write(&path, b"video").unwrap();
        MediaEntry {
            key: key.to_string(),
            repo: repo.to_path_buf(),
            repo_root: repo.to_path_buf(),
            rev: "HEAD".to_string(),
            file: "assets/clip.mp4".to_string(),
            dir: dir.to_path_buf(),
            path,
            size: 5,
        }
    }

    #[test]
    fn classifies_only_playable_extensions() {
        assert_eq!(classify_media("a/clip.mp4"), Some(MediaKind::Video));
        assert_eq!(classify_media("a/song.MP3"), Some(MediaKind::Audio));
        assert_eq!(classify_media("a/doc.txt"), None);
        assert_eq!(MediaKind::Video.mime("x.webm"), "video/webm");
        assert_eq!(MediaKind::Audio.mime("x.m4a"), "audio/mp4");
    }

    #[test]
    fn key_is_stable_and_file_names_cannot_escape_the_dir() {
        assert_eq!(cache_key("HEAD", "a.mp4"), cache_key("HEAD", "a.mp4"));
        assert_ne!(cache_key("HEAD", "a.mp4"), cache_key("HEAD:b", "a.mp4"));
        assert_eq!(cache_key("HEAD", "a.mp4").len(), 64);
        assert_eq!(safe_name("../../etc/passwd"), "passwd");
        assert_eq!(safe_name("a/中文 clip.mp4"), "中文_clip.mp4");
        assert_eq!(safe_name("..."), "blob");
    }

    #[test]
    fn file_url_encodes_special_characters() {
        // 用系统临时目录作基准，保证在 Windows 上也是绝对路径（盘符 + 反斜杠）。
        // 只断言与平台无关的部分：scheme、空格与 # 的百分号编码。
        let path = std::env::temp_dir().join("repo prism").join("a#b.mp4");
        let url = file_url(&path).expect("file url");
        assert!(url.starts_with("file://"), "url={url}");
        assert!(url.contains("repo%20prism"), "url={url}");
        assert!(url.contains("a%23b.mp4"), "url={url}");
    }

    #[test]
    fn lifecycle_evicts_replaces_and_clears_by_repo() {
        let base = temp_dir("lifecycle");
        let repo_a = base.join("repo-a");
        let repo_b = base.join("repo-b");
        let dir_a = base.join("a");
        let dir_b = base.join("b");
        fs::create_dir_all(&dir_a).unwrap();
        fs::create_dir_all(&dir_b).unwrap();

        let cache = MediaCache::new();
        cache.remember(entry(&dir_a, "ka", &repo_a));
        cache.remember(entry(&dir_b, "kb", &repo_b));
        assert_eq!(cache.len(), 2);

        // 同一句柄再写：旧目录必须消失，scope 也能拿到旧路径去撤销授权。
        let old = cache.evict("ka").expect("old path");
        assert_eq!(old, dir_a.join("clip.mp4"));
        assert!(!dir_a.exists());
        assert_eq!(cache.len(), 1);

        let removed = cache.clear_for_repo(&repo_b);
        assert_eq!(removed, vec![dir_b.join("clip.mp4")]);
        assert!(!dir_b.exists());
        assert_eq!(cache.len(), 0);
        fs::remove_dir_all(&base).ok();
    }
}
