import { describe, expect, it } from "vitest";
import { byteSize, relativeTime, serverHealth } from "./backup-status";

describe("server backup status", () => {
  it("names the dot by the latest outcome, or by the lack of any backup", () => {
    const base = { profileId: "p", backupCount: 1, storedBytes: 1, recent: [] };
    const last = { backupId: "b", repositoryId: "r", sealedAt: "2026-12-14T00:00:00Z", storedBytes: 1 };
    expect(serverHealth(undefined)).toBe("never");
    expect(serverHealth({ ...base, backupCount: 0 })).toBe("never");
    expect(serverHealth({ ...base, lastBackup: last, lastOutcome: { at: last.sealedAt, state: "sealed" } })).toBe("ok");
    expect(serverHealth({ ...base, lastBackup: last, lastOutcome: { at: "2026-12-15T00:00:00Z", state: "failed" } })).toBe("failed");
    expect(serverHealth({ ...base, lastOutcome: { at: "2026-12-15T00:00:00Z", state: "cancelled" } })).toBe("cancelled");
  });

  it("formats sizes and times with the platform's Intl", () => {
    expect(byteSize(0)).toBe(new Intl.NumberFormat(undefined, { style: "unit", unit: "byte", unitDisplay: "short" }).format(0));
    expect(byteSize(1536)).toContain(new Intl.NumberFormat(undefined, { maximumFractionDigits: 1 }).format(1.5));
    const now = Date.parse("2026-12-15T12:00:00Z");
    const format = new Intl.RelativeTimeFormat(undefined, { numeric: "auto" });
    expect(relativeTime("2026-12-15T10:00:00Z", now)).toBe(format.format(-2, "hour"));
    expect(relativeTime("2026-12-15T11:59:30Z", now)).toBe(format.format(0, "minute"));
    expect(relativeTime("2026-12-12T12:00:00Z", now)).toBe(format.format(-3, "day"));
  });
});
