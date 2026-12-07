import { WorkCore } from "./WorkCore";
import { Icon } from "./Icon";

interface ResourceLoadFailureProps {
  message: string;
  onRetry: () => void;
  retryLabel: string;
  retrying: boolean;
}

export function ResourceLoadFailure({ message, onRetry, retryLabel, retrying }: ResourceLoadFailureProps) {
  return <div className="resource-load-failure" role="alert">
    <Icon name="circle-exclamation-point" size={20} />
    <p>{message}</p>
    <button className="button button--secondary" disabled={retrying} onClick={onRetry} type="button">
      {retrying ? <WorkCore size={16} /> : <Icon name="refresh-cw" size={16} />}{retryLabel}
    </button>
  </div>;
}
