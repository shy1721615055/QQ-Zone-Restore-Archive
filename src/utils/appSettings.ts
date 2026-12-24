const ARCHIVE_INTERVAL_KEY = "qzone-archive-page-interval";
const HISTORY_SCAN_KEY = "qzone-archive-history-scan-v2";
const LEGACY_HISTORY_SCAN_KEY = "qzone-archive-history-scan";
export const MIN_ARCHIVE_INTERVAL = 2000;
export const DEFAULT_ARCHIVE_INTERVAL = 3000;
export const MIN_HISTORY_MAX_OFFSET = 6000;
export const MAX_HISTORY_MAX_OFFSET = 1000000;

export interface HistoryScanSettings {
  enabled: boolean;
  maxOffset: number;
}

export const DEFAULT_HISTORY_SCAN: HistoryScanSettings = {
  enabled: true,
  maxOffset: 200000,
};

export function getArchiveInterval() {
  const value = Number(localStorage.getItem(ARCHIVE_INTERVAL_KEY));
  return Number.isFinite(value) ? Math.min(30000, Math.max(MIN_ARCHIVE_INTERVAL, Math.round(value))) : DEFAULT_ARCHIVE_INTERVAL;
}

export function setArchiveInterval(value: number) {
  const normalized = Math.min(30000, Math.max(MIN_ARCHIVE_INTERVAL, Math.round(value || DEFAULT_ARCHIVE_INTERVAL)));
  localStorage.setItem(ARCHIVE_INTERVAL_KEY, String(normalized));
  return normalized;
}

function normalizeHistoryScan(value: Partial<HistoryScanSettings>): HistoryScanSettings {
  const maxOffset = Math.min(MAX_HISTORY_MAX_OFFSET, Math.max(MIN_HISTORY_MAX_OFFSET, Math.round(Number(value.maxOffset) || DEFAULT_HISTORY_SCAN.maxOffset)));
  return { enabled: Boolean(value.enabled), maxOffset };
}

export function getHistoryScanSettings() {
  try {
    const stored = localStorage.getItem(HISTORY_SCAN_KEY);
    return stored ? normalizeHistoryScan(JSON.parse(stored) as Partial<HistoryScanSettings>) : { ...DEFAULT_HISTORY_SCAN };
  } catch {
    return { ...DEFAULT_HISTORY_SCAN };
  }
}

export function setHistoryScanSettings(value: HistoryScanSettings) {
  const normalized = normalizeHistoryScan(value);
  localStorage.setItem(HISTORY_SCAN_KEY, JSON.stringify(normalized));
  return normalized;
}

export function resetAppSettings() {
  localStorage.removeItem(ARCHIVE_INTERVAL_KEY);
  localStorage.removeItem(HISTORY_SCAN_KEY);
  localStorage.removeItem(LEGACY_HISTORY_SCAN_KEY);
}
