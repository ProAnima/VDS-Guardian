import type { Translate } from "../i18n";
import type { MessageKey } from "../i18n/messages-primary";
import { Icon } from "./Icon";

interface OperationFailureNoticeProps {
  message: string;
  safe: MessageKey;
  changed: MessageKey;
  t: Translate;
}

export function OperationFailureNotice({ message, safe, changed, t }: OperationFailureNoticeProps) {
  return (
    <section className="operation-failure" role="alert">
      <Icon name="circle-exclamation-point" size={16} />
      <div>
        <p>{message}</p>
        <p><strong>{t("failureSafeLabel")}</strong> {t(safe)}</p>
        <p><strong>{t("failureChangedLabel")}</strong> {t(changed)}</p>
      </div>
    </section>
  );
}
