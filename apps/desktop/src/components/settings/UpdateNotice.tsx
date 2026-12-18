import type { Translate } from "../../i18n";
import type { UpdateState } from "../../shared/useAppSettings";
import { tip } from "../../shared/tip";
import { Icon } from "../Icon";
import { updateFailureKey } from "./update-text";

/** A found update in the top bar: one quiet button that installs it and restarts (upd-quiet). */
export function UpdateNotice({ update, t }: { update: UpdateState; t: Translate }) {
  const { state, install } = update;
  const found = state.phase === "ready" || state.phase === "installing" || state.phase === "failed" ? state.update : undefined;
  if (!found) return null;
  const busy = state.phase === "installing";
  const failure = state.phase === "failed" ? t(updateFailureKey(state.code)) : undefined;
  return (
    <button className="update-notice" type="button" data-failed={failure ? true : undefined} disabled={busy} onClick={() => void install(found)} {...tip(failure ?? t("updateInstall"))}>
      <Icon name={failure ? "circle-exclamation-point" : busy ? "refresh-cw" : "circle-arrow-up"} size={16} />
      {busy ? t("updateInstalling") : t("updateReady").replace("{version}", found.version)}
    </button>
  );
}
