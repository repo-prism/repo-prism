use repo_prism_core::{
    build_commit_prompt, classify_input_path, git_runtime, BlameEntry, BlobPreview, BlobWrite,
    ChangeAnalysis, CommitDetail, CommitInfo, Diff, Git, Hotspot, LineStats, OllamaConfig,
    OllamaSummarizer, PathProbe, RemoteInfo, RepoSet, RepoSnapshot, Summarizer, WorkspaceInfo,
    DEFAULT_ENDPOINT, DEFAULT_MODEL, DEFAULT_TIMEOUT_SECS, MEDIA_CAP_BYTES, MIN_GIT_VERSION,
};
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Manager, RunEvent, State};

mod media;

// ---------------------------------------------------------------------------
// 只读仓库命令
// ---------------------------------------------------------------------------
// TASK-018 让所有命令共用**一个**仓库会话；TASK-019（US-9）把它换成
// **一张**按已解析仓库根索引的会话表（`RepoSet`），于是可以同时打开多个仓库。
//
// 收益与 TASK-018 同源：单个命令内部只会读一次引用映射，引用缓存的价值
// **完全在命令之间**。表现在，则这份收益对每个已打开的仓库各成立一次，
// 而且切回刚才那个仓库不必重新付一次 `rev-parse`。
//
// 边界（都写在 core 的 `sessions` 模块文档里，这里不重复）：
// - 表**有上限**（默认 8），超出按最久未用淘汰；淘汰只丢缓存，不丢正确性
// - 命令在表锁之外执行：表只负责交出 `Arc<Git>`，不同仓库的命令因此不互相阻塞
// - 「关闭」连别名一起清，是真的放掉，不是从界面上隐藏

/// 在 `path` 所在仓库的会话上执行一次只读读操作。
///
/// 对错误类型泛化，是为了不必为本文件新增一条 `anyhow` 依赖边：
/// core 的公开方法返回 `anyhow::Result`，而这里只需要 `Display`。
/// 本项目的依赖面是**刻意收窄**的（`ADR/002` 第四节），不为几行便利加边。
fn with_git<T, E: std::fmt::Display>(
    state: &State<'_, AppState>,
    path: &str,
    f: impl FnOnce(&Git) -> Result<T, E>,
) -> Result<T, String> {
    let git = state.repos.open(path).map_err(|e| e.to_string())?;
    f(&git).map_err(|e| e.to_string())
}

// ---------------------------------------------------------------------------
// 打开前的预检与环境诊断（「预案」层）
// ---------------------------------------------------------------------------

/// 预检结果。前端据此给出可操作的提示，而不是把 Git 的原始回显丢给用户。
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct PathAssessment {
    kind: String,
    title: String,
    detail: String,
    hint: String,
    can_open: bool,
    resolved_path: Option<String>,
    warning: Option<String>,
    git_version: Option<String>,
    minimum_git_version: &'static str,
}

impl PathAssessment {
    fn from_probe(probe: PathProbe) -> Self {
        Self {
            kind: probe.kind().to_string(),
            title: probe.title().to_string(),
            detail: probe.detail(),
            hint: probe.hint().to_string(),
            can_open: probe.can_open(),
            resolved_path: None,
            warning: None,
            git_version: git_runtime().version.clone(),
            minimum_git_version: MIN_GIT_VERSION,
        }
    }
}

/// 打开之前先看一眼输入。远程地址、路径拼错、权限问题在这里就被挡住；
/// 真正的仓库判定复用会话表，因此随后 `inspect_repo` 不必再解析一次。
#[tauri::command]
fn probe_repo_path(path: String, state: State<'_, AppState>) -> PathAssessment {
    let mut result = PathAssessment::from_probe(classify_input_path(&path));
    if !result.can_open {
        return result;
    }

    let runtime = git_runtime();
    if runtime.version.is_none() {
        result.kind = "git_missing".to_string();
        result.title = "找不到 Git".to_string();
        result.detail = "本机没有找到可执行的 git，无法读取仓库。".to_string();
        result.hint = "请安装 Git，并确认它已加入 PATH；安装后重启 RepoPrism。".to_string();
        result.can_open = false;
        return result;
    }
    if !runtime.meets_minimum {
        result.warning = Some(format!(
            "本机 Git {} 低于推荐的最低版本 {}；已启用兼容模式，部分信息可能缺失。",
            runtime.version.as_deref().unwrap_or("未知"),
            MIN_GIT_VERSION
        ));
    }

    match state.repos.open(&path) {
        Ok(git) => {
            result.resolved_path = Some(git.path().to_string_lossy().to_string());
        }
        Err(err) => {
            let message = err.to_string();
            if message.contains("not a git repository") {
                result.kind = "not_a_repository".to_string();
                result.title = "这个文件夹不是 Git 仓库".to_string();
                result.detail = format!("Git 无法在这里找到仓库元数据：{message}");
                result.hint = "请选择包含 .git 的仓库根目录；仓库内的子文件夹也可以。".to_string();
            } else {
                result.kind = "git_error".to_string();
                result.title = "读取仓库信息失败".to_string();
                result.detail = message;
                result.hint =
                    "确认该目录可读取后重试；若问题持续，请看设置里的环境诊断。".to_string();
            }
            result.can_open = false;
        }
    }
    result
}

