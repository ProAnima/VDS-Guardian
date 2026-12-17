import { useEffect, useState } from "react";
import type { Translate } from "../../i18n";
import { connectAssistant, disconnectAssistant, listAssistants, type AssistantView, type AssistantsView } from "../../shared/commands";
import { Icon } from "../Icon";
import { assistantFailureKey } from "./update-text";

const codeOf = (error: unknown) => (typeof error === "object" && error && "code" in error && typeof error.code === "string" ? error.code : "assistant_unavailable");

/** Settings > AI assistants (ADR 0026): what is installed, what Connect writes, one button each. */
export function AssistantsSection({ t }: { t: Translate }) {
  const [view, setView] = useState<AssistantsView | null>(null);
  const [busy, setBusy] = useState<string>();
  const [failure, setFailure] = useState<string>();
  useEffect(() => {
    let live = true;
    listAssistants().then((value) => { if (live) setView(value); }).catch((error: unknown) => { if (live) setFailure(codeOf(error)); });
    return () => { live = false; };
  }, []);
  const act = async (assistant: AssistantView) => {
    setBusy(assistant.id); setFailure(undefined);
    try { setView(await (assistant.connected ? disconnectAssistant : connectAssistant)(assistant.id)); }
    catch (error) { setFailure(codeOf(error)); }
    finally { setBusy(undefined); }
  };
  return (
    <div className="settings-group">
      <p className="settings-note">{t("assistantsHint")}</p>
      {view && !view.server && <p className="settings-note settings-note--warn"><Icon name="info" size={16} />{t("assistantServerMissing")}</p>}
      {failure && <p className="settings-error" role="alert">{t(assistantFailureKey(failure))}</p>}
      <ul className="assistant-list">
        {view?.assistants.map((assistant) => (
          <AssistantRow key={assistant.id} assistant={assistant} ready={Boolean(view.server)} busy={busy === assistant.id} onAct={() => void act(assistant)} t={t} />
        ))}
      </ul>
    </div>
  );
}

interface RowProps { assistant: AssistantView; ready: boolean; busy: boolean; onAct: () => void; t: Translate }

function AssistantRow({ assistant, ready, busy, onAct, t }: RowProps) {
  const usable = assistant.connected || (assistant.found && ready);
  return (
    <li className="assistant-row" data-connected={assistant.connected || undefined}>
      <div className="assistant-row__head">
        <strong>{assistant.name}</strong>
        <small>{assistant.connected ? t("assistantsConnected") : assistant.found ? "" : t("assistantsNotFound")}</small>
        <button className="button button--secondary" type="button" disabled={!usable || busy} onClick={onAct}>
          <Icon name={assistant.connected ? "link-off" : "cable"} size={16} />{assistant.connected ? t("assistantsDisconnect") : t("assistantsConnect")}
        </button>
      </div>
      {assistant.found && !assistant.connected && (
        <div className="assistant-row__files">
          <span>{t("assistantsWrites")}</span>
          {assistant.files.map((file) => <code key={file}>{file}</code>)}
        </div>
      )}
    </li>
  );
}
