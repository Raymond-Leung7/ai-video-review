# For AI agents

## 1. Receiving revision notes through Review

Review (审片 in Chinese) is the name of this program. When the user says "Review" or "审片", for example "open this film in Review", they mean this program. They are not asking you to review the film yourself.

The usual round (`Review.exe` is next to this file; if you see `Review.html` instead, go to "Web version" below; in a clone of the source code there is neither, ask the user to download a package from Releases):

1. The user opens the film in Review, or asks you to open it.
2. They take notes and tell you they are ready. They do not press, copy or paste anything: Review updates `<data folder>\latest-notes.txt` each time they finish a note (Enter, or a click elsewhere). If they mention a note that is not in the file, ask them to press Enter on it.
3. Read that file and make the changes. Do not start before the user says so, they may still be writing.
4. Right before you overwrite the video, read the file again. If notes were added, handle them too: once the new version is there, every note made before it counts as handled and turns grey.
5. Overwrite the video under the same file name. Review loads the new version by itself, and the file disappears until there are new notes.

About `latest-notes.txt`:

- It holds the notes that still need work, for the film that is open in Review (or was open last). No file means nothing is waiting: ask the user. Review also removes it each time it starts, and writes it again when the film is opened.
- Check the video path in it. If the user means another film, its notes are in `<data folder>\<film name>-<8 characters>\latest-notes.txt`.
- If it is older than the video file, these notes were most likely handled already. Ask before doing them again.
- `Status: said on the last version, still not right` means the last fix did not solve it. Try something else.
- If the user also pressed "Copy notes" or "Export notes" in this round, only the notes in that copy turn grey. The others stay in the file, even if you already handled them. Ask before doing those again.
- Only read it. Do not edit or delete it.

Make the changes in the project the video was made from, then export again. If you cannot find that project, ask the user.
If the user wants to use Review from now on, save this in your own memory or project rules, so that a new chat knows it too: Review (审片) is the program the user takes film notes in, the path of this folder, and that you must read the AGENTS.md in it before you work on notes.

Open a film (this shows a window, so do it only when the user asks; an open window receives the film; the command prints nothing):

```powershell
# PowerShell
& "C:\path\Review.exe" "D:\videos\a.mp4"
```

```bash
# Git Bash: add & at the end, otherwise it waits until the window is closed
"C:/path/Review.exe" "D:/videos/a.mp4" &
```

A film in parts: pass its folder (the videos in it are sorted by file name), or several paths in the right order. They are joined into one film. Open it the same way every time, otherwise the earlier notes do not show up.

The user may also paste copied notes, or give you an exported `revision-notes-<date>-<time>.md`.
The data folder is `data` next to the exe if it already exists, otherwise `%LOCALAPPDATA%\Review`.

`latest-notes.txt` and the exported file are Markdown (UTF-8), without screenshots: the video path and delivery rules first, then one `### N.` section per note with time and position (`point (x, y)`, or `box, top left (x, y), bottom right (x, y)`). To see the spot, take that frame from the video: `ffmpeg -ss <seconds> -i <video> -frames:v 1 frame.png`.

Pasted notes are plain text:

- The first line is `Revision notes: N`. `File: <path>` is the full video path (for a film in parts: the folder, and each item says `Part N <file>`).
- Items are `1. m:ss.cc  text`; in a film in parts the time counts from the start of that part. `Marked at (x, y)` or `(x, y) to (x, y)` is in video pixels, with (0, 0) at the top left.
- `Screenshots: <folder>`: `N.jpg` in it belongs to item N, and orange is the mark.

### Web version (`Review.html`, or online at https://raymond-leung7.github.io/ai-video-review/; the only version for Mac)

A web page cannot write `latest-notes.txt`, so steps 1 to 4 above do not apply. The rest does.

- The user presses "Export notes" and tells you. Read the newest `revision-notes-<date>-<time>.md` in their downloads folder. Check its `Video file` and `Exported` lines first: if it is for another film, or older than the video, ask the user to press "Export notes" again. Or they paste copied notes.
- The notes have the file name of the video, not its folder. Look for it in the project; if there is none or more than one, ask the user.
- Overwrite the video under the same file name. Chrome and Edge load the new version by themselves. In other browsers, tell the user to open the film again.
- If the file stays locked on Windows (this can happen with films over 1 GB), ask the user to close the page first.

### Reading the notes

For all of them:

- If the text of a note gives its own time range, such as "from 0:10 to 0:14", go by the text, not by the time of the note.
- An item may say the note was made on the previous version. Then trust the screenshot over the time; without a screenshot, the time is only roughly right.
- With a Chinese interface the same text arrives in Chinese (`修改意见，共 N 条`, `文件：`, `标在`, `截图：`, `状态：上一版就说过，还没改好`).

After fixing: write to a temporary file on the same drive (for a film in parts, outside its folder), then replace the original in one step, keeping the file name. On "in use", "access denied" or EPERM, wait a second and retry a few times.
The length may change. For a film in parts, export only the parts you changed. H.264 mp4 plays most smoothly.

Do not: rename the file; edit `notes.json` by hand; call the internal API at 127.0.0.1:4690.

## 2. Changing this project's code

- `app\index.html` interface, `app\src\srv.rs` backend, `app\src\main.rs` window; `app\test\` self tests.
- `app\web.js` takes the place of the backend in the web version. `node web.cjs` joins it with `index.html` into `docs\index.html`; do not edit that file by hand. `renew` exists in both `srv.rs` and `web.js`: change both.
- Run all commands below in `app\`. Compile: `cargo build --release --locked`, output `app\target\release\review.exe`.
- Full build and tests: `npm install` once, then `node build.cjs` (needs Node, Chrome, ffmpeg on PATH). It puts the new `Review.exe` in the root folder.
- Release: set the version in `app\Cargo.toml` and build, then `node pack.cjs` puts the three packages in `dist\` (`app\msi.ps1` makes the installer with tools that come with Windows). `Review.exe` and `dist\` are not in the repository; upload the packages to Releases.
- The code style is compact; do not run rustfmt. Comments in the code are written in Chinese. Follow the surrounding code.
- Every interface string must exist in both English and Chinese.
- Before running the exe for testing, set `REVIEW_PORT` and `REVIEW_DATA`, or you will hit the window and data the user is using.
