/**
 * 三个受管入口**确实**走严格解析（补丁 P-13）。
 *
 * 这条的存在理由：契约闸门只有在**运行时必经路径**上才有意义。
 * 若只写在测试里，形状清单就退化成注释，而「注释会过时」正是 P-11 那个纯
 * Rust 测试遇到的同一个问题。
 *
 * 这里把 `invoke` 换成假的，喂一条 contract 认可的样本和一条被破坏的样本，
 * 前者必须通过、后者必须抛 `WireContractError` —— 两个方向缺一不可：
 * 只测「坏的被拒」会漏掉「好的也被拒」（那样界面永远打不开），
 * 只测「好的通过」等于没测。
 */

import { beforeEach, describe, expect, it, vi } from "vitest";
import analysisContract from "../../contracts/analysis.json";
import snapshotContract from "../../contracts/snapshot.json";
import workspaceContract from "../../contracts/workspace.json";
import {
  analyzeChanges,
  getBlame,
  getDiff,
  getHotspots,
  getWorkspace,
  inspectRepo,
  streamBlob,
} from "./api";
import { WireContractError } from "./wireContract";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

const { invoke } = await import("@tauri-apps/api/core");
const mockedInvoke = vi.mocked(invoke);

const asSamples = (json: unknown) => json as unknown as { samples: { value: unknown }[] };

/** 去掉一个对象里的一个键，模拟「后端少给了一个字段」。 */
function withoutKey(value: unknown, key: string): unknown {
  const clone = { ...(value as Record<string, unknown>) };
  delete clone[key];
  return clone;
}

describe("受管入口的严格解析", () => {
  beforeEach(() => {
    mockedInvoke.mockReset();
  });

  const cases = [
    { label: "inspectRepo", call: () => inspectRepo("/repo"), contract: snapshotContract },
    { label: "getWorkspace", call: () => getWorkspace("/repo"), contract: workspaceContract },
    { label: "analyzeChanges", call: () => analyzeChanges("/repo"), contract: analysisContract },
  ];

  for (const { label, call, contract } of cases) {
    it(`${label}：contract 认可的样本能通过`, async () => {
      const good = asSamples(contract).samples[0]?.value;
      mockedInvoke.mockResolvedValueOnce(good);
      await expect(call()).resolves.toBeDefined();
      expect(mockedInvoke).toHaveBeenCalledTimes(1);
    });

    it(`${label}：少一个字段就抛 WireContractError，而不是静默给出半成品`, async () => {
      const good = asSamples(contract).samples[0]?.value as Record<string, unknown>;
      const [first] = Object.keys(good);
      mockedInvoke.mockResolvedValueOnce(withoutKey(good, first));
      await expect(call()).rejects.toThrow(WireContractError);
    });
  }
});

// ---------------------------------------------------------------------------
// P-14 / TASK-022 / TASK-023：新增的按需命令接线。
// 这三个函数是本轮新加的「UI ↔ invoke」入口；用假 invoke 钉住它们的
// 参数转发与字段校验，改函数签名/字段名会在 CI 上红，而不是等人工点界面。
// ---------------------------------------------------------------------------

describe("按需命令入口的接线", () => {
  beforeEach(() => {
    mockedInvoke.mockReset();
  });

  it("getBlame 转发 path/rev/file 并校验每个字段", async () => {
    const good = [
      {
        line: 1,
        commit: "a".repeat(40),
        short_commit: "aaaaaaa",
        author: "A",
        author_mail: "a@e.c",
        author_time: "1",
        text: "hello",
      },
    ];
    mockedInvoke.mockResolvedValueOnce(good);
    const got = await getBlame("/repo", "HEAD", "src/main.rs");
    expect(got).toHaveLength(1);
    expect(mockedInvoke).toHaveBeenCalledWith("get_blame", {
      path: "/repo",
      rev: "HEAD",
      filePath: "src/main.rs",
    });
  });

  it("getBlame 缺字段时抛错而不是静默渲染空白", async () => {
    const broken = [{ line: 1, commit: "x", short_commit: "x" }];
    mockedInvoke.mockResolvedValueOnce(broken);
    await expect(getBlame("/repo", "HEAD", "a")).rejects.toThrow(/缺字段/);
  });

  it("getBlame 非数组返回被拒", async () => {
    mockedInvoke.mockResolvedValueOnce({ nope: true });
    await expect(getBlame("/repo", "HEAD", "a")).rejects.toThrow(/数组/);
  });

  it("getHotspots 转发 path/limit", async () => {
    const good = [
      { path: "a.rs", commits: 3, additions: 5, deletions: 2, last_active: "2026-01-01" },
    ];
    mockedInvoke.mockResolvedValueOnce(good);
    const got = await getHotspots("/repo", 7);
    expect(got).toHaveLength(1);
    expect(mockedInvoke).toHaveBeenCalledWith("get_hotspots", { path: "/repo", limit: 7 });
  });

  it("getDiff 把空的 from/to 转成 null（工作区语义）", async () => {
    const emptyDiff = { files: [], truncated: false, patch: "" };
    mockedInvoke.mockResolvedValueOnce(emptyDiff);
    await getDiff("/repo");
    expect(mockedInvoke).toHaveBeenCalledWith("get_diff", { path: "/repo", from: null, to: null });
  });

  it("streamBlob 转发 path/rev/file 并校验播放地址", async () => {
    mockedInvoke.mockResolvedValueOnce({
      status: "ready",
      size: 12,
      limit: 52428800,
      assetUrl: "asset://localhost/clip.mp4",
      kind: "video",
      mime: "video/mp4",
    });
    await expect(streamBlob("/repo", "HEAD", "clip.mp4")).resolves.toMatchObject({
      status: "ready",
      assetUrl: "asset://localhost/clip.mp4",
    });
    expect(mockedInvoke).toHaveBeenCalledWith("stream_blob", {
      path: "/repo",
      rev: "HEAD",
      file: "clip.mp4",
    });
  });

  it("streamBlob 收到 ready 却没地址时抛错", async () => {
    mockedInvoke.mockResolvedValueOnce({ status: "ready", size: 12, limit: 52428800 });
    await expect(streamBlob("/repo", "HEAD", "clip.mp4")).rejects.toThrow(WireContractError);
  });
});
