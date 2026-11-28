import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open as openFolderDialog } from "@tauri-apps/plugin-dialog";
import { useEffect, useRef, useState } from "react";
import { AiSettingsPanel } from "./components/AiSettingsPanel";
import { BlamePanel } from "./components/BlamePanel";
import { BranchList } from "./components/BranchList";
import { ChangesPanel } from "./components/ChangesPanel";
import { CommitDetail } from "./components/CommitDetail";
import { CommitGraph } from "./components/CommitGraph";
import { DiffRangePanel } from "./components/DiffRangePanel";
import { HotspotsPanel } from "./components/HotspotsPanel";
import { IntegrationBar } from "./components/IntegrationBar";
import { RepoHeader } from "./components/RepoHeader";
import { RepoSwitcher } from "./components/RepoSwitcher";
import { WorkspacePanel } from "./components/WorkspacePanel";
import {
  type AiSettings,
  analyzeChanges,
  type ChangeAnalysis,
  type CommitDetail as CommitDetailData,
  type CommitInfo,
  closeRepo,
  type Diff,
  describeOpenFailure,
  getAiSettings,
  getCommitDetail,
  getCommitDiff,
  getCommits,
  getRemoteInfo,
  inspectRepo,
  listOpenRepos,
  probeRepoPath,
  type RemoteInfo,
  type RepoSnapshot,
} from "./lib/api";
import { forgetRecent, parseRecent, RECENT_KEY, type RecentRepo, upsertRecent } from "./lib/recent";
import { nextActiveAfterClose } from "./lib/repo";
import "./App.css";

const COMMIT_PAGE_SIZE = 300;

/** 一个仓库**已经取到**的视图数据。
 *
 * 只存加载成功的：半截数据没有意义，界面宁可显示「还没打开」。
 */
interface RepoView {
  snapshot: RepoSnapshot;
  commits: CommitInfo[];
  analysis: ChangeAnalysis;
  remote: RemoteInfo | null;
}

/** 面向用户的打开失败说明；技术原文折叠展示，不占首屏。 */
interface OpenIssue {
  title: string;
  hint: string;
  technical: string;
}

/** localStorage 在隐私模式下会直接抛错，历史功能必须静默降级。 */
function loadRecent(): RecentRepo[] {
  try {
    return parseRecent(localStorage.getItem(RECENT_KEY));
  } catch {
    return [];
  }
}

