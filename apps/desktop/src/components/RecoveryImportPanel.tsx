import { useState, type FormEvent } from "react";
import {
  hasTauriRuntime, importRecoveryBundle, pickRecoveryBundleInput, pickRepositoryPath,
} from "../shared/commands";
import { safeErrorText } from "../shared/safe-error";
import { useUnsavedInput } from "../shared/unsaved-input";
import type { Translate } from "../i18n";
import { PanelHeader } from "./PanelHeader";
import { WorkCore } from "./WorkCore";
import { Icon } from "./Icon";

export function RecoveryImportPanel({ onRepositoriesChanged, t }: { onRepositoriesChanged: () => void; t: Translate }) {
  const model = useImportModel(onRepositoriesChanged, t);
  useUnsavedInput([model.repositoryId, model.repositoryPath, model.inputPath, model.passphrase, model.confirmation].some((value) => value !== ""));
  return <section className="repository-panel" aria-labelledby="recovery-import-title">
    <PanelHeader id="recovery-import-title" icon={"key-round"} title={t("recoveryImportTitle")} hint={t("recoveryImportBody")} />
    <form className="repository-form" onSubmit={(event) => void model.submit(event)}>
      <label><span>{t("recoveryRepositoryId")}</span><input value={model.repositoryId} onChange={(event) => model.setRepositoryId(event.target.value)} required /></label>
      <PathField label={t("recoveryRepositoryFolder")} value={model.repositoryPath} onChange={model.setRepositoryPath} pick={pickRepositoryPath} t={t} />
      <PathField label={t("recoveryBundleFile")} value={model.inputPath} onChange={model.setInputPath} pick={pickRecoveryBundleInput} t={t} />
      <label><span>{t("recoveryPassphrase")}</span><input type="password" value={model.passphrase} onChange={(event) => model.setPassphrase(event.target.value)} required /></label>
      <label><span>{t("recoveryConfirmation")}</span><input value={model.confirmation} onChange={(event) => model.setConfirmation(event.target.value)} placeholder={`IMPORT RECOVERY BUNDLE FOR ${model.repositoryId}`} required /></label>
      <div className="repository-form__actions"><button className="button button--primary" disabled={model.working || !hasTauriRuntime()} type="submit">{model.working ? <WorkCore size={16} /> : <Icon name="key-round" size={16} />}{model.working ? t("recoveryImporting") : t("recoveryImportAction")}</button></div>
    </form>
    {model.message && <p className="repository-panel__success" role="status"><Icon name="circle-check" size={16} />{model.message}</p>}
    {model.error && <p className="signing-panel__error" role="alert"><Icon name="circle-exclamation-point" size={16} />{model.error}</p>}
  </section>;
}

function PathField({ label, value, onChange, pick, t }: { label: string; value: string; onChange: (value: string) => void; pick: () => Promise<string | undefined>; t: Translate; }) {
  return <label><span>{label}</span><span className="path-picker"><input value={value} onChange={(event) => onChange(event.target.value)} required /><button type="button" onClick={() => void pick().then((path) => path && onChange(path))}>{t("setupBrowse")}</button></span></label>;
}

function useImportModel(onRepositoriesChanged: () => void, t: Translate) {
  const [repositoryId, setRepositoryId] = useState(""); const [repositoryPath, setRepositoryPath] = useState(""); const [inputPath, setInputPath] = useState(""); const [passphrase, setPassphrase] = useState(""); const [confirmation, setConfirmation] = useState(""); const [working, setWorking] = useState(false); const [message, setMessage] = useState<string>(); const [error, setError] = useState<string>();
  const submit = async (event: FormEvent) => { event.preventDefault(); setWorking(true); setError(undefined); setMessage(undefined); try { const result = await importRecoveryBundle({ repositoryId, repositoryPath, inputPath, passphrase, confirmation }); setPassphrase(""); setConfirmation(""); onRepositoriesChanged(); setMessage(`${t("recoveryImportSuccess")} ${result.label}`); } catch (reason) { setError(errorText(reason, t)); } finally { setWorking(false); } };
  return { repositoryId, setRepositoryId, repositoryPath, setRepositoryPath, inputPath, setInputPath, passphrase, setPassphrase, confirmation, setConfirmation, working, message, error, submit };
}

function errorText(error: unknown, t: Translate): string { return safeErrorText(error, t("recoveryImportError")); }