/// 环境诊断。给设置面板的「自检」用，用户截图报障时也能一眼看出版本问题。
#[tauri::command]
fn get_diagnostics(state: State<'_, AppState>) -> serde_json::Value {
    let runtime = git_runtime();
    serde_json::json!({
        "gitVersion": runtime.version,
        "minimumGitVersion": MIN_GIT_VERSION,
        "gitOk": runtime.meets_minimum,
        "platform": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
        "openRepos": state.repos.len(),
        "repoCap": state.repos.cap(),
        "mediaFiles": state.media.len(),
    })
}

/// 当前打开的仓库根，供界面画切换条。
///
/// 只给路径、不给分支名之类要看仓库才知道的字段 —— 那是**另一个子进程**，
/// 而界面切换条只需要一个名字，路径的最后一段就够了（前端 `repoDisplayName`）。
#[tauri::command]
fn list_open_repos(state: State<'_, AppState>) -> Vec<String> {
    state
        .repos
        .roots()
        .iter()
        .map(|p| p.to_string_lossy().to_string())
        .collect()
}

/// 关掉一个仓库的会话。返回是否确实关掉了一个。
///
/// 同时清掉该仓库的媒体临时文件（ADR-004「切换仓库即清理」），并撤销
/// asset protocol 对那些文件的逐个授权。
#[tauri::command]
fn close_repo(path: String, state: State<'_, AppState>, app: AppHandle) -> bool {
    let root = state
        .repos
        .open(&path)
        .ok()
        .map(|git| git.path().to_path_buf());
    let closed = state.repos.close(&path);
    let mut files = state.media.clear_for_repo(std::path::Path::new(&path));
    if let Some(root) = root {
        files.extend(state.media.clear_for_repo(&root));
    }
    for file in files {
        let _ = app.asset_protocol_scope().forbid_file(&file);
    }
    closed
}

#[tauri::command]
fn inspect_repo(path: String, state: State<'_, AppState>) -> Result<RepoSnapshot, String> {
    with_git(&state, &path, Git::snapshot)
}

#[tauri::command]
fn get_commits(
    path: String,
    limit: Option<usize>,
    skip: Option<usize>,
    state: State<'_, AppState>,
) -> Result<Vec<CommitInfo>, String> {
    let limit = limit.unwrap_or(200).min(2000);
    let skip = skip.unwrap_or(0);
    with_git(&state, &path, |git| git.commits(limit, skip))
}

#[tauri::command]
fn get_commit_detail(
    path: String,
    sha: String,
    state: State<'_, AppState>,
) -> Result<CommitDetail, String> {
    with_git(&state, &path, |git| git.commit_detail(&sha))
}

#[tauri::command]
fn get_commit_diff(path: String, sha: String, state: State<'_, AppState>) -> Result<Diff, String> {
    with_git(&state, &path, |git| git.commit_diff(&sha))
}

/// 任意两点之间的 Diff。`from` / `to` 皆为空时为「工作区 vs 索引」。
#[tauri::command]
fn get_diff(
    path: String,
    from: Option<String>,
    to: Option<String>,
    state: State<'_, AppState>,
) -> Result<Diff, String> {
    with_git(&state, &path, |git| {
        git.diff(from.as_deref(), to.as_deref())
    })
}

