/** TASK-025 的线格式双向测试：好样本必须过，坏样本必须被明确拒绝。 */

import { describe, expect, it } from "vitest";
import { mediaKindForPath, parseMediaStream } from "./media";
import { WireContractError } from "./wireContract";

const ready = {
  status: "ready",
  size: 12656,
  limit: 52428800,
  fileUrl: "file:///tmp/repoprism-media-abc/clip.mp4",
  assetUrl: "asset://localhost/%2Ftmp%2Frepoprism-media-abc%2Fclip.mp4",
  kind: "video",
  mime: "video/mp4",
};

describe("媒体扩展名分类", () => {
  it("认得常见音视频，其余退回普通预览", () => {
    expect(mediaKindForPath("assets/clip.MP4")).toBe("video");
    expect(mediaKindForPath("song.flac")).toBe("audio");
    expect(mediaKindForPath("notes.txt")).toBeNull();
  });
});

describe("媒体播放线格式", () => {
  it("ready 样本通过", () => {
    expect(parseMediaStream(ready).assetUrl).toBe(ready.assetUrl);
  });

  it("too_large 样本没有播放地址也合法", () => {
    expect(parseMediaStream({ status: "too_large", size: 99, limit: 50 })).toEqual({
      status: "too_large",
      size: 99,
      limit: 50,
      fileUrl: undefined,
      assetUrl: undefined,
      kind: undefined,
      mime: undefined,
    });
  });

  it("ready 缺 assetUrl 就是契约破损", () => {
    const broken = { ...ready, assetUrl: undefined };
    expect(() => parseMediaStream(broken)).toThrow(WireContractError);
  });

  it("too_large 却带播放地址也是契约破损", () => {
    expect(() => parseMediaStream({ ...ready, status: "too_large" })).toThrow(WireContractError);
  });

  it("size / status 漂移都被挡住", () => {
    expect(() => parseMediaStream({ ...ready, size: -1 })).toThrow(WireContractError);
    expect(() => parseMediaStream({ ...ready, status: "unknown" })).toThrow(WireContractError);
  });
});
