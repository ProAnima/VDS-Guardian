# Privacy

VDS Guardian keeps your servers, keys, backups and file lists on your computer.
It sends something only in these cases, and only to ProAnima Hub
(`hub.proanima.net`) or to this project's GitHub releases.

| What | When | What goes |
| --- | --- | --- |
| Usage statistics | Only with your yes. The Windows installer asks with a tick above Install, which is on until you take it off; with the tick left on the app does not ask again. Taken off, or without that window (Linux, a silent install), nothing goes and the app asks once in its first tour. Settings → Privacy turns them off. | A random install id made on your computer, app version, OS, architecture, update channel, and the events launch, heartbeat (every 5 minutes), session length and updated. |
| Update check | Once a day when Settings → Updates → automatic checks is on, and when you press Check for updates. | App version, OS, architecture, channel and the install id, which keeps your place when a version is offered to part of the installs first. It goes to GitHub too when the hub cannot be reached. |
| Feedback | Only when you press Send in Settings → About. | Your text, the reply address if you give one, app version, OS, architecture, interface language and screen name. |

Never sent: server names or addresses, user names, paths, file names, backup
contents or names, keys, passwords, report text or warnings.

Events that could not be sent wait on your computer for up to 7 days. Turning
statistics off erases them and gives the install a new id that cannot be tied
to what was sent before. An update is
installed only if its signature matches the key built into the app.

Connecting an AI assistant (Settings → AI assistants) changes files only on
your computer: that assistant's MCP settings file and, for Claude Code and
Codex, a skill file. What the assistant then sends to its own service is
governed by that assistant.
