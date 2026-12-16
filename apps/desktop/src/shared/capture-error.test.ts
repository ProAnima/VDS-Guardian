import { describe, expect, it } from "vitest";
import { captureErrorText, captureFailureKey } from "./capture-error";

const t = (key: string) => key;

describe("captureErrorText", () => {
  it("speaks the interface language for every typed capture failure, never the backend's English", () => {
    expect(captureErrorText({ code: "capture_transport", message: "The connection broke.", remediation: "Retry." }, t)).toBe("failCaptureTransport");
    expect(captureErrorText({ code: "capture_nothing_readable", message: "x", remediation: "y" }, t)).toBe("failCaptureNothingReadable");
    expect(captureErrorText({ code: "repository_disk_space_low", message: "x", remediation: "y" }, t)).toBe("failDiskSpace");
  });

  it("maps journal failure codes the same way and hides unknown errors", () => {
    expect(captureFailureKey("transport")).toBe("failCaptureTransport");
    expect(captureFailureKey("recovery_key_required")).toBe("failRecoveryKey");
    expect(captureFailureKey("something_new")).toBe("failGeneric");
    expect(captureErrorText(new Error("internal detail"), t)).toBe("failGeneric");
  });
});
