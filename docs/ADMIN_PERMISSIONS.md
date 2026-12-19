# Administrator permission on demand

**Status: implemented and unit-tested for the protocol; the Windows prompt itself has not been run on a real PC yet.** Joe's checklist is at the end.

## Behaviour
- ModForge always starts with standard Windows permissions. There is no "Restart as administrator" button.
- Install, update, repair, uninstall, loader restore (Runtime Centre), mod install/uninstall/update/profile switch (Mods Centre) and repair/recover (Repair Centre) first run normally. Plans for a protected folder are no longer blocked: they say "Windows will ask for your permission when you approve".
- If Windows then answers *access denied*, ModForge asks Windows (UAC, the normal prompt) to start **this same program once in helper mode** (`--mf-elevated-helper <id>`). The helper performs that one operation and exits; the window never restarts, so the person stays where they were and the result arrives as usual.
- Declining the prompt cancels the operation: "Windows asked for permission and it was not given, so nothing was changed."
- UAC is never bypassed and no Windows security setting is touched. Nothing is installed as a service, no scheduled task, no persistent elevated process.

## Why it is narrow
- The helper only runs the closed list `mf_core::elevate::Op` (9 operations). A request carries an operation name and database ids, never a path, file or command line. Unknown operations fail to parse.
- The helper re-plans from its own records (registered game folders, the library, the bundle shipped beside its own program file). A tampered request cannot name a new place to write.
- Requests are single use (deleted when read), expire after 5 minutes, must match the id on the command line, and are refused if the helper's data folder differs from the asker's (for example when Windows asked for a different account's credentials).
- Replies carry the operation's own result or error, so wording and rollback behaviour are the same with or without elevation.

## Known limits (honest)
- Same-user malware could write a request file and start the helper, but the helper could then only run one of the nine operations the person can already run, on folders already registered. It cannot be pointed at a new path.
- If ModForge itself is installed in a user-writable folder, a same-user attacker could replace the program that UAC launches. Installing under Program Files (the default installer) avoids this.
- A mod operation that fails with "access denied" part-way relies on its own journal to roll back before the elevated retry; both paths are covered by existing rollback tests but the combination has only been tested at the protocol level.
- If the helper is cut off (power loss), the existing interrupted-operation recovery handles it on next start; stale request/reply files are swept at startup.

## Real-PC checklist
1. Game in a protected folder (Program Files): press the Runtime Centre button, approve; the UAC prompt appears once, the operation completes, the window does not restart.
2. Decline the prompt: operation cancelled, nothing changed, clear message.
3. Same for a mod install, uninstall, profile switch and a repair.
4. Game in a normal folder: no prompt at all.
5. Close the prompt with a different admin account: the helper refuses ("different account") and nothing changes.
