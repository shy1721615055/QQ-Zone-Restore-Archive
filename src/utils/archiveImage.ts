import { fetch } from "@tauri-apps/plugin-http";

function isQqMissingImagePlaceholder(bytes: Uint8Array) {
  if (bytes.byteLength < 10) return false;
  const header = String.fromCharCode(...bytes.subarray(0, 6));
  const width = bytes[6] + bytes[7] * 256;
  const height = bytes[8] + bytes[9] * 256;
  return (bytes.byteLength === 2_038 && header === "GIF89a" && width === 340 && height === 320)
    || (bytes.byteLength === 2_687 && header === "GIF89a" && width === 340 && height === 320)
    || (bytes.byteLength === 1_643 && header === "GIF87a" && width === 99 && height === 99)
    || (bytes.byteLength === 1_547 && header === "GIF87a" && width === 98 && height === 98);
}

export function isUnavailableImageError(reason: unknown) {
  return /图片不存在|原图已不存在|无权访问|HTTP 40[34]|没有保存可用|已失效/i.test(String(reason ?? ""));
}

export function imageErrorLabel(reason: unknown) {
  return isUnavailableImageError(reason) ? "原图已失效" : "加载失败，重试";
}

async function loadRemoteImageBlobWithReferer(url: string, referer: string) {
  const response = await fetch(url, {
    method: "GET",
    headers: {
      Accept: "image/avif,image/webp,image/png,image/jpeg,image/*,*/*;q=0.8",
      Referer: referer,
    },
  });
  if (!response.ok) throw new Error(`HTTP ${response.status}`);
  const contentType = response.headers.get("content-type") || "image/jpeg";
  if (!contentType.toLowerCase().startsWith("image/")) throw new Error(`QQ 返回了非图片内容（${contentType}）`);
  const buffer = await response.arrayBuffer();
  const bytes = new Uint8Array(buffer);
  if (isQqMissingImagePlaceholder(bytes)) throw new Error("QQ 原图已不存在");
  return URL.createObjectURL(new Blob([buffer], { type: contentType }));
}

export async function loadRemoteImageBlob(url: string) {
  let lastError: unknown;
  for (const referer of ["https://h5.qzone.qq.com/", "https://user.qzone.qq.com/"]) {
    try {
      return await loadRemoteImageBlobWithReferer(url, referer);
    } catch (reason) {
      lastError = reason;
      if (/QQ 原图已不存在/.test(String(reason))) break;
    }
  }
  throw lastError;
}
