//! 输入路径的预检与诊断（「预案」层）。
//!
//! `Git::open` 只知道「打不开」，不知道**为什么**打不开。用户看到的是一句
//! `not a git repository: ...`，既不知道自己贴的是远程地址，也不知道是路径
//! 拼错、是权限不足、还是本机 Git 太老 —— 于是同一类问题会被反复报上来。
//!
//! 本模块把「输入是什么」这件事在起 Git 子进程**之前**就分好类：远程地址、
//! 路径不存在、不是目录、权限不足、空输入。它只做文件系统判定，不联网、
//! 不改任何文件；仓库本身的判定仍由 [`crate::Git`] 完成。
//!
//! 最低 Git 版本的判定独立于此：不再依赖 2.31 的选项并不等于「任意老版本都行」，
//! `--absolute-git-dir` 从 2.13 起可用，低于它要给的是**警告**而不是拦截 ——
//! 能打开就先打开，降级方向永远是「少一条信息」，不是「不让用」。

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::process::Command;
use std::sync::OnceLock;

/// 我们能保证的最低 Git 版本。低于它只告警，不拦截。
pub const MIN_GIT_VERSION: &str = "2.13.0";

/// 输入路径的分类。serde tag 让桌面端直接收到 `{ kind: "not_found", ... }`。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PathProbe {
    /// 存在且是目录，可以交给 Git 解析（不代表一定是仓库）。
    Directory { path: String },
    /// 远程地址：本工具只读本地仓库，需要先 clone 到本地。
    RemoteUrl { input: String },
    /// 路径不存在（含拼错、相对路径基准不对）。
    NotFound { path: String },
    /// 存在但不是目录。
    NotADirectory { path: String },
    /// 权限不足，连元数据都读不到。
    PermissionDenied { path: String },
    /// 空输入。
    Empty,
    /// 其他文件系统错误。
    IoError { path: String, message: String },
}

impl PathProbe {
    /// 与 serde 的 `kind` 标签一致的名字，供直接序列化与前端分支判断共用。
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Directory { .. } => "directory",
            Self::RemoteUrl { .. } => "remote_url",
            Self::NotFound { .. } => "not_found",
            Self::NotADirectory { .. } => "not_a_directory",
            Self::PermissionDenied { .. } => "permission_denied",
            Self::Empty => "empty",
            Self::IoError { .. } => "io_error",
        }
    }

    /// 是否值得继续调用 Git。只有真实存在的目录才往下走。
    pub fn can_open(&self) -> bool {
        matches!(self, Self::Directory { .. })
    }

    /// 给用户看的短标题。
    pub fn title(&self) -> &'static str {
        match self {
            Self::Directory { .. } => "目录存在",
            Self::RemoteUrl { .. } => "这是远程地址",
            Self::NotFound { .. } => "找不到这个路径",
            Self::NotADirectory { .. } => "这不是文件夹",
            Self::PermissionDenied { .. } => "没有访问权限",
            Self::Empty => "还没有填写路径",
            Self::IoError { .. } => "读取路径时出错",
        }
    }

    /// 面向用户的中文说明。刻意不暴露原始的系统错误给普通用户。
    pub fn detail(&self) -> String {
        match self {
            Self::Directory { path } => format!("已找到目录：{path}"),
            Self::RemoteUrl { input } => {
                format!("RepoPrism 只读取本机上的仓库，不能直接打开远程地址：{input}")
            }
            Self::NotFound { path } => format!("本机上找不到路径：{path}"),
            Self::NotADirectory { path } => format!("这是一个文件，不是文件夹：{path}"),
            Self::PermissionDenied { path } => format!("系统拒绝读取这个目录：{path}"),
            Self::Empty => "路径是空的，请先选择一个仓库文件夹。".to_string(),
            Self::IoError { path, message } => format!("读取 {path} 时发生错误：{message}"),
        }
    }

    /// 下一步该做什么。
    pub fn hint(&self) -> &'static str {
        match self {
            Self::Directory { .. } => "正在检查它是否是 Git 仓库…",
            Self::RemoteUrl { .. } => {
                "请先把仓库 clone 到本地，再用「选择文件夹」打开 clone 出来的目录。"
            }
            Self::NotFound { .. } => "检查拼写，或用「选择文件夹」从磁盘上选一个目录。",
            Self::NotADirectory { .. } => "请选择包含 .git 的仓库文件夹，而不是里面的某个文件。",
            Self::PermissionDenied { .. } => "检查该目录的读取权限，或换一个有权限的位置。",
            Self::Empty => "点击「选择文件夹」，或直接粘贴仓库的本地路径。",
            Self::IoError { .. } => "确认磁盘已挂载、路径可访问后重试。",
        }
    }
}

