# Changelog

## 1.0.0-beta.1

TW Mod Organizer is now Spectra Mod Manager, rebuilt from the ground up. Each point below says
what changed from the old app.

### Highlights

- Library and profiles: all your mods live in one library, and each profile holds only the mods it uses. Before, every profile listed every mod you owned.
- Groups: mods that belong together stay together, in their own order, and can be linked into several profiles at once.
- Share profiles with friends: save a profile as a file or copy it.
- Much faster, front to back: the interface and the engine underneath were both rebuilt (React to Svelte, a new backend).
- Steam no longer shows the game as running while Spectra is open.
- Record conflicts, in the style of xEdit: see which mods change the same game data (a unit's stats, a building's cost) and which value wins.
- Notices: missing requirements, broken mods, order problems and updates, gathered in one place, most with a one-click fix.
- Mod details panel: description, requirements, tags, update notes and actions for any mod, one click away.
- Self-updating is back: one click, and Spectra restarts on the new version.

### Steam

- Spectra talks to Steam through a small helper, s7forge, that runs for a moment and exits. Steam actions are faster, and pressing Stop in Steam no longer closes the manager.
- The outdated Steam file bundled with the old app is gone, and the problems it caused with it.
- Steam is now optional. Without it, choose the game folder yourself; Nexus and local mods work as usual.
- Your mods show up even when Steam is closed. Before, local mods could vanish with it.
- Updated Workshop mods are noticed on every start. Before, updates could go unnoticed.
- Subscribing, collection import and force update now handle all mods at once, and one failure no longer stops the rest.
- Collection import shows the size, marks mods you already have, lets you untick any, and can turn the collection into a group.

### Load order

- Mods never lose their place. A mod that goes missing for a while keeps its spot and is marked missing; before, it came back at the bottom, switched off.
- Every change is saved the moment you make it. Before, two quick changes could cancel each other and one was lost.
- Switching, adding or deleting a profile happens in place, without reloading the window.
- The Sort dialog shows every move and why, changes nothing until you apply it, and can be undone.

### Conflicts

- File conflicts now read the game data too. When the winning record points at another file, the clash is marked as superseded instead of a false alarm.
- Conflicts explain in plain words which mod wins and why, and offer to move a mod before or after its rival.
- Checking conflicts is far quicker: only changed mods are read again, and identical files are no longer counted.

### Installing and Nexus Mods

- Zip, 7z and rar archives open without 7-Zip installed.
- A failed install or reinstall leaves your existing mod untouched.
- Drop files anywhere on the window, install several at once, follow each step, and cancel.
- Your Nexus key is kept in Windows Credential Manager, no longer as plain text.
- Nexus updates are checked daily instead of weekly.
- Downloads show speed and time left, with Pause, Resume and Retry.

### Saves

- Every launch remembers its full load order, and every save shows whether it still matches.
- A save's order can be restored even when some of its mods are missing.

### Everything else

- A cleaner, easier interface for almost everything.
- Coloured tags replace the old comma-separated categories; Steam's own tags are added for you.
- The interface can be translated into other languages.
- A date format setting.
- Tables remember their columns, order and widths.
- Moving the mods or downloads folder is done by the app.
- A log file to send along with a bug report: Settings › About › Open logs folder.
- Nothing is ever deleted for good; removed files go to the Recycle Bin. The old app could delete downloads permanently.
- No longer locked to Windows. Linux and macOS are not supported, but anyone who wants to try can fill in the Windows-only parts for their system and test it.

### Removed

- Mount & Blade: Bannerlord, for now.
- The Pack File Viewer. The Conflicts page covers what most players used it for.

### Coming from TW Mod Organizer

- Settings › Import brings over your profiles, separators, local mods, custom titles, categories (as tags) and Nexus account.
- Save history, download history and column settings are not carried over.
