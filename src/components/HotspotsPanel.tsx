/**
 * 文件热度面板（TASK-023）。
 *
 * 按需面板：挂载时才调用 `get_hotspots`（一次子进程），不进首屏快照。
 */
import { useEffect, useState } from "react";
import { getHotspots, type Hotspot } from "../lib/api";
import "./HotspotsPanel.css";

interface Props {
  repoPath: string;
  onClose: () => void;
}

export function HotspotsPanel({ repoPath, onClose }: Props) {
  const [spots, setSpots] = useState<Hotspot[] | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    getHotspots(repoPath, 20)
      .then((data) => {
        if (!cancelled) setSpots(data);
      })
      .catch((e) => {
        if (!cancelled) setError(String(e));
      });
    return () => {
      cancelled = true;
    };
  }, [repoPath]);

  const max = spots?.reduce((m, s) => Math.max(m, s.commits), 0) ?? 0;

  return (
    <div className="hotspots-panel" role="dialog" aria-label="文件热度">
      <div className="hotspots-head">
        <strong>文件热度</strong>
        <span className="hotspots-note">按历史改动次数排序</span>
        <button type="button" className="icon-btn" onClick={onClose} aria-label="关闭">
          ×
        </button>
      </div>
      {error && <div className="hotspots-error">{error}</div>}
      {spots !== null && spots.length === 0 && (
        <div className="hotspots-empty">没有历史提交，无法统计热度。</div>
      )}
      {spots && spots.length > 0 && (
        <div className="hotspots-list">
          {spots.map((s) => (
            <div className="hotspot-row" key={s.path} title={s.last_active}>
              <span className="hotspot-path">{s.path}</span>
              <span className="hotspot-bar-wrap">
                <span
                  className="hotspot-bar"
                  style={{ width: `${max > 0 ? (s.commits / max) * 100 : 0}%` }}
                />
              </span>
              <span className="hotspot-count">{s.commits}</span>
              <span className="hotspot-lines">
                +{s.additions} -{s.deletions}
              </span>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
