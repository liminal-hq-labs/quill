# Provenance of the vendored Host Link

Everything in this folder was built from one commit of the `v86-host-link` repository, which is public on GitHub, and copied here by `tools/fetch-v86-host-link.sh`. Quill never edits these files: a fix goes to `v86-host-link` first and comes back by running the script again. `tools/check-v86-host-link.sh` holds every file to `SHA256SUMS` and fails on a test-only file.

- **Repository:** `https://github.com/liminal-hq-labs/v86-host-link` (the local checkout is `~/source/liminal-hq-labs/v86-host-link`)
- **Commit:** `1383df23017621c3e3e69e4b962e651a14501377` (Apply the Liminal HQ app-icon finish to the kit and tray icons (#4))
- **Licence:** Apache-2.0 OR MIT, the repository's own
- **Built with:** `make win32` (the guest programs: Rust, no C compiler, no C library, a Pentium target; the budgets and the import and instruction scans are that command's checks), `make kit` (the Host Link Kit CD, `kit/dist/hostlink-kit.iso`) and `bun run check:built` in `page/` (the module is the one the repository commits, shown equal to what its package builds)

| File | Bytes | SHA-256 | What it is |
|---|---:|---|---|
| `guest/HLAUDIO.DLL` | 8704 | `59b7e036cf16551a3931931299a83aaa7b218de8339696c4c1732f43e054eea8` | The audio module |
| `guest/HLLOG.DLL` | 5632 | `c9d0f6b73a35ce9f496d459280d2993a2818d0eba9cf8724826a032ab42c595f` | The log module |
| `guest/HLPOWER.DLL` | 6656 | `f6ec522ffa839c409c45428d2ba354cecde5022aad869e7c0563ac8ff2412c9f` | The power module |
| `guest/HLSYS.DLL` | 7680 | `7b3b8522b15170dfdd8433b3b945773353c938272c8293dd14fde30a513a5f87` | The system information module |
| `guest/HLTRAY.EXE` | 15872 | `6d2f2cf27ea6c263bb93a353ade7994f14b7f0021246520dbc0959aeb8710275` | The tray icon and the Sound card window |
| `guest/HOSTLINK.EXE` | 34816 | `c5c1b0042bca3ad47e8e6aa942611114c810c9bdb7de0ff1bf147bbbd2e0a962` | The guest helper: owns COM1, the clipboard, files, time and the screen's size, and loads the modules |
| `host-link.js` | 39687 | `0d03ac0f652ce8f73955bafc7472b7c8a0577b8983557ac57d2ba8e84b0b98d7` | The page's end of the link, one minified ES module |
| `kit/hostlink-kit.iso` | 260096 | `0e248e4b0c076f0ed3f9a68a5d8b9d6ce32a7f5aa5bb04eb8b00cf1db34d55fb` | The Host Link Kit CD (setup, the helpers, AUTORUN.INF) |

The helper looks for `HL*.DLL` beside itself, so the guest programs go together into one folder (`C:\Quill\` in the QAGRR image). The test-only programs (`HLTEST*.DLL`, `HLBRK.EXE`, `HLCLIP.EXE`, `HOSTLINKW.EXE`, `HLTRAYT.EXE`, the audio probe) are never vendored.
