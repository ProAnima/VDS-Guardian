import { useEffect, useState } from "react";
import { localSshKeys, sshConfigHosts, type LocalSshKey, type SshConfigHost } from "../../shared/commands";

/** Keys and hosts the operator already has in ~/.ssh (ADR 0022); read once per open form. */
export function useLocalSsh() {
  const [keys, setKeys] = useState<LocalSshKey[]>([]);
  const [hosts, setHosts] = useState<SshConfigHost[]>([]);
  useEffect(() => {
    let active = true;
    Promise.all([localSshKeys(), sshConfigHosts()])
      .then(([nextKeys, nextHosts]) => { if (active) { setKeys(nextKeys); setHosts(nextHosts); } })
      .catch(() => undefined);
    return () => { active = false; };
  }, []);
  return { keys, hosts };
}
