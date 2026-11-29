# Provenance of the vendored Host Link

Everything in this folder was built from one commit of the `v86-host-link` repository, which is public on GitHub, and copied here by `tools/fetch-v86-host-link.sh`. Quill never edits these files: a fix goes to `v86-host-link` first and comes back by running the script again. `tools/check-v86-host-link.sh` holds every file to `SHA256SUMS` and fails on a test-only file.

- **Repository:** `https://github.com/liminal-hq-labs/v86-host-link` (the local checkout is `~/source/liminal-hq-labs/v86-host-link`)
- **Commit:** `850dd1e7a7baed6f4b215238ed6529ac6862bd19` (Draw the tray icons as tile-free glyphs (#5))
- **Licence:** Apache-2.0 OR MIT, the repository's own
- **Built with:** `make win32` (the guest programs: Rust, no C compiler, no C library, a Pentium target; the budgets and the import and instruction scans are that command's checks), `make kit` (the Host Link Kit CD, `kit/dist/hostlink-kit.iso`) and `bun run check:built` in `page/` (the module is the one the repository commits, shown equal to what its package builds)

| File | Bytes | SHA-256 | What it is |
|---|---:|---|---|
| `guest/HLAUDIO.DLL` | 8704 | `e01a0f4c01d8f35b01e823a726f9d62bf65360dac0756ed4f0c642c3178b861c` | The audio module |
| `guest/HLLOG.DLL` | 5632 | `7a065211f2710be6bd2ceb33c6610c1eea78863da45bd07fa4393c31b6da39e2` | The log module |
| `guest/HLPOWER.DLL` | 6656 | `ba92ebed654cd7fd2885b9ea0f7658c871c2508fadf89752cea213a688088bd0` | The power module |
| `guest/HLSYS.DLL` | 7680 | `4c055afc82868fe8652640974167b067dd2e66823c4fcf49e3d101281e872129` | The system information module |
| `guest/HLTRAY.EXE` | 15872 | `7499549a0e83c93b2c70075d053ae1e481e8256fc22f7c9e484c073bcc75963b` | The tray icon and the Sound card window |
| `guest/HOSTLINK.EXE` | 34816 | `73d9b8ddc0b8c068aad42cb1d336ca30b06b41a109e6663622e0ed9d6c7ec52c` | The guest helper: owns COM1, the clipboard, files, time and the screen's size, and loads the modules |
| `host-link.js` | 39687 | `0d03ac0f652ce8f73955bafc7472b7c8a0577b8983557ac57d2ba8e84b0b98d7` | The page's end of the link, one minified ES module |
| `kit/hostlink-kit.iso` | 260096 | `1ff51ce391aace8d22735d46e2e1043c76d25fbfec3b3199b996d23ce63ace55` | The Host Link Kit CD (setup, the helpers, AUTORUN.INF) |

The helper looks for `HL*.DLL` beside itself, so the guest programs go together into one folder (`C:\Quill\` in the QAGRR image). The test-only programs (`HLTEST*.DLL`, `HLBRK.EXE`, `HLCLIP.EXE`, `HOSTLINKW.EXE`, `HLTRAYT.EXE`, the audio probe) are never vendored.
