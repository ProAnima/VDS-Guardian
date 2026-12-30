import { describe, expect, it } from "vitest";
import { createTranslator, localeIds } from "../i18n";
import { captureErrorText } from "./capture-error";
import { fileErrorText } from "./file-error";
import { loginProblemText } from "./login-problem";

const unnameable = { code: "password_helper_name_unsupported", message: "English text.", remediation: "English advice." };
const missing = { code: "password_login_unavailable", message: "English text.", remediation: "English advice." };

describe("loginProblemText", () => {
  it("names the reason in every interface language", () => {
    const texts = localeIds.flatMap((locale) => {
      const t = createTranslator(locale);
      expect(loginProblemText(unnameable, t), locale).toContain("vds-guardian.exe");
      return [loginProblemText(unnameable, t), loginProblemText(missing, t)];
    });
    expect(new Set(texts).size).toBe(localeIds.length * 2);
    expect(texts.join(" ")).not.toContain("English");
  });

  it("is what backups and file operations show for the same codes", () => {
    const t = createTranslator("ru");
    for (const error of [unnameable, missing]) {
      expect(captureErrorText(error, t)).toBe(loginProblemText(error, t));
      expect(fileErrorText(error, t)).toBe(loginProblemText(error, t));
    }
  });

  it("leaves every other failure to its own text", () => {
    const t = createTranslator("en");
    for (const error of [{ code: "server_unreachable" }, { code: "constructor" }, new Error("x"), undefined, null]) {
      expect(loginProblemText(error, t)).toBeUndefined();
    }
  });
});
