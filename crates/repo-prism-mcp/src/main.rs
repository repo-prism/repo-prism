//! RepoPrism MCP Server。
//!
//! 通过 stdio 提供 JSON-RPC 2.0 服务，暴露只读 Git 工具。
//! 传输格式：newline-delimited JSON（每条消息一行）——MCP 的 stdio 传输约定。
//!
//! **安全边界**：本 crate 不直接调用 Git，只调用 `repo-prism-core`
//! （AGENTS.md 的目录职责表）。因此只读约束与 GUI / CLI 共用同一套实现。

use anyhow::Result;
use repo_prism_core::{ChangeAnalysis, Git, ImpactQuery, LineStats, RepoSet, MAX_PREVIEW_BYTES};
use serde_json::{json, Value};
use std::io::{self, BufRead, Write};
use std::sync::{Arc, OnceLock};

const PROTOCOL_VERSION: &str = "2024-11-05";
const SERVER_NAME: &str = "repoprism-mcp";
const SERVER_VERSION: &str = env!("CARGO_PKG_VERSION");

/// `commits` 工具的单次上限，与 CLI 的 `--limit` 保持一致。
const MAX_LIMIT: usize = 2000;

/// 跨请求复用的仓库会话表（TASK-019 / US-9）。
///
/// MCP 是被客户端拉起后**长期驻留**的进程，而此前每个请求都 `Git::open`
/// —— 每次都要付一次 `rev-parse`，且引用缓存（TASK-018）在请求结束就随实例丢掉。
///
/// 失效判据与桌面端**同一套**（引用内容指纹），因此不需要调用方声明「仓库变了」：
/// 客户端连着问同一个仓库时省掉重复的 `rev-parse`，仓库在两次调用之间被改动时
/// 缓存会自动失效。表有上限，所以长驻进程的内存不会随「问过的仓库数」无限增长。
fn sessions() -> &'static RepoSet {
    static SET: OnceLock<RepoSet> = OnceLock::new();
    SET.get_or_init(RepoSet::with_default_cap)
}

fn main() -> Result<()> {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = stdout.lock();

    for line in stdin.lock().lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        // 单条消息解析失败不应让服务退出：客户端可能发了非 JSON 的日志行。
        let msg: Value = match serde_json::from_str(&line) {
            Ok(v) => v,
            Err(_) => continue,
        };
        if let Some(resp) = handle(&msg) {
            serde_json::to_writer(&mut out, &resp)?;
            writeln!(&mut out)?;
            out.flush()?;
        }
    }
    Ok(())
}

fn handle(msg: &Value) -> Option<Value> {
    let method = msg.get("method")?.as_str()?;

    // 通知（无 id）不返回响应。`notifications/initialized` 走的就是这条路径。
    let id = msg.get("id")?.clone();
    let params = msg.get("params").cloned().unwrap_or(Value::Null);

    let result = match method {
        "initialize" => Ok(json!({
            "protocolVersion": PROTOCOL_VERSION,
            "capabilities": { "tools": {} },
            "serverInfo": {
                "name": SERVER_NAME,
                "version": SERVER_VERSION
            }
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tool_definitions() })),
        "tools/call" => call_tool(&params),
        other => Err(RpcError::method_not_found(other)),
    };

    Some(match result {
        Ok(r) => json!({ "jsonrpc": "2.0", "id": id, "result": r }),
        Err(e) => json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": { "code": e.code, "message": e.message }
        }),
    })
}

/// JSON-RPC 错误。用标准错误码，便于客户端按码分支处理。
struct RpcError {
    code: i32,
    message: String,
}

impl RpcError {
    fn method_not_found(method: &str) -> Self {
        Self {
            code: -32601,
            message: format!("Method not found: {method}"),
        }
    }

    fn invalid_params(message: impl Into<String>) -> Self {
        Self {
            code: -32602,
            message: message.into(),
        }
    }
}

