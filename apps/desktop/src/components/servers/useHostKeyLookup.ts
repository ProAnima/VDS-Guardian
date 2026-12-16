import { useEffect, useRef, useState, type Dispatch, type SetStateAction } from "react";
import type { Translate } from "../../i18n";
import { hasTauriRuntime, scanHostKey, type ScannedHostKey, type SshProfileRequest } from "../../shared/commands";
import { safeErrorText } from "../../shared/safe-error";
import { useLatest } from "../../shared/useLatest";

/** How long typing must pause before the host key is fetched by itself (ADR 0022). */
export const AUTO_LOOKUP_DELAY_MS = 600;

/**
 * Fetching the server's host key is only a convenience; it never confirms trust. Any change to
 * the address, port or key withdraws the operator's confirmation, a fetched key is discarded
 * when the address or port changes, and a lookup that finishes after such a change (or after
 * the form was closed) is ignored, so a key can never be paired with another server.
 */
export function useHostKeyLookup(
  form: SshProfileRequest,
  setForm: Dispatch<SetStateAction<SshProfileRequest>>,
  setAcknowledged: (value: boolean) => void,
  t: Translate,
) {
  const [fetched, setFetched] = useState<ScannedHostKey>();
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState<string>();
  const [manual, setManual] = useState(false);
  const generation = useRef(0);
  const abandon = () => { generation.current += 1; setBusy(false); };
  const lookup = async () => {
    const id = ++generation.current;
    setBusy(true); setFailure(undefined);
    try {
      const key = await scanHostKey(form.host.trim(), form.port);
      if (id !== generation.current) return;
      setFetched(key); setAcknowledged(false);
      setForm((current) => ({ ...current, hostKey: `${key.algorithm} ${key.publicKey}` }));
    } catch (error) {
      if (id === generation.current) setFailure(safeErrorText(error, t("setupFetchFailed")));
    } finally {
      if (id === generation.current) setBusy(false);
    }
  };
  useAutoLookup(form.host, form.port, manual, lookup);
  const editAddress = (patch: Partial<SshProfileRequest>) => {
    abandon(); setFetched(undefined); setFailure(undefined); setAcknowledged(false);
    setForm((current) => ({ ...current, ...patch, hostKey: manual ? current.hostKey : "" }));
  };
  const editHostKey = (hostKey: string) => { setFetched(undefined); setAcknowledged(false); setForm((current) => ({ ...current, hostKey })); };
  const typeManually = () => { abandon(); setManual(true); setFetched(undefined); setFailure(undefined); setAcknowledged(false); setForm((current) => ({ ...current, hostKey: "" })); };
  const reset = () => { abandon(); setFetched(undefined); setFailure(undefined); setManual(false); };
  return { fetched, busy, failure, manual, lookup, editAddress, editHostKey, typeManually, reset };
}

/** Starts the lookup once a host is known and typing has paused; a newer address cancels it. */
function useAutoLookup(host: string, port: number, manual: boolean, lookup: () => Promise<void>) {
  const latest = useLatest(lookup);
  useEffect(() => {
    if (!host || manual || !hasTauriRuntime()) return;
    const timer = window.setTimeout(() => void latest.current(), AUTO_LOOKUP_DELAY_MS);
    return () => window.clearTimeout(timer);
  }, [host, port, manual, latest]);
}

export type HostKeyLookup = ReturnType<typeof useHostKeyLookup>;
