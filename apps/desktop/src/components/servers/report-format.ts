import { byteSize } from "./backup-status";

export type UsageLevel = "ok" | "warn" | "high";

export function kibSize(kib: number): string {
  return byteSize(kib * 1024);
}

/** How full: from 80 % a warning, from 90 % high, as monitoring usually draws it. */
export function usageLevel(used: number, total: number): UsageLevel {
  const share = total > 0 ? used / total : 0;
  if (share >= 0.9) return "high";
  return share >= 0.8 ? "warn" : "ok";
}

/** "3 days", "5 hours", "12 minutes": the largest whole unit, in the person's own locale. */
export function uptime(seconds: number): string {
  const [unit, size] = seconds >= 86_400 ? ["day", 86_400] as const : seconds >= 3_600 ? ["hour", 3_600] as const : ["minute", 60] as const;
  return new Intl.NumberFormat(undefined, { style: "unit", unit, unitDisplay: "long" }).format(Math.floor(seconds / size));
}

export function loadText(load: { one: number; five: number; fifteen: number }): string {
  const format = new Intl.NumberFormat(undefined, { minimumFractionDigits: 2, maximumFractionDigits: 2 });
  return [load.one, load.five, load.fifteen].map((value) => format.format(value)).join("  ");
}
