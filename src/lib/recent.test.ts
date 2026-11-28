import { describe, expect, it } from "vitest";
import { forgetRecent, parseRecent, RECENT_LIMIT, repoLabel, upsertRecent } from "./recent";

describe("最近打开列表", () => {
  it("从脏数据恢复时静默降级", () => {
    expect(parseRecent(null)).toEqual([]);
    expect(parseRecent("not-json")).toEqual([]);
    expect(parseRecent("{}")).toEqual([]);
    expect(parseRecent('[{"path":42,"openedAt":1}]')).toEqual([]);
  });

  it("按最近使用排序并过滤重复项", () => {
    const list = upsertRecent([], "/a", 1);
    const next = upsertRecent(list, "/b", 2);
    const again = upsertRecent(next, "/a", 3);
    expect(again.map((item) => item.path)).toEqual(["/a", "/b"]);
  });

  it("不会无限增长", () => {
    let list: ReturnType<typeof upsertRecent> = [];
    for (let i = 0; i < RECENT_LIMIT + 5; i++) {
      list = upsertRecent(list, `/repo-${i}`, i);
    }
    expect(list).toHaveLength(RECENT_LIMIT);
    expect(list[0].path).toBe(`/repo-${RECENT_LIMIT + 4}`);
  });

  it("可以单独移除一项", () => {
    const list = upsertRecent(upsertRecent([], "/a", 1), "/b", 2);
    expect(forgetRecent(list, "/a").map((item) => item.path)).toEqual(["/b"]);
  });

  it("展示名取最后一段路径", () => {
    expect(repoLabel("/Users/me/Code/repo-prism")).toBe("repo-prism");
    expect(repoLabel("C:\\Code\\repo-prism")).toBe("repo-prism");
  });
});