fn tool_definitions() -> Value {
    json!([
        {
            "name": "repoprism_inspect",
            "description": "Read a local Git repository's read-only snapshot: HEAD, branches, tags, and change groups (conflicts / staged / unstaged). Never modifies the repository.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "Absolute path to a local Git repository" }
                },
                "required": ["path"]
            }
        },
        {
            "name": "repoprism_commits",
            "description": "Read a repository's commit history in read-only mode.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": { "type": "string" },
                    "limit": { "type": "integer", "default": 100, "minimum": 1, "maximum": 2000 },
                    "skip": { "type": "integer", "default": 0, "minimum": 0 }
                },
                "required": ["path"]
            }
        },
        {
            "name": "repoprism_detail",
            "description": "Read a single commit's detail: author, dates, message, changed files, and unified diff.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": { "type": "string" },
                    "sha": { "type": "string" }
                },
                "required": ["path", "sha"]
            }
        },
        {
            "name": "repoprism_analyze",
            "description": "Analyze a repository's uncommitted changes with a local rule engine. Returns risk findings grouped by severity plus a one-line summary. Fully local: no network calls, no model calls.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "Absolute path to a local Git repository" }
                },
                "required": ["path"]
            }
        },
        {
            "name": "repoprism_remote",
            "description": "Read a repository's origin remote as structured host / owner / repo / url. Returns null when the repository has no origin remote.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "Absolute path to a local Git repository" }
                },
                "required": ["path"]
            }
        },
        {
            "name": "repoprism_blob",
            "description": "Read a single file's content at a given revision, read-only. Returns its real size plus a kind: image (base64 payload), text, binary (hex dump), lfs_pointer (never fetched), or too_large (nothing was read). Set size_only to only measure the size and read no bytes at all.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "Absolute path to a local Git repository" },
                    "rev": { "type": "string", "default": "HEAD", "description": "Revision to read the file from" },
                    "file": { "type": "string", "description": "Path of the file inside the repository" },
                    "size_only": { "type": "boolean", "default": false, "description": "Only report the size; read no content (one subprocess)" }
                },
                "required": ["path", "file"]
            }
        },
        {
            "name": "repoprism_impact",
            "description": "Estimate change impact from local Git history: files that historically co-changed with the given paths. Read-only, local, no dependency graph. This is temporal co-change, NOT a semantic dependency graph — it does not answer call chains, type references, or interface dependencies, and does not detect missing dependencies.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "Absolute path to a local Git repository" },
                    "files": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "Changed file paths. If empty, the current uncommitted changes are used as query paths."
                    },
                    "window": { "type": "integer", "default": 200, "minimum": 1, "maximum": 500 },
                    "top": { "type": "integer", "default": 20, "minimum": 1, "maximum": 50 }
                },
                "required": ["path"]
            }
        },
        {
            "name": "repoprism_workspace",
            "description": "Read a repository's workspace state: worktrees, stashes, and in-progress operations (merge / rebase / cherry-pick / revert / bisect). Read-only. Use this when you need to know what is currently happening in the repository beyond the commit graph.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "Absolute path to a local Git repository" }
                },
                "required": ["path"]
            }
        },
        {
            "name": "repoprism_sessions",
            "description": "List the Git repositories currently open in this MCP server process's session cache. This is a process-private, in-memory view: it starts empty on restart and is not a global state. Takes no arguments and spawns no subprocess.",
            "inputSchema": {
                "type": "object",
                "properties": {},
                "required": []
            }
        },
        {
            "name": "repoprism_review_pack",
            "description": "One call returns the structured evidence needed to review a repository: current state, local risk analysis, change-impact estimate, and recent commits. Composed from other read-only tools — fully local, no network, no model calls. Never reads blob contents. Use max_chars to cap the response size; low-priority sections are dropped first and flagged in truncated_sections.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "Absolute path to a local Git repository" },
                    "max_chars": { "type": "integer", "default": 12000, "minimum": 1000, "maximum": 40000,
                        "description": "Budget for the packed text. Lower-priority sections are dropped first." },
                    "commits": { "type": "integer", "default": 5, "minimum": 0, "maximum": 50,
                        "description": "How many recent commits to include (lowest-priority section)." }
                },
                "required": ["path"]
            }
        },
        {
            "name": "repoprism_blame",
            "description": "Read per-line authorship (blame) for a file at a revision. Returns each line with its commit, author, and time. Read-only, one subprocess. Use this to understand who last changed specific lines.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "Absolute path to a local Git repository" },
                    "file": { "type": "string", "description": "Path of the file inside the repository" },
                    "rev": { "type": "string", "default": "HEAD", "description": "Revision to blame" }
                },
                "required": ["path", "file"]
            }
        },
        {
            "name": "repoprism_hotspots",
            "description": "Rank files by historical change frequency: commits, added/deleted lines, and last-active time. Read-only, one subprocess, derived from git log. This is change frequency, NOT a semantic dependency graph.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "Absolute path to a local Git repository" },
                    "limit": { "type": "integer", "default": 20, "minimum": 1, "maximum": 200,
                        "description": "Maximum number of hotspot files to return." }
                },
                "required": ["path"]
            }
        }
    ])
}

