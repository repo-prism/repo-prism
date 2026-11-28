/**
 * 逐行归属面板（TASK-022）。
 *
 * 独立的按需面板：输入仓库内的文件路径 + 版本，点「查看归属」才调用
 * `get_blame`（一次子进程）。不进快照路径，符合「值几次进程」的判据。
 */
import { useState } from "react";
import { type BlameEntry, getBlame } from "../lib/api";
import "./BlamePanel.css";

interface Props {
  repoPath: string;
  onClose: () => void;
}

export function BlamePanel({ repoPath, onClose }: Props) {
  const [file, setFile] = useState("");
  const [rev, setRev] = useState("HEAD");
  const [entries, setEntries] = useState<BlameEntry[] | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function load() {
    const trimmed = file.trim();
    if (!trimmed) {
      setError("请填写仓库内的文件路径");
      return;
    }
    setLoading(true);
    setError(null);
    setEntries(null);
    try {
      setEntries(await getBlame(repoPath, rev.trim() || "HEAD", trimmed));
    } catch (e) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  }

  return (
    <div className="blame-panel" role="dialog" aria-label="逐行归属">
      <div className="blame-head">
        <strong>逐行归属</strong>
        <button type="button" className="icon-btn" onClick={onClose} aria-label="关闭">
          ×
        </button>
      </div>
      <div className="blame-controls">
        <input
          value={file}
          onChange={(e) => setFile(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter") void load();
          }}
          placeholder="仓库内路径，如 src/main.rs"
          aria-label="文件路径"
        />
        <input
          value={rev}
          onChange={(e) => setRev(e.target.value)}
          placeholder="HEAD"
          aria-label="版本"
          className="blame-rev"
        />
        <button type="button" onClick={() => void load()} disabled={loading}>
          {loading ? "读取中…" : "查看归属"}
        </button>
      </div>
      {error && <div className="blame-error">{error}</div>}
      {entries !== null && entries.length === 0 && (
        <div className="blame-empty">该文件在此版本没有逐行归属信息。</div>
      )}
      {entries && entries.length > 0 && (
        <div className="blame-lines">
          {entries.map((e) => (
            <div className="blame-line" key={e.line}>
              <span className="blame-no">{e.line}</span>
              <span className="blame-sha" title={e.commit}>
                {e.short_commit}
              </span>
              <span className="blame-author" title={e.author_mail}>
                {e.author}
              </span>
              <code className="blame-text">{e.text || " "}</code>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
