import { useEffect, useRef } from "react";
import type { Translate } from "../../i18n";
import type { AuthKind, SshProfileSummary } from "../../shared/commands";
import { tip } from "../../shared/tip";
import type { ServersModel } from "./useServers";
import { WorkCore } from "../WorkCore";
import { Icon, type IconName } from "../Icon";

export function ServerList({ model, t }: { model: ServersModel; t: Translate }) {
  const { list } = model;
  return (
    <ul className="server-rows" aria-label={t("serverManagerTitle")}>
      {list.profiles.map((profile) => <ServerRow key={profile.profileId} profile={profile} model={model} t={t} />)}
    </ul>
  );
}

function ServerRow({ profile, model, t }: { profile: SshProfileSummary; model: ServersModel; t: Translate }) {
  const { list } = model;
  const confirming = list.confirmingId === profile.profileId;
  const deleting = list.deletingId === profile.profileId;
  const trash = useRef<HTMLButtonElement>(null);
  const wasConfirming = useRef(false);
  // Cancelling the question puts focus back on the delete button it came from.
  useEffect(() => {
    if (wasConfirming.current && !confirming) trash.current?.focus();
    wasConfirming.current = confirming;
  }, [confirming]);
  return (
    <li className="server-row" data-confirming={confirming || undefined}>
      <span className="server-row__icon"><Icon name="server" size={20} /></span>
      <strong>{profile.label}</strong>
      <code>{profile.user}@{profile.host}:{profile.port}</code>
      <AuthBadge kind={profile.authKind} t={t} />
      {confirming ? (
        <span className="server-row__confirm" role="group" aria-label={t("serversDeleteQuestion")} aria-description={t("serversDeleteScope")}>
          <span data-tip={t("serversDeleteScope")}>{t("serversDeleteQuestion")}</span>
          <button className="icon-button" type="button" autoFocus disabled={deleting} onClick={() => list.setConfirmingId(undefined)} {...tip(t("serversCancel"))}><Icon name="x" size={16} /></button>
          <button className="icon-button server-row__danger" type="button" disabled={deleting} onClick={() => void list.remove(profile)} {...tip(t("serversDelete"))}>
            {deleting ? <WorkCore size={16} /> : <Icon name="check" size={16} />}
          </button>
        </span>
      ) : (
        <button ref={trash} className="icon-button server-row__trash" type="button" onClick={() => list.setConfirmingId(profile.profileId)} {...tip(`${t("serversDelete")} ${profile.label}`)}><Icon name="trash" size={16} /></button>
      )}
    </li>
  );
}

const authView: Record<AuthKind, { icon: IconName; label: "setupAuthKey" | "serversAuthAgent" | "setupAuthPassword" }> = {
  ssh_key: { icon: "key-round", label: "setupAuthKey" },
  ssh_agent: { icon: "shield-check", label: "serversAuthAgent" },
  password: { icon: "lock-keyhole", label: "setupAuthPassword" },
};

/** How this server is logged in to. Profiles saved before the kind was recorded say so. */
function AuthBadge({ kind, t }: { kind: AuthKind | undefined; t: Translate }) {
  const { icon, label } = kind ? authView[kind] : { icon: "circle-question-mark" as const, label: "serversAuthUnknown" as const };
  return <span className="server-row__auth" data-kind={kind ?? "unknown"} {...tip(t(label))}><Icon name={icon} size={16} /></span>;
}