/// 按字符预算裁剪已渲染的 section。
///
/// 调用方传入的 section 顺序即优先级（高 → 低），超预算时从尾部开始丢弃，
/// 保证状态/风险这类关键证据优先保留。
///
/// - `sections`: 已按 REVIEW_SECTIONS 顺序排好的 (名称, JSON 值) 列表
/// - `max_chars`: 文本预算
///
/// 返回 (保留的 JSON 对象, 被丢弃的 section 名列表)。每个 section 要么完整保留、
/// 要么整个丢弃——绝不切半个对象，否则 Agent 拿到的是非法证据。
fn pack_with_budget(
    sections: Vec<(&'static str, Value)>,
    max_chars: usize,
) -> (Value, Vec<String>) {
    // 每个 section 单独序列化后的长度，作为累加预算的依据。
    let rendered: Vec<(&'static str, Value, usize)> = sections
        .into_iter()
        .map(|(name, value)| {
            let len = serde_json::to_string(&value)
                .map(|s| s.chars().count())
                .unwrap_or(0);
            (name, value, len)
        })
        .collect();

    // 按顺序贪心保留：只要加上这一个不超预算就留下。
    let mut kept: Vec<(&'static str, Value)> = Vec::new();
    let mut used = 0usize;
    let mut dropped = Vec::new();
    for (name, value, len) in rendered {
        if used + len <= max_chars {
            used += len;
            kept.push((name, value));
        } else {
            dropped.push(name.to_string());
        }
    }

    let mut obj = serde_json::Map::new();
    for (name, value) in kept {
        obj.insert(name.to_string(), value);
    }
    obj.insert("truncated".to_string(), json!(!dropped.is_empty()));
    obj.insert("truncated_sections".to_string(), json!(dropped));
    (Value::Object(obj), dropped)
}

fn call_tool(params: &Value) -> Result<Value, RpcError> {
    let name = params
        .get("name")
        .and_then(|v| v.as_str())
        .ok_or_else(|| RpcError::invalid_params("missing required string field: name"))?;
    let args = params.get("arguments").cloned().unwrap_or(json!({}));

    let text = match name {
        "repoprism_inspect" => {
            let path = arg_str(&args, "path")?;
            to_json_text(open(&path)?.snapshot().map_err(tool_failure)?)?
        }
        "repoprism_commits" => {
            let path = arg_str(&args, "path")?;
            let limit = args.get("limit").and_then(Value::as_u64).unwrap_or(100) as usize;
            let skip = args.get("skip").and_then(Value::as_u64).unwrap_or(0) as usize;
            to_json_text(
                open(&path)?
                    .commits(limit.clamp(1, MAX_LIMIT), skip)
                    .map_err(tool_failure)?,
            )?
        }
        "repoprism_detail" => {
            let path = arg_str(&args, "path")?;
            let sha = arg_str(&args, "sha")?;
            to_json_text(open(&path)?.commit_detail(&sha).map_err(tool_failure)?)?
        }
        "repoprism_analyze" => {
            let path = arg_str(&args, "path")?;
            let git = open(&path)?;
            let snapshot = git.snapshot().map_err(tool_failure)?;
            // 行数统计取不到就退化为纯路径规则，而不是让整个工具失败 ——
            // 「大量删除」这条规则少命中一次，比工具直接报错可接受得多。
            let stats = git
                .working_tree_stats()
                .unwrap_or_else(|_| LineStats::new());
            to_json_text(ChangeAnalysis::from_status_and_stats(
                &snapshot.status,
                &stats,
            ))?
        }
        "repoprism_remote" => {
            let path = arg_str(&args, "path")?;
            to_json_text(open(&path)?.remote_info().map_err(tool_failure)?)?
        }
        "repoprism_blob" => {
            let path = arg_str(&args, "path")?;
            let rev = args.get("rev").and_then(Value::as_str).unwrap_or("HEAD");
            let file = arg_str(&args, "file")?;
            let size_only = args
                .get("size_only")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let git = open(&path)?;
            if size_only {
                // 「先量后读」里「量」的那一半：一个字节都不读。
                let size = git
                    .blob_size(rev, &file)
                    .map_err(tool_failure)?
                    .ok_or_else(|| {
                        RpcError::invalid_params(format!(
                            "{rev}:{file} 在这个仓库里不存在（版本或路径不对）"
                        ))
                    })?;
                to_json_text(json!({
                    "rev": rev,
                    "path": file,
                    "size": size,
                    "preview_cap_bytes": MAX_PREVIEW_BYTES,
                }))?
            } else {
                to_json_text(git.blob_preview(rev, &file).map_err(tool_failure)?)?
            }
        }
        "repoprism_impact" => {
            let path = arg_str(&args, "path")?;
            let window = args.get("window").and_then(Value::as_u64).unwrap_or(200) as usize;
            let top = args.get("top").and_then(Value::as_u64).unwrap_or(20) as usize;
            let files: Vec<String> = args
                .get("files")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_str().map(String::from))
                        .collect()
                })
                .unwrap_or_default();
            let git = open(&path)?;
            // files 为空时退化为「当前未提交改动」作为查询路径，服务零参数调用。
            let query_paths = if files.is_empty() {
                let snapshot = git.snapshot().map_err(tool_failure)?;
                let mut paths = Vec::new();
                for group in [
                    &snapshot.status.conflicts,
                    &snapshot.status.staged,
                    &snapshot.status.unstaged,
                ] {
                    for change in group {
                        paths.push(change.path.clone());
                    }
                }
                paths
            } else {
                files
            };
            let q = ImpactQuery::validate(query_paths, window, top)
                .map_err(|e| RpcError::invalid_params(e.to_string()))?;
            to_json_text(git.impact(&q).map_err(tool_failure)?)?
        }
        "repoprism_workspace" => {
            let path = arg_str(&args, "path")?;
            to_json_text(open(&path)?.workspace().map_err(tool_failure)?)?
        }
        "repoprism_blame" => {
            let path = arg_str(&args, "path")?;
            let file = arg_str(&args, "file")?;
            let rev = args.get("rev").and_then(Value::as_str).unwrap_or("HEAD");
            to_json_text(open(&path)?.blame(rev, &file).map_err(tool_failure)?)?
        }
        "repoprism_hotspots" => {
            let path = arg_str(&args, "path")?;
            let limit = args.get("limit").and_then(Value::as_u64).unwrap_or(20) as usize;
            to_json_text(
                open(&path)?
                    .hotspots(limit.clamp(1, 200))
                    .map_err(tool_failure)?,
            )?
        }
        "repoprism_sessions" => {
            let set = sessions();
            to_json_text(json!({
                "open": set.roots().into_iter().map(|p| p.display().to_string()).collect::<Vec<_>>(),
                "count": set.len(),
                "cap": set.cap(),
                "scope": "process-private",
            }))?
        }
        "repoprism_review_pack" => {
            let path = arg_str(&args, "path")?;
            let max_chars = args
                .get("max_chars")
                .and_then(Value::as_u64)
                .unwrap_or(12000) as usize;
            let max_chars = max_chars.clamp(1000, 40000);
            let commit_count = args.get("commits").and_then(Value::as_u64).unwrap_or(5) as usize;
            let commit_count = commit_count.min(50);

            let git = open(&path)?;
            let snapshot = git.snapshot().map_err(tool_failure)?;

            // 风险分析（纯本地规则 + 行数统计），失败则退化为空分析，不让整包失败。
            let risks = {
                let stats = git
                    .working_tree_stats()
                    .unwrap_or_else(|_| LineStats::new());
                ChangeAnalysis::from_status_and_stats(&snapshot.status, &stats)
            };

            // 影响面：用当前未提交改动作为查询路径；无改动或失败都退化为 null section。
            let impact = {
                let mut paths = Vec::new();
                for group in [
                    &snapshot.status.conflicts,
                    &snapshot.status.staged,
                    &snapshot.status.unstaged,
                ] {
                    for change in group {
                        paths.push(change.path.clone());
                    }
                }
                if paths.is_empty() {
                    Value::Null
                } else {
                    ImpactQuery::validate(paths, 200, 20)
                        .ok()
                        .and_then(|q| git.impact(&q).ok())
                        .map(|r| serde_json::to_value(r).unwrap_or(Value::Null))
                        .unwrap_or(Value::Null)
                }
            };

            // 最近提交（最低优先级）。
            let commits = if commit_count == 0 {
                json!([])
            } else {
                serde_json::to_value(git.commits(commit_count, 0).unwrap_or_default())
                    .unwrap_or(json!([]))
            };

            let (packed, _) = pack_with_budget(
                vec![
                    (
                        "snapshot",
                        serde_json::to_value(&snapshot).unwrap_or(Value::Null),
                    ),
                    ("risks", serde_json::to_value(&risks).unwrap_or(Value::Null)),
                    ("impact", impact),
                    ("commits", commits),
                ],
                max_chars,
            );
            to_json_text(packed)?
        }
        other => return Err(RpcError::method_not_found(other)),
    };

    Ok(json!({
        "content": [{ "type": "text", "text": text }],
        "isError": false
    }))
}