/// 未提交改动的本地风险分析（US-7 的本地部分）。
///
/// 行数统计单独取一次：`snapshot()` 不带它，而「大量删除」这条规则需要。
/// 取不到行数时**退化为纯路径规则**而不是让整个分析失败 —— 少一条规则命中
/// 是可接受的降级，整个面板报错不可接受。
#[tauri::command]
fn analyze_changes(path: String, state: State<'_, AppState>) -> Result<ChangeAnalysis, String> {
    with_git(&state, &path, analyze)
}

/// `origin` remote 的结构化信息（US-8）。没有 remote 时是 `null`，不是错误。
#[tauri::command]
fn get_remote_info(path: String, state: State<'_, AppState>) -> Result<Option<RemoteInfo>, String> {
    with_git(&state, &path, |git| git.remote_info())
}

/// blob 内容预览（US-3，补丁 P-10）。
///
/// 这是全项目**唯一**会读取 blob 字节的入口。它不进首屏路径：
/// 只有用户点开某个文件时才调用（SPEC「不在 diff 里自动预览」）。
/// 读取前会先 `cat-file -s` 看大小，超过上限就一个字节都不读。
#[tauri::command]
fn get_blob_preview(
    path: String,
    rev: String,
    file_path: String,
    state: State<'_, AppState>,
) -> Result<BlobPreview, String> {
    with_git(&state, &path, |git| git.blob_preview(&rev, &file_path))
}

/// 音视频播放的返回值（TASK-025 / ADR-004）。
///
/// `ready` 时前端拿到 `fileUrl`（给 ADR 描述的路径）与 `assetUrl`
/// （webview 真正加载的地址）；`too_large` 时没有 URL，只有真实大小。
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct MediaStreamResult {
    status: &'static str,
    size: u64,
    limit: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    file_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    asset_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    kind: Option<media::MediaKind>,
    #[serde(skip_serializing_if = "Option::is_none")]
    mime: Option<String>,
}

