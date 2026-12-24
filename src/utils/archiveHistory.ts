import { invoke } from "@tauri-apps/api/core";
import type { ArchiveProgress } from "./qzone";

export interface HistoryScanOptions {
  maxOffset: number;
}

export const startFeedArchiveWithHistory = (intervalMs: number, historyScan?: HistoryScanOptions) =>
  invoke<ArchiveProgress>("start_feed_archive", { intervalMs, historyScan: historyScan ?? null });
