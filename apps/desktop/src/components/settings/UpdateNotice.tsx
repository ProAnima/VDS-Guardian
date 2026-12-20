import type { Translate } from "../../i18n";
import { openLink } from "../../shared/commands";
import type { UpdateState } from "../../shared/useAppSettings";
import { tip } from "../../shared/tip";
import { Icon } from "../Icon";
import { updateFailureKey } from "./update-text";

interface UpdateNoticeProps { update: UpdateState; locale: string; t: Translate }

/**
 * A found update in the top bar (upd-quiet): one quiet button that installs it and restarts, and
 * "What is new", the release's notes. Nothing interrupts the work.
 */
export function UpdateNotice({ update, locale, t }: UpdateNoticeProps) {
  const { state, install } = update;
  const found = state.phase === "ready" || state.phase === "installing" || state.phase === "failed" ? state.update : undefined;
  if (!found) return null;
  const busy = state.phase === "installing";
  const failure = state.phase === "failed" ? t(updateFailureKey(state.code)) : undefined;
  return (
    <div className="update-notice-group">
      <button className="update-notice" type="button" data-failed={failure ? true : undefined} disabled={busy} onClick={() => void install(found)} {...tip(failure ?? t("updateInstall"))}>
        <Icon name={failure ? "circle-exclamation-point" : busy ? "refresh-cw" : "circle-arrow-up"} size={16} />
        {busy ? t("updateInstalling") : t("updateReady").replace("{version}", found.version)}
      </button>
      <button className="icon-button" type="button" onClick={() => void openLink("notes", locale, found.version)} {...tip(t("update.whats_new"))}>
        <Icon name="file-text" size={16} />
      </button>
    </div>
  );
}
