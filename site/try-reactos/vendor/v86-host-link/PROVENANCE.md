# Provenance of the vendored Host Link

Everything in this folder was built from one commit of the `v86-host-link` repository, which is public on GitHub, and copied here by `tools/fetch-v86-host-link.sh`. Quill never edits these files: a fix goes to `v86-host-link` first and comes back by running the script again. `tools/check-v86-host-link.sh` holds every file to `SHA256SUMS` and fails on a test-only file.

- **Repository:** `git@github.com:liminal-hq-labs/v86-host-link.git` (the local checkout is `~/source/liminal-hq-labs/v86-host-link`)
- **Commit:** `8d449c09c5a56710a18a4d55ac880831caa25fb6` (feat(tray): give the status window the kit's icon and fix the Power row)
- **Licence:** Apache-2.0 OR MIT, the repository's own
- **Built with:** `make win32` (the guest programs: Rust, no C compiler, no C library, a Pentium target; the budgets and the import and instruction scans are that command's checks), `make kit` (the Host Link Kit CD, `kit/dist/hostlink-kit.iso`) and `bun run check:built` in `page/` (the module is the one the repository commits, shown equal to what its package builds)

| File | Bytes | SHA-256 | What it is |
|---|---:|---|---|
| `guest/HLAUDIO.DLL` | 8704 | `08733f8a0071f6813313a375f3f188fa88812880e0840842caf7fdae0048b672` | The audio module |
| `guest/HLLOG.DLL` | 5632 | `986de52495280a7e45b566d98e21098ed8c2fc715a6d1bc59cf592658644de7e` | The log module |
| `guest/HLPOWER.DLL` | 6656 | `36b0a38263241441eece4c6a94ee1085a09359134e8935ab00394310e94b84c0` | The power module |
| `guest/HLSYS.DLL` | 7680 | `14c0de5d353b125b91c52ceebc23c8a3a48e2db332f96695080e1ac87025482b` | The system information module |
| `guest/HLTRAY.EXE` | 26624 | `457adc17d63e027a053ca38d46fe34d8edd6be0ee843d32048221fd2bc285e43` | The tray icon and the Sound card window |
| `guest/HOSTLINK.EXE` | 37376 | `2654e97bc486f6c59198bfbac43aea88158ce98ee848f0e59d71a52b4bb2dc39` | The guest helper: owns COM1, the clipboard, files, time and the screen's size, and loads the modules |
| `host-link.js` | 39811 | `b9f72be6acc0c953b24896a74177582b8328416b19cd0d4a12786ba4e773ac74` | The page's end of the link, one minified ES module |
| `kit/hostlink-kit.iso` | 284672 | `b8a6d9e91a8d9554b8b51517d3f468e9fb89ef3aae3a7c48dd578de7b9ce99ae` | The Host Link Kit CD (setup, the helpers, AUTORUN.INF) |

The helper looks for `HL*.DLL` beside itself, so the guest programs go together into one folder (`C:\Quill\` in the QAGRR image). The test-only programs (`HLTEST*.DLL`, `HLBRK.EXE`, `HLCLIP.EXE`, `HOSTLINKW.EXE`, `HLTRAYT.EXE`, the audio probe) are never vendored.
