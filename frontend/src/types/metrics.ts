
export type Metric<T> =
  | { state: 'available'; value: T }
  | { state: 'unavailable'; reason: string };

export interface CpuSnapshot {
  name: string;
  usagePercent: number;
  cores: number;
  temperatureC: Metric<number>;
  packageWatts: Metric<number>;
  perCore?: number[];
  clockMhz?: Metric<number>;
}

export interface GpuSnapshot {
  name: string;
  usagePercent: Metric<number>;
  temperatureC: Metric<number>;
  powerWatts: Metric<number>;
  memoryUsedMb: Metric<number>;
  memoryTotalMb: Metric<number>;
  coreClockMhz?: Metric<number>;
  memoryClockMhz?: Metric<number>;
  fanPercent?: Metric<number>;
}

export interface MemorySnapshot {
  usedMb: number;
  totalMb: number;
  usagePercent: number;
  swapUsedMb: number;
  swapTotalMb: number;
}

export interface NetworkSnapshot {
  interfaceName: string;
  rxBytesPerSec: number;
  txBytesPerSec: number;
  totalRxBytes: number;
  totalTxBytes: number;
}

export interface SystemSnapshot {
  capturedAtMs: number;
  cpu: CpuSnapshot;
  gpu: GpuSnapshot;
  memory: MemorySnapshot;
  network: NetworkSnapshot;
  disk?: { readBytesPerSec: number; writeBytesPerSec: number };
  uptimeSeconds: number;
  frameRate?: Metric<number>;
}

export type DiskKind = 'ssd' | 'hdd' | 'removable' | 'unknown';

export type DiskHealth =
  | { status: 'good' }
  | { status: 'warning'; reason: string }
  | { status: 'critical'; reason: string }
  | { status: 'unknown'; reason: string };

export interface DiskSmart {
  temperatureC: number | null;
  wearPercent: number | null;
  powerOnHours: number | null;
  readErrors: number | null;
  writeErrors: number | null;
  predictFailure: boolean | null;
  healthPercent?: number | null;
  reallocatedSectors?: number | null;
  pendingSectors?: number | null;
  uncorrectableErrors?: number | null;
  dataReadBytes?: number | null;
  dataWrittenBytes?: number | null;
  source?: string | null;
  unavailableReason?: string | null;
}

export interface DiskInfo {
  id: string;
  name: string;
  mount: string;
  kind: DiskKind;
  fileSystem: string;
  totalBytes: number;
  freeBytes: number;
  usedBytes: number;
  health: DiskHealth;
  smart?: DiskSmart;
}

export type HistoryRange = 'fiveMinutes' | 'fifteenMinutes' | 'oneHour' | 'oneDay' | 'oneMonth' | 'oneYear';

export interface HistoryPoint {
  tMs: number;
  cpuPercent: number;
  ramPercent: number;
  rxBytes: number;
  txBytes: number;
}

export function metricValue<T>(metric: Metric<T>): T | undefined {
  return metric.state === 'available' ? metric.value : undefined;
}

export function metricReason<T>(metric: Metric<T>): string | undefined {
  return metric.state === 'unavailable' ? metric.reason : undefined;
}
