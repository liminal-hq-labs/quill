# Provenance of the vendored Host Link

Everything in this folder was built from one commit of the `v86-host-link` repository, which is public on GitHub, and copied here by `tools/fetch-v86-host-link.sh`. Quill never edits these files: a fix goes to `v86-host-link` first and comes back by running the script again. `tools/check-v86-host-link.sh` holds every file to `SHA256SUMS` and fails on a test-only file.

- **Repository:** `git@github.com:liminal-hq-labs/v86-host-link.git` (the local checkout is `~/source/liminal-hq-labs/v86-host-link`)
- **Commit:** `b1eacfc2362c1640ae66e2bbb2fee7234a9396d1` (Ask the page for the time from the guest (#13))
- **Licence:** Apache-2.0 OR MIT, the repository's own
- **Built with:** `make win32` (the guest programs: Rust, no C compiler, no C library, a Pentium target; the budgets and the import and instruction scans are that command's checks), `make kit` (the Host Link Kit CD, `kit/dist/hostlink-kit.iso`) and `bun run check:built` in `page/` (the module is the one the repository commits, shown equal to what its package builds)

| File | Bytes | SHA-256 | What it is |
|---|---:|---|---|
| `guest/HLAUDIO.DLL` | 8704 | `ddbba082431cc2472a5bbc5a0762a3ff68b47e57f3919e6a4287c215e8714223` | The audio module |
| `guest/HLLOG.DLL` | 5632 | `22fd387ccb1f572fbc02baf11864ac01daab5d1badc3f6d7b0a348c563a7d026` | The log module |
| `guest/HLPOWER.DLL` | 6656 | `9bb6bb1a319395eabe7ee7af2211c172a95f805d7a07291e1adf0769f68c781f` | The power module |
| `guest/HLSYS.DLL` | 7680 | `10df0d43a54b1b8fa5e8271370ed17e482a20b098a0332ea7a78b8846a0f20f2` | The system information module |
| `guest/HLTIME.DLL` | 7680 | `fcc3dbd825dbcd155a51f2a0936453c43f7c0c1d6ca982f85cda72eba26b1faf` | The time zone module |
| `guest/HLTRAY.EXE` | 29696 | `3cba2e2e6a5c59bbf4030bb3d6644e20eda64c44f56803b8f18711d52ce4a791` | The tray icon and the Sound card window |
| `guest/HOSTLINK.EXE` | 37376 | `20832252c2085a28d4126187e7c7b16c656e73de9279faf13a1368ca14613601` | The guest helper: owns COM1, the clipboard, files, time and the screen's size, and loads the modules |
| `host-link.js` | 40810 | `20d1c0eb12b44685e9c9a9d6ec0d6837b0fe81181106aaa3f25575d21cc07dbc` | The page's end of the link, one minified ES module |
| `kit/hostlink-kit.iso` | 290816 | `d6810adfd95dc5e30791faac076a7c15696c71fb8332286101c997a0a3d7ba0c` | The Host Link Kit CD (setup, the helpers, AUTORUN.INF) |

The helper looks for `HL*.DLL` beside itself, so the guest programs go together into one folder (`C:\Quill\` in the QAGRR image). The test-only programs (`HLTEST*.DLL`, `HLBRK.EXE`, `HLCLIP.EXE`, `HOSTLINKW.EXE`, `HLTRAYT.EXE`, the audio probe) are never vendored.
