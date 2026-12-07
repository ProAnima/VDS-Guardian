import { Icon, type IconName } from "./Icon";

interface EmptyNoticeProps {
  icon: IconName;
  message: string;
  action?: string;
  onAction?: () => void;
}

/** One-line empty state: icon, short message, optional single action. */
export function EmptyNotice({ icon, message, action, onAction }: EmptyNoticeProps) {
  return (
    <div className="empty-notice">
      <Icon name={icon} size={24} />
      <p>{message}</p>
      {action && <button className="button button--secondary" type="button" disabled={!onAction} onClick={onAction}>{action}</button>}
    </div>
  );
}
