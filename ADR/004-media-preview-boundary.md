# ADR-004: 音视频播放的只读边界

- **状态**：已接受并**已实现**（TASK-025，v0.7.0；边界定义 → 落地完成）
- **日期**：2026-11-29
- **决策者**：项目主导
- **关联**：`SPEC.md` US-3、`TASKS/patch/P-10-blob-preview.md`（先量后读边界的来源）、
  `scripts/read-only-guard.sh`、`SECURITY.md`

## 背景

US-3 的「音视频播放（`<video>` / `<audio>`）」在 SPEC 里标 `[待实现]`，理由是
「媒体预览与众进程/内存边界的冲突」。P-10 建立的边界是「读 blob 前先量大小，
超过 `MAX_PREVIEW_BYTES`（4 MiB）就 `too_large` 不读」——这对文本/image 预览成立，
但媒体文件普遍远大于 4 MiB：如果照搬，播放功能等于永远不可用；如果把上限
抬到几十 MiB 并把字节读进内存，则每次打开一个大视频都会吃掉成百 MiB 内存，
且把大对象经 IPC 序列化进前端，违反项目「流式、不整块读」的取向。

## 决策

**媒体播放走「临时文件 + file:// URL」路径，不扩大 blob 的内存读取上限。**

1. 新增 Tauri 命令 `stream_blob(rev, file)`：
   - 先调 `Git::blob_size(rev, file)` 量大小（1 次子进程），
     超过上限（`MEDIA_CAP_BYTES = 50 * 1024 * 1024`）直接返回 `too_large`，**不读任何字节**；
   - 在阈值内，用 `git cat-file blob` 把内容**流式写入系统临时目录**
     (`std::env::temp_dir()/repoprism-media-<sha256(rev+file)>/<basename>`)；
   - 返回该临时文件的 `file://` URL 与一个句柄给前端 `<video>` / `<audio>` 播放。
2. **临时文件在仓库之外**：路径取自 `std::env::temp_dir()`，绝不使用仓库内路径。
   只读扫描器只扫 Git 写动词，`std::fs::File::create` 不在其列——但本 ADR 明确
   「写临时文件」是被允许的唯一写操作，且其目标**永不是被查看的仓库**。
3. **用完即删**：窗口关闭、切换仓库、或下一次 `stream_blob` 覆盖同句柄时，
   删除对应临时目录；进程退出时清理全部。生命周期写在 Tauri 状态里。
4. **不进 core 的 `MAX_PREVIEW_BYTES` 路径**：媒体是桌面端独占能力，
   CLI / MCP 不暴露 `stream_blob`（它们没有 `file://` 的最终消费者）。
   core 只提供 `blob_size()`（已有）与一个 `write_blob_to(path)` 的流式写出函数。

## 为什么不用其他方案

| 方案 | 否决理由 |
|------|---------|
| 抬高 `MAX_PREVIEW_BYTES` 到 50 MiB，仍用 base64 payload | 整块读进内存 + IPC 序列化，大视频会吃掉数百 MiB 内存；违背流式取向 |
| 直接把仓库内的媒体文件路径交给前端 | 路径可能是 LFS 指针、或在工作树中不存在（只有历史版本）；且 `file://` 暴露绝对路径 |
| 起一个本地 HTTP 服务流式吐 blob | 引入回环服务与端口管理；出网面扩大（虽是回环），违背「唯一出网点是本地模型」的表述 |

## 验证要求（TASK-025 的验收出口）

- 用 ffmpeg 生成一个 1 秒测试视频 `git add` 进临时仓库，播放端到端跑通；
- 断言：临时文件写在 `temp_dir()` 而非仓库内；播放后仓库 `git status` 未变化；
  临时目录在切换/退出时被清理；
- 超过 50 MiB 的 blob 返回 `too_large` 且**不产生临时文件**（探针反证）；
- `read-only-guard.sh` 仍通过（写临时文件的代码不得触发扫描器）。

## 边界表（本 ADR 的不可让渡项）

- [x] 不把媒体字节读进内存（`std::io::copy` 按块从 git stdout 写到文件）
- [x] 临时文件不落在被查看的仓库内（`temp_dir()/repoprism-media-<sha256>/<basename>`）
- [x] 不用 base64 + 抬高预览上限的方案（`MAX_PREVIEW_BYTES` 仍是 4 MiB）
- [x] CLI / MCP 不暴露 `stream_blob`（只在 Tauri `generate_handler!` 注册）
- [x] 用完即删有自动化断言（`media.rs` 生命周期单测 + core 超限反证测试）

## 实现记录（v0.7.0）

| 位置 | 落点 |
|------|------|
| `crates/repo-prism-core/src/git.rs` | `MEDIA_CAP_BYTES = 50 MiB`、`BlobWrite`、`Git::write_blob_to()`：`-s` 后按块流式写盘，超限恰好 1 次子进程且不建文件 |
| `src-tauri/src/media.rs` | 扩展名分类、SHA-256 句柄、basename 净化、file URL 编码、`MediaCache` 生命周期（删旧 / 按仓库清 / 退出清） |
| `src-tauri/src/lib.rs` | `stream_blob` 命令：按文件动态授予 / 撤销 asset protocol scope；`close_repo` 与 `RunEvent::Exit` 清理 |
| `src-tauri/tauri.conf.json` | `app.security.assetProtocol.enable = true`（scope 初始为空，全部运行时逐个授予） |
| `src/lib/media.ts` / `BlobPreviewPanel.tsx` | 线格式严格解析；点「播放」才调用，超限显示「没有读取内容」 |

**验收出口**：`tests/media.rs` 用 ffmpeg 生成 1 秒 mpeg4 视频提交进临时仓库，
流式写出后由 ffprobe 确认为真实视频流；断言写出期间 `git status` 为空、超限只起
1 次子进程且目录不存在；`read-only-guard.sh` 全过。webview 内的实际解码需人工演示
（步骤见 `docs/EXPANSION-USER-MANUAL.md`），CI 不依赖 GUI 与本机解码器。
