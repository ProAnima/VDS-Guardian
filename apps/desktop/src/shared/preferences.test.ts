import { afterEach, describe, expect, it } from "vitest";
import { getInitialLanguage, readStored, readTheme, resolveTheme, storePreferences } from "./preferences";

describe("theme preferences", () => {
  it("resolves the system theme explicitly", () => {
    expect(resolveTheme("system", true)).toBe("dark");
    expect(resolveTheme("system", false)).toBe("light");
    expect(resolveTheme("light", true)).toBe("light");
  });

  it("fails unknown persisted themes back to system", () => {
    expect(readTheme("dark")).toBe("dark");
    expect(readTheme("sepia")).toBe("system");
  });
});

describe("stored preferences", () => {
  afterEach(() => localStorage.clear());

  it("keep the studio's shared keys and carry over an earlier build's choice", () => {
    localStorage.setItem("vds-guardian.locale", "ru");
    localStorage.setItem("vds-guardian.theme", "light");
    expect(getInitialLanguage()).toBe("ru");
    expect(readStored("theme")).toBe("light");
    storePreferences("ru", "light");
    expect([localStorage.getItem("language"), localStorage.getItem("theme.mode")]).toEqual(["ru", "light"]);
    expect([localStorage.getItem("vds-guardian.locale"), localStorage.getItem("vds-guardian.theme")]).toEqual([null, null]);
  });
});
