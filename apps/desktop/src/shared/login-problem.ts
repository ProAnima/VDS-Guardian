import type { Translate } from "../i18n";
import type { MessageKey } from "../i18n/messages-primary";

/** Password logins this installation cannot perform (ADR 0017): any command that logs in may report one. */
export const loginProblems: Readonly<Record<string, MessageKey>> = {
  password_login_unavailable: "failPasswordLogin",
  password_helper_name_unsupported: "failPasswordHelperName",
};

export function loginProblemText(error: unknown, t: Translate): string | undefined {
  const code = typeof error === "object" && error !== null && "code" in error && typeof error.code === "string" ? error.code : "";
  const key = Object.hasOwn(loginProblems, code) ? loginProblems[code] : undefined;
  return key && t(key);
}
