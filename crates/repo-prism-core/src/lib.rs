//! RepoPrism core — Git 只读读取层。
//!
//! **唯一允许调用 Git 的 crate。**
//! 所有 Git 调用必须通过 `git::Git`，且只允许白名单内的只读命令。

pub mod analysis;
pub mod git;
pub mod impact;
pub mod model;
pub mod pathprobe;
pub mod sessions;
pub mod summarizer;

mod diffparse;

pub use analysis::{
    ChangeAnalysis, ChangeFacts, ChangeGroup, NoopSummarizer, Risk, RiskCounts, RiskLevel,
    Summarizer,
};
pub use git::{BlobWrite, Git, MAX_PREVIEW_BYTES, MEDIA_CAP_BYTES};
pub use impact::{
    ImpactQuery, ImpactReport, Neighbor, DEFAULT_TOP, DEFAULT_WINDOW, MAX_PATHS, MAX_SAMPLE_SHAS,
    MAX_TOP, MAX_WINDOW,
};
pub use model::*;
pub use pathprobe::{
    classify_input_path, git_runtime, parse_git_version, version_at_least, GitRuntime, PathProbe,
    MIN_GIT_VERSION,
};
pub use sessions::{RepoSet, DEFAULT_CAP};
pub use summarizer::{
    build_changes_prompt, build_commit_prompt, OllamaConfig, OllamaSummarizer, DEFAULT_ENDPOINT,
    DEFAULT_MODEL, DEFAULT_TIMEOUT_SECS, MAX_TIMEOUT_SECS,
};
