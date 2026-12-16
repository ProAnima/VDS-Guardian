export interface ServerAddress { user: string; host: string; port: number }

const HOST = /^[A-Za-z0-9](?:[A-Za-z0-9.-]{0,252}[A-Za-z0-9])?$/u;
const USER = /^[A-Za-z0-9._][A-Za-z0-9._-]{0,63}$/u;

/**
 * `user@host` or `user@host:port`, as typed after `ssh`. The host follows the same rule as a
 * pinned host (letters, digits, dots and hyphens, no leading hyphen); the backend checks again.
 */
export function parseAddress(text: string): ServerAddress | undefined {
  const value = text.trim();
  const at = value.lastIndexOf("@");
  if (at <= 0) return undefined;
  const user = value.slice(0, at);
  const rest = value.slice(at + 1);
  const colon = rest.lastIndexOf(":");
  const host = colon === -1 ? rest : rest.slice(0, colon);
  const port = colon === -1 ? 22 : Number(rest.slice(colon + 1));
  if (!USER.test(user) || !HOST.test(host) || !Number.isInteger(port) || port < 1 || port > 65_535) return undefined;
  return { user, host, port };
}

export function formatAddress({ user, host, port }: ServerAddress): string {
  if (!host) return "";
  return `${user ? `${user}@` : ""}${host}${port === 22 ? "" : `:${port}`}`;
}
