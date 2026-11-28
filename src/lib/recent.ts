/**
 * 最近打开的仓库列表。
 *
 * 存在 localStorage 而不是后端配置文件：这是**界面历史**，不是应用设置，
 * 丢掉它不会影响任何功能。因此读写失败一律静默降级为空列表 ——
 * 隐私模式下 localStorage 会直接抛错，不该让应用起不来。
 */
export interface RecentRepo {
  /** 已解析的仓库根（后端 `inspect_repo` 返回的 `path`）。 */
  path: string;
  label: string;
  openedAt: number;
}

export const RECENT_LIMIT = 8;
export const RECENT_KEY = "repoprism.recent-repos";

/** 展示名只取最后一段；根目录或盘符本身则展示整条路径。 */
export function repoLabel(path: string): string {
  const trimmed = path.replace(/[\\/]+$/, "");
  const parts = trimmed.split(/[\\/]/).filter(Boolean);
  return parts.length > 0 ? parts[parts.length - 1] : path;
}

/** 从 localStorage 的原始字符串恢复列表；任何脏数据都当没有历史。 */
export function parseRecent(raw: string | null): RecentRepo[] {
  if (!raw) return [];
  try {
    const parsed: unknown = JSON.parse(raw);
    if (!Array.isArray(parsed)) return [];
    return parsed
      .filter(
        (item): item is RecentRepo =>
          typeof item === "object" &&
          item !== null &&
          typeof (item as RecentRepo).path === "string" &&
          typeof (item as RecentRepo).openedAt === "number",
      )
      .map((item) => ({
        path: item.path,
        label: typeof item.label === "string" && item.label ? item.label : repoLabel(item.path),
        openedAt: item.openedAt,
      }))
      .sort((a, b) => b.openedAt - a.openedAt)
      .slice(0, RECENT_LIMIT);
  } catch {
    return [];
  }
}

/** 打开成功后置顶；同一仓库只保留一条，避免历史被反复打开填满。 */
export function upsertRecent(list: RecentRepo[], path: string, now = Date.now()): RecentRepo[] {
  const rest = list.filter((item) => item.path !== path);
  return [{ path, label: repoLabel(path), openedAt: now }, ...rest].slice(0, RECENT_LIMIT);
}

export function forgetRecent(list: RecentRepo[], path: string): RecentRepo[] {
  return list.filter((item) => item.path !== path);
}