/// 按 MCP 约定，工具结果要放在 `content[].text` 里，而 `text` **必须是字符串**，
/// 不能直接塞 JSON 对象——否则严格实现的客户端会拒收。
fn to_json_text<T: serde::Serialize>(value: T) -> Result<String, RpcError> {
    serde_json::to_string_pretty(&value).map_err(tool_failure)
}

/// 取仓库会话。`path` 不是仓库属参数问题，不是服务端内部错误。
///
/// 返回 `Arc<Git>` 而不是 `Git`：会话表持有同一个实例，请求只是借用它。
/// 借到的句柄在本次请求结束后即释放，但**表里的那份还在** —— 下一次请求
/// 命中同一个仓库时就不用再解析一遍仓库布局。
fn open(path: &str) -> Result<Arc<Git>, RpcError> {
    sessions()
        .open(path)
        .map_err(|e| RpcError::invalid_params(e.to_string()))
}

/// 工具执行失败。MCP 约定：工具级错误仍返回 `result`，但标记 `isError`。
fn tool_failure(e: impl std::fmt::Display) -> RpcError {
    RpcError::invalid_params(e.to_string())
}

fn arg_str(args: &Value, key: &str) -> Result<String, RpcError> {
    args.get(key)
        .and_then(Value::as_str)
        .map(String::from)
        .ok_or_else(|| RpcError::invalid_params(format!("missing required string argument: {key}")))
}
