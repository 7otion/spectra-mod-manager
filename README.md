# Spectra Mod Manager

A simple mod manager for Total War. Formerly known as TW Mod Organizer, rewritten from the
ground up.

![Spectra Mod Manager](.github/screenshot.png)

### Supported games

- Total War: Warhammer 3
- Total War: Warhammer 2
- Total War: Three Kingdoms

Requires Windows 10 or 11. Steam is needed only for Workshop mods; Nexus and local mods work
without it.

## Features

- **One library, many load orders.** Every mod you own lives in one library. Profiles are
  ordered lists drawn from it, with separators, and switching between them is instant.
- **Groups.** Mods that belong together stay together. A group can be linked into several
  profiles, and a change to it reaches all of them.
- **Share profiles.** Send a profile to a friend as a file or as copied text.
- **Conflicts you can read.** See which files each mod wins and loses against the others,
  and which database records collide. Record conflicts open in a tree and grid in the
  manner of xEdit, so you can see exactly which values a mod overrides.
- **Notices.** Missing requirements, broken mods, order problems, and updates on Steam and
  Nexus are gathered in one place, most of them with a fix one click away.
- **Aware of updates.** Spectra tells you which Workshop mods Steam has updated since you
  last looked, and checks Nexus daily for newer files of the mods you installed from there.
  Each update stays in Notices until you mark it as seen.
- **Saves.** Each launch remembers the load order it ran. Every save shows whether it still
  matches the current one, and its order can be restored when it doesn't.
- **Steam Workshop.** Subscribe, unsubscribe, import whole collections, and force updates
  when Steam won't.
- **Nexus Mods.** Sign in once, download through "Mod Manager Download" links, and install
  from the archive. The key is kept in Windows Credential Manager.
- **Local mods.** Install from a folder or a `.zip`, `.7z` or `.rar` archive. No external
  tools needed.
- **Tags, filters and search** across thousands of mods.
- **Simple to use.** A calm, uncluttered interface that shows what matters and keeps the
  rest out of the way.
- **Updates itself**, and keeps a log you can send along with a bug report.

## Coming from TW Mod Organizer

Settings → Import brings over your profiles, separators, local mods, tags and custom titles
from the old app. Copy leaves the old installation untouched; Move takes the local mods out
of it.

## Installing

Download the installer from the [latest release](https://github.com/7otion/spectra-mod-manager/releases/latest).
It isn't signed, so Windows SmartScreen will warn before it runs.

On first start, Spectra downloads [s7forge](https://github.com/7otion/s7forge), the small
tool it uses to talk to Steam. For record conflicts it offers to download the table schemas
once a Total War game is chosen; they keep themselves up to date.

## For developers

Spectra is built with Tauri 2, Svelte 5 and Rust. It expects
[7otion-tauri](https://github.com/7otion/7otion-tauri) checked out beside this repository.

```sh
bun install
bun tauri dev
```

```sh
bun tauri build
```

## License

[![License: GPL v3](https://img.shields.io/badge/License-GPLv3-blue.svg)](https://www.gnu.org/licenses/gpl-3.0)

This project is licensed under the GNU General Public License v3.0 - see the [LICENSE](LICENSE) file for details.

## 🧾 Credits

This project uses third-party libraries and resources, which are greatly appreciated:

- [rpfm_lib](https://github.com/Frodo45127/rpfm), which reads the `.pack` files  
  Licensed under the MIT License.

- Schema files from [rpfm-schemas](https://github.com/Frodo45127/rpfm-schemas), which decode their tables  
  Licensed under the MIT License.

Special thanks to Frodo45127 for creating [RPFM](https://github.com/Frodo45127/rpfm) — one of the key inspirations and tools behind this project.