/// 把一个音视频 blob 流式写到**系统临时目录**，返回可播放的本地 URL。
///
/// 这是全项目唯一会创建文件的命令。它写的是 `temp_dir()` 下的独立目录，
/// 永不写进被观察的仓库；大小闸门在 core 里先量后读，超限连文件都不建。
/// CLI / MCP 不注册、不转发这条命令（ADR-004 的硬边界）。
#[tauri::command]
fn stream_blob(
    path: String,
    rev: String,
    file: String,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<MediaStreamResult, String> {
    let kind = media::classify_media(&file)
        .ok_or_else(|| "这个文件的扩展名不是可播放的音视频格式".to_string())?;
    let mime = kind.mime(&file).to_string();

    // 同一句柄的两次请求排队：删旧 → 量大小 → 写盘 → 入账不能被打断。
    let _gate = state.media.gate();
    let key = media::cache_key(&rev, &file);
    if let Some(old) = state.media.evict(&key) {
        let _ = app.asset_protocol_scope().forbid_file(&old);
    }

    let dir = std::env::temp_dir().join(format!("{}{}", media::MEDIA_DIR_PREFIX, key));
    let target = dir.join(media::safe_name(&file));
    let git = state
        .repos
        .open(&path)
        .map_err(|e| format!("打开仓库失败：{e}"))?;

    let written = git.write_blob_to(&rev, &file, &target, MEDIA_CAP_BYTES);
    let written = match written {
        Ok(value) => value,
        Err(err) => {
            let _ = fs::remove_dir_all(&dir);
            return Err(err.to_string());
        }
    };

    let size = written.size();
    if matches!(written, BlobWrite::TooLarge { .. }) {
        // 超限反证：目录都不该留下。
        let _ = fs::remove_dir_all(&dir);
        return Ok(MediaStreamResult {
            status: "too_large",
            size,
            limit: MEDIA_CAP_BYTES,
            file_url: None,
            asset_url: None,
            kind: None,
            mime: None,
        });
    }

    app.asset_protocol_scope()
        .allow_file(&target)
        .map_err(|e| format!("无法授权本地媒体文件：{e}"))?;
    let file_url = media::file_url(&target)
        .ok_or_else(|| "无法把这个临时文件转换成 file:// 地址".to_string())?;
    // 前端用 convertFileSrc 生成同样的 asset:// 地址；这里也返回一份，
    // 便于诊断面板与手册直接核对两端是否一致。
    let asset_url = app
        .get_webview_window("main")
        .ok_or_else(|| "找不到主窗口，无法生成媒体地址".to_string())?
        .convert_file_src(&target, None)
        .map_err(|e| e.to_string())?;

    state.media.remember(media::MediaEntry {
        key,
        repo: PathBuf::from(&path),
        repo_root: git.path().to_path_buf(),
        rev: rev.clone(),
        file: file.clone(),
        dir,
        path: target,
        size,
    });

    Ok(MediaStreamResult {
        status: "ready",
        size,
        limit: MEDIA_CAP_BYTES,
        file_url: Some(file_url),
        asset_url: Some(asset_url),
        kind: Some(kind),
        mime: Some(mime),
    })
}

/// 工作树与 stash 列表（US-1，补丁 P-09）。
///
/// **与快照分开的一次调用**：这两项各要一次子进程，而快照的次数是一条被门禁
/// 钉住的契约。前端只在需要时调它，因此「不展开这两块」就不付这个成本。
#[tauri::command]
fn get_workspace(path: String, state: State<'_, AppState>) -> Result<WorkspaceInfo, String> {
    with_git(&state, &path, Git::workspace)
}

/// 逐行归属（TASK-022）。与 workspace 同属「按需命令」：一次子进程，
/// 前端只在用户点开 blame 面板时才调，不进快照路径。
#[tauri::command]
fn get_blame(
    path: String,
    rev: String,
    file_path: String,
    state: State<'_, AppState>,
) -> Result<Vec<BlameEntry>, String> {
    with_git(&state, &path, |git| git.blame(&rev, &file_path))
}

/// 文件热度（TASK-023）。同样是一次子进程的按需命令，不进快照路径。
#[tauri::command]
fn get_hotspots(
    path: String,
    limit: usize,
    state: State<'_, AppState>,
) -> Result<Vec<Hotspot>, String> {
    with_git(&state, &path, |git| git.hotspots(limit))
}

fn analyze(git: &Git) -> Result<ChangeAnalysis, String> {
    let snapshot = git.snapshot().map_err(|e| e.to_string())?;
    let stats = git
        .working_tree_stats()
        .unwrap_or_else(|_| LineStats::new());
    Ok(ChangeAnalysis::from_status_and_stats(
        &snapshot.status,
        &stats,
    ))
}

// ---------------------------------------------------------------------------
// AI 设置（TASK-013）
// ---------------------------------------------------------------------------

/// 前端「AI 设置」面板读写的数据。
///
/// `#[serde(default)]` 让旧版本写下的、缺字段的配置文件仍能读出来。
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
struct AiSettings {
    #[serde(default)]
    enabled: bool,
    #[serde(default = "default_endpoint")]
    endpoint: String,
    #[serde(default = "default_model")]
    model: String,
}

fn default_endpoint() -> String {
    DEFAULT_ENDPOINT.to_string()
}

fn default_model() -> String {
    DEFAULT_MODEL.to_string()
}

impl Default for AiSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            endpoint: default_endpoint(),
            model: default_model(),
        }
    }
}

struct AppState {
    ai: Mutex<AiSettings>,
    /// 同时打开的仓库会话（TASK-018 建会话，TASK-019 把它变成一张表）。
    ///
    /// 用 `Arc` 是因为 Tauri 的托管状态要求 `Send + Sync + 'static`；
    /// `RepoSet` 自身已经是 `Send + Sync`（内部一把锁），包一层只是为了让
    /// 命令里拿到的是引用而不是克隆。
    repos: Arc<RepoSet>,
    /// 媒体临时文件的生命周期账本（ADR-004）。
    media: Arc<media::MediaCache>,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            ai: Mutex::new(load_settings()),
            repos: Arc::new(RepoSet::with_default_cap()),
            media: Arc::new(media::MediaCache::new()),
        }
    }
}

/// 设置文件位置：`<系统配置目录>/RepoPrism/ai-settings.json`。
///
/// **这不是对仓库的写操作**：只读宪法约束的是被观察的仓库，应用自己的配置
/// 落在用户配置目录，与被打开的仓库无关。
fn settings_path() -> Option<PathBuf> {
    dirs::config_dir().map(|dir| dir.join("RepoPrism").join("ai-settings.json"))
}