/// 输入看起来是不是远程地址（URL 或 scp 风格）。
///
/// 只认带明确远程语法的形式：本地目录也可能叫 `demo.git`，那种情况交给
/// 文件系统判定，不误伤。
fn looks_like_remote(input: &str) -> bool {
    let lower = input.to_ascii_lowercase();
    if lower.contains("://") || lower.starts_with("git@") {
        return true;
    }
    // scp 风格：git@host:path 已被上面覆盖，这里还认 user@host:path。
    match lower.find('@') {
        Some(at) if at > 0 => lower[at + 1..].contains(':'),
        _ => false,
    }
}

/// 对输入做纯文件系统分类，**不启动 Git 子进程**。
pub fn classify_input_path(input: &str) -> PathProbe {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return PathProbe::Empty;
    }
    if looks_like_remote(trimmed) {
        return PathProbe::RemoteUrl {
            input: trimmed.to_string(),
        };
    }
    let path = PathBuf::from(trimmed);
    match std::fs::metadata(&path) {
        Ok(meta) if meta.is_dir() => PathProbe::Directory {
            path: trimmed.to_string(),
        },
        Ok(_) => PathProbe::NotADirectory {
            path: trimmed.to_string(),
        },
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => PathProbe::NotFound {
            path: trimmed.to_string(),
        },
        Err(err) if err.kind() == std::io::ErrorKind::PermissionDenied => {
            PathProbe::PermissionDenied {
                path: trimmed.to_string(),
            }
        }
        Err(err) => PathProbe::IoError {
            path: trimmed.to_string(),
            message: err.to_string(),
        },
    }
}

/// 本机 Git 运行时信息。进程内缓存一次，避免每次打开仓库都多起一个子进程。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GitRuntime {
    pub version: Option<String>,
    pub minimum_version: &'static str,
    pub meets_minimum: bool,
}

static GIT_RUNTIME: OnceLock<GitRuntime> = OnceLock::new();

/// 取本机 Git 版本。取不到不是错误：只让「诊断」显示未知，不阻止打开仓库。
pub fn git_runtime() -> &'static GitRuntime {
    GIT_RUNTIME.get_or_init(|| {
        let version = Command::new("git")
            .arg("--version")
            .output()
            .ok()
            .filter(|out| out.status.success())
            .and_then(|out| parse_git_version(&String::from_utf8_lossy(&out.stdout)));
        let meets_minimum = version
            .as_deref()
            .is_some_and(|v| version_at_least(v, MIN_GIT_VERSION));
        GitRuntime {
            version,
            minimum_version: MIN_GIT_VERSION,
            meets_minimum,
        }
    })
}

/// 从 `git version 2.43.0 (Apple Git-xxx)` 里取出 `2.43.0`。
pub fn parse_git_version(text: &str) -> Option<String> {
    text.split(|c: char| c.is_ascii_whitespace() || c == '(' || c == ')')
        .find(|token| {
            let mut parts = token.split('.');
            let first = parts.next().unwrap_or("");
            !first.is_empty()
                && first.chars().all(|c| c.is_ascii_digit())
                && parts.all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
        })
        .map(str::to_string)
}

