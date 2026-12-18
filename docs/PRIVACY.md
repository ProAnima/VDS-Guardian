# Privacy

VDS Guardian keeps your servers, keys, backups and file lists on your computer.
It sends something only in these cases, and only to ProAnima Hub
(`hub.proanima.net`) or to this project's GitHub releases.

| What | When | What goes |
| --- | --- | --- |
| Usage statistics | Only after you answer yes; off by default. Settings → Privacy turns them off. | A random install id made on your computer, app version, OS, architecture, update channel, and the events launch, heartbeat (every 5 minutes), session length and updated. |
| Update check | Once a day when Settings → Updates → automatic checks is on, and when you press Check for updates. | App version, OS, architecture and channel; the install id only if statistics are on. |
| Feedback | Only when you press Send in Settings → About. | Your text, the reply address if you give one, app version, OS, architecture, interface language and screen name. |

Never sent: server names or addresses, user names, paths, file names, backup
contents or names, keys, passwords, report text or warnings.

Turning statistics off deletes the install id and drops unsent events; turning
them on later makes a new id that cannot be tied to the old one. An update is
installed only if its signature matches the key built into the app.

Connecting an AI assistant (Settings → AI assistants) changes files only on
your computer: that assistant's MCP settings file and, for Claude Code and
Codex, a skill file. What the assistant then sends to its own service is
governed by that assistant.
