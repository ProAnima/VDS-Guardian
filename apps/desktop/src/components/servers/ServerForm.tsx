import { useState } from "react";
import type { Translate } from "../../i18n";
import { hasTauriRuntime, type SshConfigHost } from "../../shared/commands";
import { ModalDrawer } from "../ModalDrawer";
import { WorkCore } from "../WorkCore";
import { Icon } from "../Icon";
import { formatAddress, parseAddress } from "./address";
import { Field } from "./FormField";
import { HostKeyCard } from "./HostKeyCard";
import { LoginFields } from "./LoginFields";
import { useHostKeyLookup, type HostKeyLookup } from "./useHostKeyLookup";
import { useLocalSsh } from "./useLocalSsh";
import type { ServersModel } from "./useServers";

/** Adding a server (ADR 0022): an address as typed after `ssh`, its key's fingerprint to confirm, and a login. */
export function ServerForm({ model, t }: { model: ServersModel; t: Translate }) {
  const { enrollment } = model;
  const { form, setForm } = enrollment;
  const lookup = useHostKeyLookup(form, setForm, enrollment.setAcknowledged, t);
  const local = useLocalSsh();
  const { address, typeAddress, fromConfig } = useAddress(model, lookup);
  // Closing must not leave a typed password or a pending decision behind; the rest stays as a draft.
  const close = () => {
    lookup.reset(); enrollment.setAcknowledged(false); enrollment.setFailure(undefined);
    setForm((current) => ({ ...current, password: "" })); model.setFormOpen(false);
  };
  const invalid = address.trim() !== "" && !form.host;
  const ready = enrollment.acknowledged && Boolean(form.host) && (form.authKind === "password" ? form.password !== "" : form.keyPath !== "");
  return (
    <ModalDrawer title={t("setupServerTitle")} icon="server" onClose={close} unsaved={() => form.password !== ""} t={t}>
      <form className="server-form" onSubmit={(event) => void enrollment.submit(event, lookup.fetched?.fingerprint)}>
        {local.hosts.length > 0 && <ConfigHosts hosts={local.hosts} onPick={fromConfig} t={t} />}
        <Field label={t("setupAddress")} hint={t("setupAddressHint")}>
          <input value={address} onChange={(event) => typeAddress(event.target.value)} placeholder="root@203.0.113.10" aria-invalid={invalid || undefined} required spellCheck={false} autoFocus />
        </Field>
        {invalid && <p className="server-form__note">{t("setupAddressHint")}</p>}
        <Field label={t("setupLabel")}><input value={form.label} onChange={(event) => setForm({ ...form, label: event.target.value })} placeholder={form.host || "web-01"} maxLength={128} /></Field>
        <HostKeyCard form={form} lookup={lookup} confirmed={enrollment.acknowledged} onConfirm={enrollment.setAcknowledged} t={t} />
        <LoginFields form={form} setForm={setForm} keys={local.keys} t={t} />
        <button className="button button--primary" disabled={!ready || enrollment.working || !hasTauriRuntime()} type="submit">
          {enrollment.working ? <WorkCore size={16} /> : <Icon name="plus" size={16} />}
          {enrollment.working ? t("setupSaving") : t("serverAddCheck")}
        </button>
        {!hasTauriRuntime() && <p className="server-form__note">{t("setupDesktopOnly")}</p>}
        {enrollment.failure && <p className="server-form__warning" role="alert"><Icon name="circle-exclamation-point" size={16} />{enrollment.failure}</p>}
      </form>
    </ModalDrawer>
  );
}

/** The typed address and what it sets: host and port (a change refetches the key) or only the user. */
function useAddress({ enrollment: { form, setForm } }: ServersModel, lookup: HostKeyLookup) {
  const [address, setAddress] = useState(() => formatAddress(form));
  const typeAddress = (text: string) => {
    setAddress(text);
    const next = parseAddress(text) ?? { user: "", host: "", port: 22 };
    if (next.host !== form.host || next.port !== form.port) lookup.editAddress(next);
    else setForm({ ...form, user: next.user });
  };
  const fromConfig = (host: SshConfigHost) => {
    typeAddress(formatAddress({ user: host.user ?? form.user, host: host.host, port: host.port }));
    setForm((current) => ({ ...current, label: current.label || host.alias, keyPath: host.identityFile ?? current.keyPath, authKind: host.identityFile ? "key" : current.authKind }));
  };
  return { address, typeAddress, fromConfig };
}

/** Servers already described in ~/.ssh/config; choosing one only fills the form. */
function ConfigHosts({ hosts, onPick, t }: { hosts: SshConfigHost[]; onPick: (host: SshConfigHost) => void; t: Translate }) {
  return (
    <label className="picker server-form__config" data-tip={t("setupFromConfig")}>
      <Icon name="file-cog" size={16} />
      <select value="" aria-label={t("setupFromConfig")} onChange={(event) => { const host = hosts.find((item) => item.alias === event.target.value); if (host) onPick(host); }}>
        <option value="" disabled>{t("setupFromConfig")}</option>
        {hosts.map((host) => <option key={host.alias} value={host.alias} disabled={host.proxied}>{host.alias}{host.proxied ? ` — ${t("setupProxiedHost")}` : ` — ${host.host}`}</option>)}
      </select>
    </label>
  );
}
