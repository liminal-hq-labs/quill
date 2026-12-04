# Provenance of the vendored Host Link

Everything in this folder was built from one commit of the `v86-host-link` repository, which is public on GitHub, and copied here by `tools/fetch-v86-host-link.sh`. Quill never edits these files: a fix goes to `v86-host-link` first and comes back by running the script again. `tools/check-v86-host-link.sh` holds every file to `SHA256SUMS` and fails on a test-only file.

- **Repository:** `git@github.com:liminal-hq-labs/v86-host-link.git` (the local checkout is `~/source/liminal-hq-labs/v86-host-link`)
- **Commit:** `722b72a3cd6db45a406980d3b32afbb1788117f5` (Show the visitor's own time in the guest (#11))
- **Licence:** Apache-2.0 OR MIT, the repository's own
- **Built with:** `make win32` (the guest programs: Rust, no C compiler, no C library, a Pentium target; the budgets and the import and instruction scans are that command's checks), `make kit` (the Host Link Kit CD, `kit/dist/hostlink-kit.iso`) and `bun run check:built` in `page/` (the module is the one the repository commits, shown equal to what its package builds)

| File | Bytes | SHA-256 | What it is |
|---|---:|---|---|
| `guest/HLAUDIO.DLL` | 8704 | `da1d1cdba27ebdf5b437dec5134693d3f7d66a2a9b5c756d31bdfbf0a6ed0681` | The audio module |
| `guest/HLLOG.DLL` | 5632 | `977028bf4716f6d8bdd2ab4a0dbb8aed8b8cad6abfae5cc6dd98ac5281721cc2` | The log module |
| `guest/HLPOWER.DLL` | 6656 | `64a794b997d07422123e6e777d9ac992e82a57a88ddf61c4ecfe9c6f28024b0b` | The power module |
| `guest/HLSYS.DLL` | 7680 | `4975ac9fc019e593f53629019e2792ea92297a9c1a42651db9adb9bd0a48286b` | The system information module |
| `guest/HLTIME.DLL` | 7680 | `43c9c23f24b2f6e562a35ff0a98d36f89010d60e580820cd139ff42c7104261f` | The time zone module |
| `guest/HLTRAY.EXE` | 26624 | `322be52afbde4d58ec436b3d280433d12c0b7a63195d64fcfb6a38ebb635fe16` | The tray icon and the Sound card window |
| `guest/HOSTLINK.EXE` | 37376 | `1caed836d8981fded54dc56efc06eff5f228579b90dd13de44faf68bfe085da8` | The guest helper: owns COM1, the clipboard, files, time and the screen's size, and loads the modules |
| `host-link.js` | 40571 | `71bfbf8deb22c95800c69b163ee84c676814bd13a1878ce693501bd3b5924de9` | The page's end of the link, one minified ES module |
| `kit/hostlink-kit.iso` | 288768 | `3bb50b79d644758e0a43d35d68f75818f4e75da1ae61fc67135ddd93dc97e50b` | The Host Link Kit CD (setup, the helpers, AUTORUN.INF) |

The helper looks for `HL*.DLL` beside itself, so the guest programs go together into one folder (`C:\Quill\` in the QAGRR image). The test-only programs (`HLTEST*.DLL`, `HLBRK.EXE`, `HLCLIP.EXE`, `HOSTLINKW.EXE`, `HLTRAYT.EXE`, the audio probe) are never vendored.
