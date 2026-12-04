# Provenance of the vendored Host Link

Everything in this folder was built from one commit of the `v86-host-link` repository, which is public on GitHub, and copied here by `tools/fetch-v86-host-link.sh`. Quill never edits these files: a fix goes to `v86-host-link` first and comes back by running the script again. `tools/check-v86-host-link.sh` holds every file to `SHA256SUMS` and fails on a test-only file.

- **Repository:** `git@github.com:liminal-hq-labs/v86-host-link.git` (the local checkout is `~/source/liminal-hq-labs/v86-host-link`)
- **Commit:** `04aba02042fcb1d599a7b482f3366d4e8adcb027` (Answer a time ask inside the window at its end (#14))
- **Licence:** Apache-2.0 OR MIT, the repository's own
- **Built with:** `make win32` (the guest programs: Rust, no C compiler, no C library, a Pentium target; the budgets and the import and instruction scans are that command's checks), `make kit` (the Host Link Kit CD, `kit/dist/hostlink-kit.iso`) and `bun run check:built` in `page/` (the module is the one the repository commits, shown equal to what its package builds)

| File | Bytes | SHA-256 | What it is |
|---|---:|---|---|
| `guest/HLAUDIO.DLL` | 8704 | `ba2724589e02564d79f3dd9855fead1d93213e947321fe44fa307af49f7e8228` | The audio module |
| `guest/HLLOG.DLL` | 5632 | `7b1989c973ac8ede00dcb1685ed240c48a4dda5da56bdc49fff18a6b1191e335` | The log module |
| `guest/HLPOWER.DLL` | 6656 | `7922536863e890c85124c45078f7ac943f1ba9cde885bdf5f36318f1b6e4d39c` | The power module |
| `guest/HLSYS.DLL` | 7680 | `2e7830d82d287faf5251af242837f7d52a35db46571906bf04ea41554a24023e` | The system information module |
| `guest/HLTIME.DLL` | 7680 | `a00780ffa9801619edfc82d67f5f406a6c86c584ee084a27625d0f9325ab56e1` | The time zone module |
| `guest/HLTRAY.EXE` | 29696 | `4602ca472af78230e407f2480fd1215823996c5da362028bc3c45d51b99af3fb` | The tray icon and the Sound card window |
| `guest/HOSTLINK.EXE` | 37376 | `be0979802870bfc50941e0192701d167ca67af97c435cd421ac41d9854cd29eb` | The guest helper: owns COM1, the clipboard, files, time and the screen's size, and loads the modules |
| `host-link.js` | 40854 | `aa21d356722b1f68f892663fdc774a2d6e16b46100ed15376c4921ad1b482155` | The page's end of the link, one minified ES module |
| `kit/hostlink-kit.iso` | 290816 | `29b3d57b4aabd66c64d8adca4d204f2be738d4f43a5968a0bfc9d8eaf39b52e4` | The Host Link Kit CD (setup, the helpers, AUTORUN.INF) |

The helper looks for `HL*.DLL` beside itself, so the guest programs go together into one folder (`C:\Quill\` in the QAGRR image). The test-only programs (`HLTEST*.DLL`, `HLBRK.EXE`, `HLCLIP.EXE`, `HOSTLINKW.EXE`, `HLTRAYT.EXE`, the audio probe) are never vendored.
