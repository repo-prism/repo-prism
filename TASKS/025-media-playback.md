# TASK-025: 音视频播放（US-3 遗留）

**状态**：✅ 已完成（2026-11-29，v0.7.0）
**关联**：施工图第三批（排最后）、`SPEC.md` US-3、`ADR/004-media-preview-boundary.md`

## 目标

把 US-3 最后一条 `[待实现]`（`<video>` / `<audio>` 播放）落地，同时**不破坏**
P-10 建立的「先量后读」边界与项目的只读承诺。

## 关键决策（ADR-004）

1. **不抬高 `MAX_PREVIEW_BYTES`**：媒体不用内存 + base64 IPC 那条路。
2. **流式写临时文件**：`Git::write_blob_to()` 把 `cat-file blob` 的 stdout 按块写到
   `temp_dir()` 下独立目录；超限（50 MiB）只起一次 `-s` 子进程，一个字节都不读、
   目标文件也不创建。
3. **桌面端独占**：Tauri 注册 `stream_blob`，CLI / MCP 不暴露；asset protocol scope
   按文件动态授予 / 撤销，不用覆盖整个临时目录的静态白名单。
4. **用完即删**：同句柄重播、切换 / 关闭仓库、进程退出都会删目录并撤销授权。

## 改动清单

| 文件 | 内容 |
|------|------|
| `crates/repo-prism-core/src/git.rs` | `MEDIA_CAP_BYTES`、`BlobWrite`、`write_blob_to()` |
| `crates/repo-prism-core/tests/media.rs` | 字节往返、超限反证、缺失版本、ffmpeg 真视频 + ffprobe |
| `src-tauri/src/media.rs` | 扩展名分类、SHA-256 句柄、安全 basename、file URL、`MediaCache` 生命周期（含单测） |
| `src-tauri/src/lib.rs` | `stream_blob`、`close_repo` 清理、`RunEvent::Exit` 清理、诊断字段 |
| `src-tauri/tauri.conf.json` / `Cargo.toml` | 启用 asset protocol（`protocol-asset`），新增 sha2/url 依赖 |
| `src/lib/media.ts` / `api.ts` / `BlobPreviewPanel.tsx` / `App.css` | 严格解析、按需播放按钮、超限提示、播放器样式 |
| 文档 | `SPEC.md`、`README.md`、`ROADMAP.md`、`SECURITY.md`、`ADR/004`、`CHANGELOG.md`、用户手册 |

## 验收（全绿）

- `cargo test --workspace` / `clippy -D warnings` / Windows 交叉 clippy：通过
- `pnpm typecheck/lint/test(183)/build`：通过；命令名门禁 21/21
- `read-only-guard.sh`：通过（写临时文件的代码不在 core 的 Git 白名单扫描里触发）
- ffmpeg 1 秒 mpeg4 视频提交进临时仓库 → 流式写出 → ffprobe 确认 video stream；
  写出期间仓库 `git status` 为空；超过上限无临时文件、spawn 仅 +1
- webview 实际解码需在桌面端人工演示（见 `docs/EXPANSION-USER-MANUAL.md`）