/// 读设置。任何失败都回默认值（默认关闭）—— 设置文件坏了不该让应用起不来。
fn load_settings() -> AiSettings {
    let Some(path) = settings_path() else {
        return AiSettings::default();
    };
    let Ok(raw) = std::fs::read_to_string(&path) else {
        return AiSettings::default();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

fn save_settings(settings: &AiSettings) -> Result<(), String> {
    let path = settings_path()
        .ok_or_else(|| "this system has no writable config directory".to_string())?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
    }
    let raw = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
    std::fs::write(&path, raw).map_err(|e| format!("cannot write {}: {e}", path.display()))
}

/// 由已存设置构造摘要器。构造即校验，因此这里的 `Err` 就是「endpoint 不合法」。
fn summarizer_for(settings: &AiSettings) -> Result<OllamaSummarizer, String> {
    OllamaSummarizer::new(OllamaConfig {
        endpoint: settings.endpoint.clone(),
        model: settings.model.clone(),
        timeout_secs: DEFAULT_TIMEOUT_SECS,
    })
}

fn current_settings(state: &State<'_, AppState>) -> Result<AiSettings, String> {
    state
        .ai
        .lock()
        .map(|guard| guard.clone())
        .map_err(|_| "AI settings are unavailable: the lock was poisoned".to_string())
}

#[tauri::command]
fn get_ai_settings(state: State<'_, AppState>) -> Result<AiSettings, String> {
    current_settings(&state)
}

/// 保存设置。**先校验再落盘再入内存** —— 允许存下一个非法 endpoint，
/// 等于允许用户绕开唯一那道出网闸门。
#[tauri::command]
fn set_ai_settings(settings: AiSettings, state: State<'_, AppState>) -> Result<(), String> {
    summarizer_for(&settings)?;
    save_settings(&settings)?;
    let mut guard = state
        .ai
        .lock()
        .map_err(|_| "AI settings are unavailable: the lock was poisoned".to_string())?;
    *guard = settings;
    Ok(())
}

/// 探活本地模型服务，顺带返回已安装的模型名供输入框候选。
///
/// **只测不存**：入参是面板里当前填的值。否则「测试连接」会悄悄把配置写盘，
/// 用户点了取消也回不去。
#[tauri::command]
fn test_ai_connection(settings: AiSettings) -> Result<Vec<String>, String> {
    summarizer_for(&settings)?.list_models()
}

/// 用本地模型给未提交改动写摘要。未启用时返回 `None`，前端据此不渲染摘要条。
#[tauri::command]
fn summarize_changes(path: String, state: State<'_, AppState>) -> Result<Option<String>, String> {
    let settings = current_settings(&state)?;
    if !settings.enabled {
        return Ok(None);
    }
    let analysis = with_git(&state, &path, analyze)?;
    if analysis.total_files == 0 {
        return Ok(Some("工作区干净，没有可总结的改动。".to_string()));
    }
    Ok(summarizer_for(&settings)?.summarize(&analysis))
}

/// 用本地模型分析单个提交。
#[tauri::command]
fn summarize_commit(
    path: String,
    sha: String,
    state: State<'_, AppState>,
) -> Result<Option<String>, String> {
    let settings = current_settings(&state)?;
    if !settings.enabled {
        return Ok(None);
    }
    let detail = with_git(&state, &path, |git| git.commit_detail(&sha))?;
    let files: Vec<String> = detail.files.iter().map(|f| f.path.clone()).collect();
    let prompt = build_commit_prompt(&detail.info.subject, detail.info.body.as_deref(), &files);
    Ok(summarizer_for(&settings)?.generate(&prompt))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            probe_repo_path,
            get_diagnostics,
            inspect_repo,
            get_commits,
            get_commit_detail,
            get_commit_diff,
            get_diff,
            analyze_changes,
            get_remote_info,
            get_workspace,
            get_blame,
            get_hotspots,
            get_blob_preview,
            stream_blob,
            list_open_repos,
            close_repo,
            get_ai_settings,
            set_ai_settings,
            test_ai_connection,
            summarize_changes,
            summarize_commit
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application");

    // 进程退出 / 最后一个窗口关闭时清空媒体临时文件，并逐个撤销 asset scope。
    // 只删本应用登记的目录（ADR-004），不碰用户仓库里的任何文件。
    app.run(|app, event| {
        if matches!(event, RunEvent::Exit) {
            let files = app.state::<AppState>().media.clear_all();
            for file in files {
                let _ = app.asset_protocol_scope().forbid_file(&file);
            }
        }
    });
}
