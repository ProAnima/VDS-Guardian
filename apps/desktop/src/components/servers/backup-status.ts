import type { BackupOutcome, FleetBackupStatus, ServerBackupStatus } from "../../shared/commands";

export type ServerHealth = "ok" | "failed" | "cancelled" | "never";

/** What the server's dot says: the latest outcome, or no backup at all. */
export function serverHealth(status: ServerBackupStatus | undefined): ServerHealth {
  const state = status?.lastOutcome?.state;
  if (state === "failed" || state === "interrupted") return "failed";
  if (state === "cancelled") return "cancelled";
  return status?.lastBackup ? "ok" : "never";
}

export function statusByServer(status: FleetBackupStatus | undefined): Map<string, ServerBackupStatus> {
  return new Map((status?.servers ?? []).map((server) => [server.profileId, server]));
}

const units = [
  { unit: "minute", seconds: 60 }, { unit: "hour", seconds: 3_600 }, { unit: "day", seconds: 86_400 },
  { unit: "month", seconds: 2_592_000 }, { unit: "year", seconds: 31_536_000 },
] as const;

/**
 * "2 hours ago", in the person's own locale rather than the interface language (standard rule
 * l10n-format): Intl is given no locale on purpose.
 */
export function relativeTime(at: string, now = Date.now()): string {
  const seconds = Math.round((Date.parse(at) - now) / 1000);
  const format = new Intl.RelativeTimeFormat(undefined, { numeric: "auto" });
  if (Math.abs(seconds) < 60) return format.format(0, "minute");
  const { unit, seconds: size } = [...units].reverse().find((candidate) => Math.abs(seconds) >= candidate.seconds) ?? units[0];
  return format.format(Math.round(seconds / size), unit);
}

const byteUnits = ["byte", "kilobyte", "megabyte", "gigabyte", "terabyte"] as const;

export function byteSize(bytes: number): string {
  let value = bytes;
  let index = 0;
  while (value >= 1024 && index < byteUnits.length - 1) { value /= 1024; index += 1; }
  return new Intl.NumberFormat(undefined, { style: "unit", unit: byteUnits[index], unitDisplay: "short", maximumFractionDigits: value < 10 && index > 0 ? 1 : 0 }).format(value);
}

export function exactTime(at: string): string {
  return new Intl.DateTimeFormat(undefined, { dateStyle: "medium", timeStyle: "short" }).format(new Date(at));
}

export function outcomeFailed(outcome: BackupOutcome): boolean {
  return outcome.state === "failed" || outcome.state === "cancelled" || outcome.state === "interrupted";
}
