/**
 * 音视频播放的线格式（TASK-025 / ADR-004）。
 *
 * Rust 侧 `MediaStreamResult` 经 serde(camelCase) 发送。与既有模型不同，这条
 * 线格式目前不在 `contracts/*.json` 里（它是桌面端独占能力，CLI/MCP 不产出），
 * 所以这里手抄解析并配一组双向测试：好样本必须过、缺字段必须抛。
 */

import { WireContractError } from "./wireContract";

export type MediaKind = "video" | "audio";

export interface MediaStreamResult {
  status: "ready" | "too_large";
  /** blob 的真实字节数；超限时它是唯一真实信息。 */
  size: number;
  /** 后端上限，用于「超过 50 MiB，没有读取内容」的文案。 */
  limit: number;
  /** `file://` 地址（诊断用），webview 真正加载的是 assetUrl。 */
  fileUrl?: string;
  assetUrl?: string;
  kind?: MediaKind;
  mime?: string;
}

/** 与 Rust `media::classify_media` 一一对应的扩展名集合。 */
export function mediaKindForPath(file: string): MediaKind | null {
  const ext = file.split(".").pop()?.toLowerCase() ?? "";
  if (["mp4", "m4v", "webm", "mov", "ogv", "avi", "mkv"].includes(ext)) return "video";
  if (["mp3", "wav", "ogg", "opus", "m4a", "aac", "flac"].includes(ext)) return "audio";
  return null;
}

const optionalString = (
  obj: Record<string, unknown>,
  key: string,
  field: string,
): string | undefined => {
  const value = obj[key];
  if (value === undefined) return undefined;
  if (typeof value !== "string") {
    throw new WireContractError(`${field} 应该是字符串`);
  }
  return value;
};

/** 严格解析：字段漂了就抛，而不是让 `<video>` 静默拿到空 src。 */
export function parseMediaStream(wire: unknown): MediaStreamResult {
  if (wire === null || typeof wire !== "object" || Array.isArray(wire)) {
    throw new WireContractError("媒体播放结果应该是一个对象");
  }
  const obj = wire as Record<string, unknown>;
  if (obj.status !== "ready" && obj.status !== "too_large") {
    throw new WireContractError("status 应该是 ready 或 too_large");
  }
  if (typeof obj.size !== "number" || !Number.isSafeInteger(obj.size) || obj.size < 0) {
    throw new WireContractError("size 应该是非负整数");
  }
  if (typeof obj.limit !== "number" || !Number.isSafeInteger(obj.limit) || obj.limit <= 0) {
    throw new WireContractError("limit 应该是正整数");
  }
  const kind = optionalString(obj, "kind", "kind");
  if (kind !== undefined && kind !== "video" && kind !== "audio") {
    throw new WireContractError("kind 应该是 video 或 audio");
  }
  const result: MediaStreamResult = {
    status: obj.status,
    size: obj.size,
    limit: obj.limit,
    fileUrl: optionalString(obj, "fileUrl", "fileUrl"),
    assetUrl: optionalString(obj, "assetUrl", "assetUrl"),
    kind: kind as MediaKind | undefined,
    mime: optionalString(obj, "mime", "mime"),
  };
  if (result.status === "ready" && !result.assetUrl) {
    throw new WireContractError("ready 状态必须带 assetUrl，否则播放器没有地址可用");
  }
  if (result.status === "too_large" && result.assetUrl) {
    throw new WireContractError("too_large 状态不该带播放地址（内容没有被读取）");
  }
  return result;
}
