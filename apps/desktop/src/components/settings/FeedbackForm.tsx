import { useState, type FormEvent } from "react";
import type { Translate } from "../../i18n";
import { sendFeedback } from "../../shared/commands";
import { useUnsavedInput } from "../../shared/unsaved-input";
import { Icon } from "../Icon";

type Outcome = { sent: string } | { failed: "feedback.failed" | "feedback.rate_limited" | "feedback.email_invalid" };

const failureOf = (error: unknown, email: string): Outcome => {
  const code = typeof error === "object" && error && "code" in error ? error.code : "";
  if (code === "feedback_rate_limited") return { failed: "feedback.rate_limited" };
  if (code === "feedback_invalid" && email.trim()) return { failed: "feedback.email_invalid" };
  return { failed: "feedback.failed" };
};

/** Feedback (fb-*): sent to the studio through the hub only on Send; the text stays on failure. */
export function FeedbackForm({ locale, t }: { locale: string; t: Translate }) {
  const [message, setMessage] = useState("");
  const [email, setEmail] = useState("");
  const [sending, setSending] = useState(false);
  const [outcome, setOutcome] = useState<Outcome>();
  // Unsent text counts as typed: closing Settings asks first (dlg-keep).
  useUnsavedInput(message.trim() !== "");
  const submit = async (event: FormEvent) => {
    event.preventDefault();
    setSending(true); setOutcome(undefined);
    try {
      const id = await sendFeedback({ message, email: email.trim() || null, lang: locale, screen: "settings/about" });
      setOutcome({ sent: id }); setMessage("");
    } catch (error) { setOutcome(failureOf(error, email)); }
    finally { setSending(false); }
  };
  return (
    <form className="feedback" onSubmit={(event) => void submit(event)}>
      <strong>{t("feedback.title")}</strong>
      <textarea value={message} maxLength={20000} rows={4} placeholder={t("feedback.message")} aria-label={t("feedback.message")} onChange={(event) => setMessage(event.target.value)} />
      <input type="email" value={email} maxLength={254} placeholder={t("feedback.email")} aria-label={t("feedback.email")} onChange={(event) => setEmail(event.target.value)} />
      <small>{t("feedback.meta")}</small>
      {outcome && ("sent" in outcome
        ? <p className="settings-ok" role="status">{t("feedback.sent").replace("{id}", outcome.sent)}</p>
        : <p className="settings-error" role="alert">{t(outcome.failed)} {t("feedback.fallback").replace("{email}", "info@proanima.net")}</p>)}
      <button className="button button--primary" type="submit" disabled={sending || !message.trim()}><Icon name="send" size={16} />{t("feedback.send")}</button>
    </form>
  );
}