/// 逐段比较版本号。缺的段按 0 处理，因此 `2.13` 等价于 `2.13.0`。
pub fn version_at_least(actual: &str, minimum: &str) -> bool {
    let actual: Vec<u64> = actual
        .split('.')
        .map(|part| part.parse().unwrap_or(0))
        .collect();
    let minimum: Vec<u64> = minimum
        .split('.')
        .map(|part| part.parse().unwrap_or(0))
        .collect();
    for (i, expected) in minimum.iter().enumerate() {
        let found = actual.get(i).copied().unwrap_or(0);
        if found != *expected {
            return found > *expected;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_remote_inputs() {
        for input in [
            "https://github.com/repo-prism/repo-prism.git",
            "git@github.com:repo-prism/repo-prism.git",
            "ssh://git@example.com/a/b.git",
            "file:///tmp/demo.git",
        ] {
            assert_eq!(
                classify_input_path(input),
                PathProbe::RemoteUrl {
                    input: input.to_string()
                },
                "远程地址必须被识别：{input}"
            );
        }
    }

    #[test]
    fn local_git_suffix_is_not_mistaken_for_remote() {
        // 本地目录名字以 .git 结尾是合法的，只有明确的远程语法才算远程。
        let probe = classify_input_path("demo.git");
        assert!(matches!(probe, PathProbe::NotFound { .. }) || probe.can_open());
    }

    #[test]
    fn empty_input_is_classified() {
        assert_eq!(classify_input_path("   "), PathProbe::Empty);
    }

    #[test]
    fn parses_git_version_from_vendor_banners() {
        assert_eq!(
            parse_git_version("git version 2.43.0\n"),
            Some("2.43.0".to_string())
        );
        assert_eq!(
            parse_git_version("git version 2.39.5 (Apple Git-154)"),
            Some("2.39.5".to_string())
        );
        assert_eq!(parse_git_version("command not found"), None);
    }

    #[test]
    fn version_gate_is_inclusive() {
        assert!(version_at_least("2.13.0", MIN_GIT_VERSION));
        assert!(version_at_least("2.31", MIN_GIT_VERSION));
        assert!(version_at_least("2.43.0", MIN_GIT_VERSION));
        assert!(!version_at_least("2.12.9", MIN_GIT_VERSION));
        assert!(!version_at_least("", MIN_GIT_VERSION));
    }

    #[test]
    fn hints_cover_every_kind() {
        let probes = [
            PathProbe::Directory {
                path: "/tmp".to_string(),
            },
            PathProbe::RemoteUrl {
                input: "https://example.com/a.git".to_string(),
            },
            PathProbe::NotFound {
                path: "/nope".to_string(),
            },
            PathProbe::NotADirectory {
                path: "/tmp/a".to_string(),
            },
            PathProbe::PermissionDenied {
                path: "/root".to_string(),
            },
            PathProbe::Empty,
            PathProbe::IoError {
                path: "/tmp".to_string(),
                message: "boom".to_string(),
            },
        ];
        for probe in probes {
            assert!(!probe.title().is_empty());
            assert!(!probe.detail().is_empty());
            assert!(!probe.hint().is_empty());
        }
    }

    #[test]
    fn serde_kind_matches_rust_kind() {
        // 前端拖放逻辑按 `kind === "not_a_directory"` 判断是否要退回父目录。
        // serde 的 snake_case 转换一旦改名，前端会静默失效 —— 这里钉住它。
        let probes = [
            PathProbe::Directory {
                path: "/tmp".to_string(),
            },
            PathProbe::RemoteUrl {
                input: "https://example.com/a.git".to_string(),
            },
            PathProbe::NotFound {
                path: "/nope".to_string(),
            },
            PathProbe::NotADirectory {
                path: "/tmp/a".to_string(),
            },
            PathProbe::PermissionDenied {
                path: "/root".to_string(),
            },
            PathProbe::Empty,
            PathProbe::IoError {
                path: "/tmp".to_string(),
                message: "boom".to_string(),
            },
        ];
        for probe in probes {
            let expected = probe.kind();
            let value = serde_json::to_value(&probe).expect("PathProbe 必须可序列化");
            assert_eq!(
                value["kind"], expected,
                "serde 的 kind 标签必须与 Rust 侧一致：{expected}"
            );
        }
    }
}
