import type { Translate } from "../../i18n";
import type { SshProfileRequest } from "../../shared/commands";
import { WorkCore } from "../WorkCore";
import { Icon } from "../Icon";
import { Field } from "./FormField";
import type { HostKeyLookup } from "./useHostKeyLookup";

interface HostKeyCardProps {
  form: SshProfileRequest;
  lookup: HostKeyLookup;
  confirmed: boolean;
  onConfirm: (value: boolean) => void;
  t: Translate;
}

/**
 * The server's key: fetched by itself (ADR 0022), shown as a fingerprint the operator confirms in
 * one explicit act. Typing the key by hand stays possible.
 */
export function HostKeyCard({ form, lookup, confirmed, onConfirm, t }: HostKeyCardProps) {
  if (lookup.manual) return <ManualKey form={form} lookup={lookup} confirmed={confirmed} onConfirm={onConfirm} t={t} />;
  if (!form.host) return null;
  if (lookup.failure) {
    return (
      <div className="host-key" data-state="failed">
        <p className="server-form__warning" role="alert"><Icon name="circle-exclamation-point" size={16} />{lookup.failure}</p>
        <div className="host-key__actions">
          <button className="button button--secondary" type="button" disabled={lookup.busy} onClick={() => void lookup.lookup()}><Icon name="refresh-cw" size={16} />{t("setupFetchHostKey")}</button>
          <button className="text-button" type="button" onClick={lookup.typeManually}>{t("setupManualKey")}</button>
        </div>
      </div>
    );
  }
  if (!lookup.fetched) return <p className="host-key" data-state="busy"><WorkCore size={16} />{t("setupFetchingKey")}</p>;
  return (
    <div className="host-key" data-confirmed={confirmed || undefined} data-tip={t("setupFingerprintHint")} data-tip-side="start">
      <span className="host-key__title"><Icon name="fingerprint-pattern" size={16} />{t("setupFingerprint")} · {lookup.fetched.algorithm}</span>
      <code>{lookup.fetched.fingerprint}</code>
      <div className="host-key__actions">
        <ConfirmButton confirmed={confirmed} onConfirm={onConfirm} t={t} />
        <button className="text-button" type="button" onClick={lookup.typeManually}>{t("setupManualKey")}</button>
      </div>
    </div>
  );
}

function ManualKey({ form, lookup, confirmed, onConfirm, t }: HostKeyCardProps) {
  return (
    <div className="host-key" data-confirmed={confirmed || undefined}>
      <Field label={t("setupHostKey")} hint={t("setupHostKeyHint")}>
        <input value={form.hostKey} onChange={(event) => lookup.editHostKey(event.target.value)} placeholder="ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAI…" required spellCheck={false} />
      </Field>
      <div className="host-key__actions"><ConfirmButton confirmed={confirmed} disabled={!form.hostKey.trim()} onConfirm={onConfirm} t={t} /></div>
    </div>
  );
}

function ConfirmButton({ confirmed, disabled, onConfirm, t }: { confirmed: boolean; disabled?: boolean; onConfirm: (value: boolean) => void; t: Translate }) {
  return (
    <button className="button button--secondary host-key__confirm" type="button" aria-pressed={confirmed} disabled={disabled} onClick={() => onConfirm(!confirmed)}>
      <Icon name={confirmed ? "circle-check" : "shield-check"} size={16} />{t(confirmed ? "setupFingerprintConfirmed" : "setupConfirmFingerprint")}
    </button>
  );
}
