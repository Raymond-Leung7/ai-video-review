[中文](README.zh-CN.md)

# Review (审片)

Watch a video made by an AI, click what looks wrong, and the AI fixes it from your notes.

> Review is made by Raymond Studio. **You are welcome to follow Raymond Studio** on [Bilibili](https://space.bilibili.com/1398113), and under the same name on other platforms. Thank you, meow!

## Recommended: connect your AI agent

No copying, no exporting and no sending files. You watch and take notes, Review saves them by itself, and the AI reads them.

This works with an AI agent that can read files on your PC, such as Claude Code or Codex. It needs the portable or the installer version for Windows. In the web version you press "Export notes" as well, see [How the web version differs](#how-the-web-version-differs).

**The first time:** [download Review and open it](#1-pick-a-version-and-open-it). Then open its folder, click the address bar at the top, copy the path, send it to the AI and say:

> Read AGENTS.md in this folder. From now on, get my revision notes through Review.

For the installer version the folder is `%LOCALAPPDATA%\Programs\Review`; you can send exactly that. If the AI has forgotten this in a new chat, send it again.

**Every round after that:**

1. Tell the AI "open this film in Review", or open it yourself.
2. Watch and take notes.
3. Press Enter on your last note, then tell the AI "my notes are ready, go ahead". There is no button to press.
4. When the AI is done, Review loads the new version by itself and your previous notes turn grey. Check them one by one. If something is not fixed, press "Still wrong" on that note and tell the AI.

## 1. Pick a version and open it

Download one of the three from the [Releases page](https://github.com/Raymond-Leung7/ai-video-review/releases/latest), or [open the web version online](https://raymond-leung7.github.io/ai-video-review/):

| Version | For | Which file | How to open it |
|---|---|---|---|
| **Portable** | Windows, nothing to install | the one with `portable` in its name | Unzip, double-click `Review.exe` |
| **Installer** | Windows, with desktop and Start menu icons | the one with `setup` in its name | Double-click to install. It opens by itself when done |
| **Web** | Mac, or if you do not want to install an app | the one with `web` in its name | Unzip, open `Review.html` in Chrome or Edge. Or use it [online](https://raymond-leung7.github.io/ai-video-review/), nothing to download |

**There is no Mac app (dmg) yet. On a Mac, use the web version. It has not been tested on macOS, and we cannot promise that it works properly there.** A double-click usually opens Safari, so right-click `Review.html` instead, choose "Open With", then Chrome or Edge.

Portable and installer run on Windows 10 and 11 (64-bit). Phones are not supported.

The interface is English by default. The button at the top right (中文 / EN) switches the language.

The first time, Windows may show "Windows protected your PC". Click "More info", then "Run anyway".

### How the web version differs

Watching and taking notes work the same. It does not upload your film, not even when you use it online. The downloaded file also works without an internet connection. The differences:

- **The AI cannot pick up the notes by itself.** Press "Export notes" when you are done. The file goes to your downloads folder; tell the AI to read it there.
- **Exported and copied notes have no screenshots, and only the file name.** A web page cannot see which folder a film is in. If the AI cannot find it, tell it where it is.
- **Chrome or Edge is best.** When the AI overwrites the video, the page loads the new version by itself. In Firefox you open the film again, and films with the same file name share their notes, so give each film its own name.
- **Notes are kept in this browser.** Clearing the browser data deletes them. The online page and the downloaded file keep their notes separately, so stay with one of them.

## 2. Add a film from your PC

Pick any of the three:

- Click "Open film" at the top left
- Drag the film into the window
- Click the empty area in the middle of the window

If the film is in several parts, select or drop all of them at once. They are joined into one film.

## 3. Take notes

| What is wrong | What to do |
|---|---|
| One thing | **Click it**, type, press Enter |
| An area | **Drag a box** around it, type, press Enter |
| Sound, pacing, a whole section | **Just type**, press Enter |

To change a note, click it in the list on the right. To start over, click the trash can at the top right, then click it again to clear all notes. `Ctrl+Z` brings back what you deleted. Notes are saved by themselves.

## 4. Hand the notes to an AI

With an AI agent, use the recommended way at the top. You do not need these buttons. For any other AI, use the two buttons at the top right:

| Button | How to use it |
|---|---|
| **Export notes** | A folder opens by itself. Drag the selected file to your AI. In the web version the file goes to your downloads folder |
| **Copy notes** | Paste into your AI. A chat AI on the web cannot see the screenshots on your PC, so upload them yourself. The text says where they are |

Either way, the AI must **overwrite the original video and keep the file name**, or Review cannot load the new version by itself. The notes already say so, so you do not have to. If the AI gives you a new file to download, put it in place of the old one under the same name.

## More

**Shortcuts**

| Key | What it does |
|---|---|
| Space | Play, pause |
| ← → | One frame while paused, 3 seconds while playing |
| Ctrl + Z (⌘ + Z on a Mac) | Bring back the note you just deleted |
| F11 | Full screen |

**Does it upload my video?** No. Review itself does not go online. The notes do contain the path of the video on your PC (only the file name in the web version), so keep that in mind before you give them to a cloud AI.

**Where are my notes?** Portable: in the `data` folder next to `Review.exe`, so they move with the folder. Installer: in `%LOCALAPPDATA%\Review`. Web: in the browser.

**The video does not play smoothly?** It is probably H.265. Ask the AI for an H.264 mp4.

**Windows blocks it and there is no "Run anyway"?** Smart App Control is turned on. The program is not code signed, so it cannot run on that PC for now. Use the web version instead.

**How do I update or uninstall it?** Your notes are kept when you update.

| Version | Update | Uninstall |
|---|---|---|
| Portable | Replace the old `Review.exe` with the new one and keep the `data` folder | Delete the whole folder |
| Installer | Install the new one | Uninstall it under Apps in Windows Settings. Your notes stay; delete `%LOCALAPPDATA%\Review` if you no longer want them |
| Web | Replace the old `Review.html` with the new one, in the same place. The online page is always the newest | Delete the file |

<details>
<summary>For developers</summary>

- Open a film from a command line: `Review.exe "<full path to the video>"`. You can also pass several files or one folder.
- Show it in a browser instead of its own window: `Review.exe --browser`. Tested on Chrome and Edge. You cannot drop files into it in this mode. If the PC has no WebView2, it opens this way by itself. This is not the web version: the notes are still saved on the PC.
- The port Review opens on the local machine has no password. Do not use it on a shared server where several people are logged in at once.
- To build it yourself you need Rust 1.92 or newer (MSVC toolchain). Run `cargo build --release --locked` in `app\`. The result is `app\target\release\review.exe`.
- For a full build with self tests you also need Node, Chrome, and ffmpeg on PATH: in `app\`, run `npm install` once, then `node build.cjs`.
- To make the three downloads, run `node pack.cjs` in `app\` after the build. They end up in `dist\`.
- The web version is one file, [docs/index.html](docs/index.html), put together from `app\index.html` and `app\web.js`. You can also host it with GitHub Pages.
- Where the code is and how to work on it: [AGENTS.md](AGENTS.md).

</details>

## License

MIT, see [LICENSE](LICENSE). Licenses of third-party components are in [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
