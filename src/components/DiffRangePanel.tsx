/**
 * 跨提交 / 跨分支 Diff 面板（TASK-024）。
 *
 * 复用 core 已有的 `Git::diff(from, to)` 与 Tauri `get_diff`，本卡只做接线：
 * 用户输入两个 ref（分支 / 标签 / SHA，留空代表工作区），点「比较」取 diff，
 * 复用现有 `DiffView` 的并排 / 统一渲染。不新增 core 算法，不改 diff() 的子进程数。
 */
import { useState } from "react";
import { type Diff, getDiff } from "../lib/api";
import { DiffView } from "./DiffView";
import "./DiffRangePanel.css";

interface Props {
  repoPath: string;
  onClose: () => void;
}

export function DiffRangePanel({ repoPath, onClose }: Props) {
  const [from, setFrom] = useState("");
  const [to, setTo] = useState("");
  const [diff, setDiff] = useState<Diff | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function compare() {
    setLoading(true);
    setError(null);
    setDiff(null);
    try {
      // 空串转 undefined → getDiff 传 null → 后端按「工作区 vs 索引」处理。
      setDiff(await getDiff(repoPath, from.trim() || undefined, to.trim() || undefined));
    } catch (e) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  }

  return (
    <div className="diffrange-panel" role="dialog" aria-label="跨提交比较">
      <div className="diffrange-head">
        <strong>比较差异</strong>
        <span className="diffrange-note">留空代表工作区</span>
        <button type="button" className="icon-btn" onClick={onClose} aria-label="关闭">
          ×
        </button>
      </div>
      <div className="diffrange-controls">
        <input
          value={from}
          onChange={(e) => setFrom(e.target.value)}
          placeholder="起点：分支 / 标签 / SHA"
          aria-label="起点"
        />
        <span className="diffrange-arrow">→</span>
        <input
          value={to}
          onChange={(e) => setTo(e.target.value)}
          placeholder="终点：分支 / 标签 / SHA"
          aria-label="终点"
        />
        <button type="button" onClick={() => void compare()} disabled={loading}>
          {loading ? "读取中…" : "比较"}
        </button>
      </div>
      {error && <div className="diffrange-error">{error}</div>}
      {diff !== null && (
        <div className="diffrange-result">
          <DiffView diff={diff} />
        </div>
      )}
    </div>
  );
}