export default function App() {
  const [recent, setRecent] = useState<RecentRepo[]>(loadRecent);
  const [inputPath, setInputPath] = useState<string>(() => loadRecent()[0]?.path ?? ".");
  // 打开列表以后端为准：会话表**有上限**，被淘汰的仓库从这里消失是正确行为，
  // 而不是「界面记得、后端忘了」的不一致。
  const [openRoots, setOpenRoots] = useState<string[]>([]);
  const [views, setViews] = useState<Record<string, RepoView>>({});
  const [activePath, setActivePath] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<OpenIssue | null>(null);
  const [warning, setWarning] = useState<string | null>(null);

  const [selectedSha, setSelectedSha] = useState<string | null>(null);
  const [detail, setDetail] = useState<CommitDetailData | null>(null);
  const [diff, setDiff] = useState<Diff | null>(null);
  const [detailLoading, setDetailLoading] = useState(false);
  const [detailError, setDetailError] = useState<string | null>(null);

  const [settingsOpen, setSettingsOpen] = useState(false);
  const [aiSettings, setAiSettings] = useState<AiSettings | null>(null);
  const [blameOpen, setBlameOpen] = useState(false);
  const [hotspotsOpen, setHotspotsOpen] = useState(false);
  const [diffRangeOpen, setDiffRangeOpen] = useState(false);

  // 设置一挂载就读：AI 按钮的可用状态不该等到用户打开设置面板才正确。
  useEffect(() => {
    getAiSettings()
      .then(setAiSettings)
      .catch(() => setAiSettings(null));
  }, []);

  const view = activePath === null ? null : (views[activePath] ?? null);
  const aiEnabled = aiSettings?.enabled ?? false;

  function clearDetail() {
    setSelectedSha(null);
    setDetail(null);
    setDiff(null);
    setDetailLoading(false);
    setDetailError(null);
  }

  /** 读取一个仓库的四块首屏数据并记进 `views`。 */
  async function readRepo(raw: string): Promise<string> {
    const snapshot = await inspectRepo(raw);
    const root = snapshot.path;
    // 提交历史、风险分析、远端信息三者互不依赖，且都只需已解析出的仓库根
    const [commits, analysis, remote] = await Promise.all([
      getCommits(root, COMMIT_PAGE_SIZE, 0),
      analyzeChanges(root),
      getRemoteInfo(root),
    ]);
    setViews((prev) => ({ ...prev, [root]: { snapshot, commits, analysis, remote } }));
    return root;
  }

  /** 打开成功后记进历史；同一仓库只保留最新一条。 */
  function remember(root: string) {
    setRecent((prev) => {
      const next = upsertRecent(prev, root);
      try {
        localStorage.setItem(RECENT_KEY, JSON.stringify(next));
      } catch {
        // 隐私模式不让写：历史只是锦上添花，绝不能让它影响打开仓库
      }
      return next;
    });
  }

  function persistRecent(next: RecentRepo[]) {
    setRecent(next);
    try {
      localStorage.setItem(RECENT_KEY, JSON.stringify(next));
    } catch {
      // 同上：写不进去就只在本次会话里保留
    }
  }

  async function openPath(raw: string) {
    setBusy(true);
    setError(null);
    setWarning(null);
    clearDetail();
    try {
      // 先看输入是不是「根本不是本地仓库目录」：远程地址、路径拼错、权限不足
      // 在这里就给出可操作的提示，而不是让用户去解读 Git 的报错。
      const assessment = await probeRepoPath(raw);
      if (!assessment.canOpen) {
        setError({
          title: assessment.title,
          hint: assessment.hint,
          technical: `${assessment.detail}\nkind: ${assessment.kind}`,
        });
        return;
      }
      setWarning(assessment.warning);
      const resolved = assessment.resolvedPath ?? raw;
      setInputPath(resolved);
      const root = await readRepo(resolved);
      remember(root);
      setOpenRoots(await listOpenRepos());
      setActivePath(root);
    } catch (e) {
      // 只影响这一次打开：已经打开着的仓库不受影响
      setError(describeOpenFailure(raw, e));
    } finally {
      setBusy(false);
    }
  }

  /** 原生文件夹选择器。返回 null 表示用户取消，不算错误。 */
  async function chooseFolder() {
    try {
      const selected = await openFolderDialog({
        directory: true,
        multiple: false,
        title: "选择 Git 仓库文件夹",
      });
      if (typeof selected === "string" && selected.trim().length > 0) {
        setInputPath(selected);
        await openPath(selected);
      }
    } catch (e) {
      setError(describeOpenFailure("", e));
    }
  }

  // 拖进来的可能是文件。用预检区分：是文件就退到它所在的目录。
  const openPathRef = useRef(openPath);
  openPathRef.current = openPath;
  const chooseFolderRef = useRef(chooseFolder);
  chooseFolderRef.current = chooseFolder;
  const refreshRef = useRef(refreshActive);
  refreshRef.current = refreshActive;

  // 常见桌面快捷键：Cmd/Ctrl+O 选文件夹、F5 刷新当前仓库。
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "o") {
        event.preventDefault();
        void chooseFolderRef.current();
      } else if (event.key === "F5") {
        event.preventDefault();
        void refreshRef.current();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  useEffect(() => {
    let cancelled = false;
    let unlisten: (() => void) | undefined;
    getCurrentWebview()
      .onDragDropEvent(async (event) => {
        if (event.payload.type !== "drop") return;
        const dropped = event.payload.paths[0];
        if (!dropped) return;
        let target = dropped;
        try {
          const check = await probeRepoPath(dropped);
          if (check.kind === "not_a_directory") {
            target = dropped.replace(/[\\/][^\\/]+$/, "") || dropped;
          }
        } catch {
          // 预检不可用就按原路径试，后面的 openPath 仍会兜底提示
        }
        setInputPath(target);
        await openPathRef.current(target);
      })
      .then((stop) => {
        if (cancelled) stop();
        else unlisten = stop;
      })
      .catch(() => {
        // 浏览器预览（非 Tauri 宿主）没有这个 API，拖拽不可用而已
      });
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, []);

  /** 重新读取当前仓库。切回已打开的仓库**不**自动重读 —— 那是用户显式要求的。 */
  async function refreshActive() {
    if (activePath === null) return;
    setBusy(true);
    setError(null);
    clearDetail();
    try {
      await readRepo(activePath);
      setOpenRoots(await listOpenRepos());
    } catch (e) {
      setError(describeOpenFailure(activePath ?? "", e));
    } finally {
      setBusy(false);
    }
  }

  function switchTo(root: string) {
    if (root === activePath) return;
    // 换仓库即清掉上一个仓库的选中提交：它的 sha 在另一个仓库里没有意义
    clearDetail();
    setActivePath(root);
    setError(null);
  }

  async function closePath(root: string) {
    const next = nextActiveAfterClose(openRoots, root);
    await closeRepo(root);
    const remaining = await listOpenRepos();
    setOpenRoots(remaining);
    setViews((prev) => {
      const copy = { ...prev };
      delete copy[root];
      return copy;
    });
    clearDetail();
    setActivePath(next);
  }

  async function selectCommit(sha: string) {
    if (activePath === null) return;
    setSelectedSha(sha);
    setDetailLoading(true);
    setDetailError(null);
    setDetail(null);
    setDiff(null);
    try {
      // 详情与 diff 无依赖关系，并行请求
      const [nextDetail, nextDiff] = await Promise.all([
        getCommitDetail(activePath, sha),
        getCommitDiff(activePath, sha),
      ]);
      setDetail(nextDetail);
      setDiff(nextDiff);
    } catch (e) {
      setDetailError(String(e));
    } finally {
      setDetailLoading(false);
    }
  }

  return (
    <div className="app">
      <header className="app-header">
        <div className="brand">
          <span className="brand-mark">◭</span>
          <span className="brand-name">RepoPrism</span>
          <span className="brand-sub">仓库棱镜</span>
        </div>
        <div className="open-bar">
          <input
            value={inputPath}
            onChange={(e) => setInputPath(e.target.value)}
            placeholder="仓库路径，例如 /path/to/repo"
            spellCheck={false}
            onKeyDown={(e) => {
              if (e.key === "Enter") void openPath(inputPath);
            }}
          />
          <button
            type="button"
            className="folder-btn"
            onClick={() => void chooseFolder()}
            disabled={busy}
            title="选择本地 Git 仓库文件夹"
          >
            选择文件夹…
          </button>
          <button type="button" onClick={() => void openPath(inputPath)} disabled={busy}>
            {busy ? "读取中…" : "打开"}
          </button>
          {activePath !== null && (
            <button
              type="button"
              className="refresh-btn"
              onClick={() => void refreshActive()}
              disabled={busy}
              title="重新读取当前仓库"
            >
              刷新
            </button>
          )}
          {activePath !== null && (
            <button
              type="button"
              className="refresh-btn"
              onClick={() => setBlameOpen((v) => !v)}
              title="查看文件的逐行归属（blame）"
            >
              {blameOpen ? "收起归属" : "逐行归属"}
            </button>
          )}
          {activePath !== null && (
            <button
              type="button"
              className="refresh-btn"
              onClick={() => setHotspotsOpen((v) => !v)}
              title="查看文件历史热度"
            >
              {hotspotsOpen ? "收起热度" : "文件热度"}
            </button>
          )}
          {activePath !== null && (
            <button
              type="button"
              className="refresh-btn"
              onClick={() => setDiffRangeOpen((v) => !v)}
              title="比较两个提交 / 分支 / 标签"
            >
              {diffRangeOpen ? "收起比较" : "比较差异"}
            </button>
          )}
        </div>
        <button
          type="button"
          className={`settings-btn${aiEnabled ? " active" : ""}`}
          onClick={() => setSettingsOpen(true)}
          title={aiEnabled ? "本地 AI 已启用" : "AI 设置（默认关闭）"}
          aria-label="AI 设置"
        >
          ⚙
        </button>
      </header>

      <RepoSwitcher
        paths={openRoots}
        activePath={activePath}
        onSelect={switchTo}
        onClose={closePath}
        busy={busy}
      />

      {warning && <div className="warning-banner">{warning}</div>}

      {error && (
        <div className="error-banner" role="alert">
          <div className="issue-head">
            <strong>{error.title}</strong>
            <span>{error.hint}</span>
          </div>
          <details>
            <summary>技术细节</summary>
            <code>{error.technical}</code>
          </details>
        </div>
      )}

      {!view && !error && (
        <div className="welcome">
          <h1>RepoPrism</h1>
          <p>选择一个本地 Git 仓库文件夹，以只读方式查看它的多种视图。</p>
          <div className="welcome-actions">
            <button
              type="button"
              className="primary"
              onClick={() => void chooseFolder()}
              disabled={busy}
            >
              选择文件夹…
            </button>
            <span>也可以把文件夹直接拖到窗口里</span>
          </div>

          {recent.length > 0 && (
            <section className="recent-section">
              <div className="recent-title">
                <h2>最近打开</h2>
                <button type="button" className="ghost small" onClick={() => persistRecent([])}>
                  清空
                </button>
              </div>
              <ul className="recent-list">
                {recent.map((item) => (
                  <li key={item.path}>
                    <button
                      type="button"
                      className="recent-open"
                      onClick={() => {
                        setInputPath(item.path);
                        void openPath(item.path);
                      }}
                      disabled={busy}
                    >
                      <span className="recent-name">{item.label}</span>
                      <code>{item.path}</code>
                    </button>
                    <button
                      type="button"
                      className="icon-btn"
                      aria-label={`从历史中移除 ${item.label}`}
                      title="从历史中移除"
                      onClick={() => persistRecent(forgetRecent(recent, item.path))}
                    >
                      ✕
                    </button>
                  </li>
                ))}
              </ul>
            </section>
          )}

          <ul>
            <li>提交图 · 分支与标签 · 变更分组与风险标记</li>
            <li>点击任意提交查看变更文件与 Diff（统一 / 并排）</li>
            <li>一键跳转 GitDiagram / GitIngest / DeepWiki / GitHub.dev</li>
            <li>可选本地 AI 摘要（Ollama，仅本机地址，默认关闭）</li>
            <li>可同时打开多个仓库，用上方标签切换</li>
          </ul>
        </div>
      )}

      {view && activePath !== null && (
        <div className="layout">
          <aside className="sidebar">
            <RepoHeader snapshot={view.snapshot} />
            <BranchList branches={view.snapshot.branches} tags={view.snapshot.tags} />
            {/* key 换仓库即重挂载：清掉上一个仓库的工作树 / stash 缓存 */}
            <WorkspacePanel key={`workspace-${activePath}`} repoPath={activePath} />
          </aside>
          <main className="main">
            {blameOpen && <BlamePanel repoPath={activePath} onClose={() => setBlameOpen(false)} />}
            {hotspotsOpen && (
              <HotspotsPanel repoPath={activePath} onClose={() => setHotspotsOpen(false)} />
            )}
            {diffRangeOpen && (
              <DiffRangePanel repoPath={activePath} onClose={() => setDiffRangeOpen(false)} />
            )}
            <IntegrationBar remote={view.remote} />
            <ChangesPanel
              key={activePath}
              repoPath={activePath}
              status={view.snapshot.status}
              analysis={view.analysis}
              aiEnabled={aiEnabled}
            />
            <div className={`main-split${selectedSha ? " has-detail" : ""}`}>
              <CommitGraph
                commits={view.commits}
                selectedSha={selectedSha}
                onSelect={selectCommit}
              />
              {selectedSha && (
                <CommitDetail
                  key={selectedSha}
                  repoPath={activePath}
                  detail={detail}
                  diff={diff}
                  loading={detailLoading}
                  error={detailError}
                  aiEnabled={aiEnabled}
                  onClose={clearDetail}
                  onSelectCommit={selectCommit}
                />
              )}
            </div>
          </main>
        </div>
      )}

      <AiSettingsPanel
        open={settingsOpen}
        onClose={() => setSettingsOpen(false)}
        onSaved={setAiSettings}
      />
    </div>
  );
}
