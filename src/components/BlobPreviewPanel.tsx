import { useEffect, useState } from "react";
import { type BlobPreview, getBlobPreview, type MediaStreamResult, streamBlob } from "../lib/api";
import { formatBytes } from "../lib/format";
import { mediaKindForPath } from "../lib/media";
import type { Target } from "../lib/preview";
import { blobDataUrl, kindLabel, previewNotice } from "../lib/preview";

interface Props {
  repoPath: string;
  /** 变更文件的显示路径（用于标题）。 */
  path: string;
  /** 旧版本所在的版本与路径；新增文件为 `null`。 */
  before: Target | null;
  /** 新版本所在的版本与路径；删除文件为 `null`。 */
  after: Target | null;
  onClose: () => void;
}

/**
 * blob 内容预览（US-3，补丁 P-10）。
 *
 * **只在被挂载时才读内容** —— 这是 SPEC 里「不在 diff 里自动预览」的落点：
 * 读取要起 1–2 次子进程，而且读的是真实字节，绝不能跟着首屏一起发生。
 *
 * 两块并排（旧 / 新）是「图片对比」的形态；只有一侧时不做对比。
 */
export function BlobPreviewPanel({ repoPath, path, before, after, onClose }: Props) {
  const [beforeView, setBeforeView] = useState<BlobPreview | null>(null);
  const [afterView, setAfterView] = useState<BlobPreview | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  // 依赖写成基本类型而不是对象：调用方每次渲染都会新建 `Target`，
  // 直接依赖对象会让这个 effect 无限重跑。
  const beforeRev = before?.rev ?? null;
  const beforePath = before?.path ?? null;
  const afterRev = after?.rev ?? null;
  const afterPath = after?.path ?? null;

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    setError(null);
    setBeforeView(null);
    setAfterView(null);

    (async () => {
      try {
        const [old, next] = await Promise.all([
          beforeRev && beforePath
            ? getBlobPreview(repoPath, beforeRev, beforePath)
            : Promise.resolve(null),
          afterRev && afterPath
            ? getBlobPreview(repoPath, afterRev, afterPath)
            : Promise.resolve(null),
        ]);
        if (cancelled) return;
        setBeforeView(old);
        setAfterView(next);
      } catch (e) {
        if (!cancelled) setError(String(e));
      } finally {
        if (!cancelled) setLoading(false);
      }
    })();

    return () => {
      cancelled = true;
    };
  }, [repoPath, beforeRev, beforePath, afterRev, afterPath]);

  const shown = afterView ?? beforeView;
  const both = beforeView !== null && afterView !== null;

  return (
    <div className="preview-card">
      <div className="preview-header">
        <h3 title={path}>{path}</h3>
        <button type="button" className="ghost" onClick={onClose}>
          关闭
        </button>
      </div>

      {loading && <div className="preview-note">读取内容…</div>}
      {error && <div className="preview-note error">{error}</div>}

      {!loading && !error && shown && (
        <>
          <div className="preview-meta">
            <span className="tag">{kindLabel(shown.kind)}</span>
            <span className="muted">{formatBytes(shown.size)}</span>
            {shown.kind.kind === "lfs_pointer" && (
              <span className="muted" title={shown.kind.oid}>
                指向 {formatBytes(shown.kind.size)}
              </span>
            )}
          </div>

          {previewNotice(shown) && <div className="preview-notice">{previewNotice(shown)}</div>}

          {both ? (
            <div className="preview-pair">
              <BlobFigure
                label="旧"
                preview={beforeView}
                repoPath={repoPath}
                rev={beforeRev}
                filePath={beforePath}
              />
              <BlobFigure
                label="新"
                preview={afterView}
                repoPath={repoPath}
                rev={afterRev}
                filePath={afterPath}
              />
            </div>
          ) : (
            <BlobFigure
              label={beforeView ? "旧" : "新"}
              preview={shown}
              repoPath={repoPath}
              rev={beforeView ? beforeRev : afterRev}
              filePath={beforeView ? beforePath : afterPath}
            />
          )}
        </>
      )}
    </div>
  );
}

/** 一个版本的内容。图片用 `<img>`，文本与转储用 `<pre>`（文本节点，不解析标记）。 */
function BlobFigure({
  label,
  preview,
  repoPath,
  rev,
  filePath,
}: {
  label: string;
  preview: BlobPreview | null;
  repoPath: string;
  rev: string | null;
  filePath: string | null;
}) {
  if (!preview) return null;
  const url = blobDataUrl(preview);
  const playable =
    rev !== null && filePath !== null && preview.kind.kind !== "lfs_pointer"
      ? mediaKindForPath(filePath)
      : null;

  return (
    <figure className="preview-figure">
      <figcaption>{label}</figcaption>
      {url && <img src={url} alt={`${label} 版本`} />}
      {preview.text !== null && <pre className="preview-text">{preview.text}</pre>}
      {preview.hex !== null && !playable && <pre className="preview-hex">{preview.hex}</pre>}
      {playable && rev && filePath && (
        <MediaPlayer repoPath={repoPath} rev={rev} filePath={filePath} kind={playable} />
      )}
      {!url && preview.text === null && preview.hex === null && !playable && (
        <div className="preview-note">这一版没有可显示的内容</div>
      )}
    </figure>
  );
}

/**
 * 音视频按需播放（TASK-025 / ADR-004）。
 *
 * **必须点一下才准备**：`stream_blob` 会起子进程并把内容写进系统临时目录，
 * 绝不跟着提交详情自动发生。媒体字节不进 IPC，webview 通过 asset:// 直接读临时文件。
 */
function MediaPlayer({
  repoPath,
  rev,
  filePath,
  kind,
}: {
  repoPath: string;
  rev: string;
  filePath: string;
  kind: "video" | "audio";
}) {
  const [result, setResult] = useState<MediaStreamResult | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function prepare() {
    setBusy(true);
    setError(null);
    try {
      setResult(await streamBlob(repoPath, rev, filePath));
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="media-player">
      <button type="button" className="ghost" onClick={prepare} disabled={busy}>
        {busy
          ? "准备中…"
          : result?.status === "ready"
            ? "重新载入"
            : kind === "video"
              ? "播放视频"
              : "播放音频"}
      </button>
      {error && <div className="preview-note error">{error}</div>}
      {result?.status === "too_large" && (
        <div className="preview-note">
          这个文件超过 {formatBytes(result.limit)}，内容没有被读取，因此无法播放（只取了大小：
          {formatBytes(result.size)}）。
        </div>
      )}
      {result?.status === "ready" && result.assetUrl && (
        <>
          {kind === "video" ? (
            <video className="media-frame" controls preload="metadata" src={result.assetUrl}>
              <track kind="captions" />
            </video>
          ) : (
            <audio className="media-frame" controls preload="metadata" src={result.assetUrl}>
              <track kind="captions" />
            </audio>
          )}
          <div className="preview-note" title={result.fileUrl ?? undefined}>
            临时文件位于系统临时目录，仓库未被修改；切换仓库或退出时自动清理。
          </div>
        </>
      )}
    </div>
  );
}
