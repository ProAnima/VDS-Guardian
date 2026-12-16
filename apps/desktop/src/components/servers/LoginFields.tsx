import { useEffect, useState } from "react";
import type { Translate } from "../../i18n";
import { pickSshKeyPath, type LocalSshKey, type SshProfileRequest } from "../../shared/commands";
import { tip } from "../../shared/tip";
import { Icon } from "../Icon";
import { Field } from "./FormField";

interface LoginFieldsProps { form: SshProfileRequest; setForm: (form: SshProfileRequest) => void; keys: LocalSshKey[]; t: Translate }

const OTHER = "\u0000other";

/** How to log in: a key (from ~/.ssh, or another file) or the account password. */
export function LoginFields({ form, setForm, keys, t }: LoginFieldsProps) {
  const password = form.authKind === "password";
  const choose = (authKind: SshProfileRequest["authKind"]) => setForm({ ...form, authKind, password: "" });
  return (
    <>
      <div className="segmented" role="radiogroup" aria-label={t("setupLogin")}>
        <button type="button" role="radio" aria-checked={!password} data-active={!password || undefined} onClick={() => choose("key")}><Icon name="key-round" size={16} />{t("setupAuthKey")}</button>
        <button type="button" role="radio" aria-checked={password} data-active={password || undefined} onClick={() => choose("password")}><Icon name="lock-keyhole" size={16} />{t("setupAuthPassword")}</button>
      </div>
      {password ? <PasswordField form={form} setForm={setForm} t={t} /> : <KeyField form={form} setForm={setForm} keys={keys} t={t} />}
    </>
  );
}

function KeyField({ form, setForm, keys, t }: LoginFieldsProps) {
  // The first key of ~/.ssh is the usual one, so it is chosen until the operator picks another.
  const first = keys[0]?.path;
  useEffect(() => { if (first && !form.keyPath) setForm({ ...form, keyPath: first }); }, [first, form, setForm]);
  const browse = () => void pickSshKeyPath().then((path) => path && setForm({ ...form, keyPath: path }));
  if (keys.length === 0) {
    return (
      <Field label={t("setupKey")} hint={t("setupKeyHint")}>
        <span className="server-form__picker">
          <input value={form.keyPath} onChange={(event) => setForm({ ...form, keyPath: event.target.value })} placeholder={t("setupKeyPlaceholder")} required spellCheck={false} />
          <button className="icon-button icon-button--large" type="button" onClick={browse} {...tip(t("setupBrowse"))}><Icon name="folder-open" size={16} /></button>
        </span>
      </Field>
    );
  }
  const known = keys.some((key) => key.path === form.keyPath);
  return (
    <Field label={t("setupKey")} hint={t("setupKeyHint")}>
      <select value={form.keyPath} onChange={(event) => (event.target.value === OTHER ? browse() : setForm({ ...form, keyPath: event.target.value }))}>
        {keys.map((key) => <option key={key.path} value={key.path}>{keyLabel(key, t)}</option>)}
        {!known && form.keyPath && <option value={form.keyPath}>{form.keyPath}</option>}
        <option value={OTHER}>{t("setupOtherKeyFile")}</option>
      </select>
    </Field>
  );
}

function keyLabel(key: LocalSshKey, t: Translate): string {
  const file = key.path.split(/[\\/]/u).at(-1) ?? key.path;
  return [file, key.comment, key.agent ? t("setupAgentKey") : undefined].filter(Boolean).join(" · ");
}

function PasswordField({ form, setForm, t }: Omit<LoginFieldsProps, "keys">) {
  const [visible, setVisible] = useState(false);
  return (
    <>
      <Field label={t("setupPassword")} hint={t("setupPasswordHint")}>
        <span className="server-form__picker">
          <input type={visible ? "text" : "password"} value={form.password} onChange={(event) => setForm({ ...form, password: event.target.value })} autoComplete="off" spellCheck={false} maxLength={256} required />
          <button className="icon-button icon-button--large" type="button" aria-pressed={visible} onClick={() => setVisible(!visible)} {...tip(t(visible ? "setupPasswordHide" : "setupPasswordShow"))}>
            {visible ? <Icon name="eye-off" size={16} /> : <Icon name="eye" size={16} />}
          </button>
        </span>
      </Field>
      {form.user.trim() === "root" && <p className="server-form__warning" role="note"><Icon name="circle-exclamation-point" size={16} />{t("setupRootWarning")}</p>}
    </>
  );
}
