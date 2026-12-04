# Provenance of the vendored Host Link

Everything in this folder was built from one commit of the `v86-host-link` repository, which is public on GitHub, and copied here by `tools/fetch-v86-host-link.sh`. Quill never edits these files: a fix goes to `v86-host-link` first and comes back by running the script again. `tools/check-v86-host-link.sh` holds every file to `SHA256SUMS` and fails on a test-only file.

- **Repository:** `git@github.com:liminal-hq-labs/v86-host-link.git` (the local checkout is `~/source/liminal-hq-labs/v86-host-link`)
- **Commit:** `14790224faecfe501299be6d02751f5cf2d512d7` (fix(time): redraw the taskbar clock when the zone is set)
- **Licence:** Apache-2.0 OR MIT, the repository's own
- **Built with:** `make win32` (the guest programs: Rust, no C compiler, no C library, a Pentium target; the budgets and the import and instruction scans are that command's checks), `make kit` (the Host Link Kit CD, `kit/dist/hostlink-kit.iso`) and `bun run check:built` in `page/` (the module is the one the repository commits, shown equal to what its package builds)

| File | Bytes | SHA-256 | What it is |
|---|---:|---|---|
| `guest/HLAUDIO.DLL` | 8704 | `306cf103b681bbdaf2fca011c220c5596299c5a95a0143291842a6512f8de284` | The audio module |
| `guest/HLLOG.DLL` | 5632 | `b09d408d019221fa590604194c3aeb948c3f04676cefe2130782a00dc0f64f52` | The log module |
| `guest/HLPOWER.DLL` | 6656 | `005d43d7a3767efcb6ac4645528654f5b7520866ca4f5e0807243066fe52936b` | The power module |
| `guest/HLSYS.DLL` | 7680 | `7d7dcac74b87f6a917552f3bc00c38269878f261a92961a0600208fa047afd06` | The system information module |
| `guest/HLTIME.DLL` | 7680 | `017e68709e3805a553690a2f7449e0037e75914e1c6dffe3687b4f62a2ed2cd9` | The time zone module |
| `guest/HLTRAY.EXE` | 26624 | `d0366929fe7fa03b6cadfb4b0e51194090116ef9cc3fdc3f063b11639952b49f` | The tray icon and the Sound card window |
| `guest/HOSTLINK.EXE` | 37376 | `2ce9675a04c92ce863b5cb04ae1dbf0bcd15a68115a10f24dab870478844b88f` | The guest helper: owns COM1, the clipboard, files, time and the screen's size, and loads the modules |
| `host-link.js` | 40571 | `71bfbf8deb22c95800c69b163ee84c676814bd13a1878ce693501bd3b5924de9` | The page's end of the link, one minified ES module |
| `kit/hostlink-kit.iso` | 288768 | `1dbe57d7013e767b7d72c26d14de6011f31f26b1f23d70a40b77b0d2af4beded` | The Host Link Kit CD (setup, the helpers, AUTORUN.INF) |

The helper looks for `HL*.DLL` beside itself, so the guest programs go together into one folder (`C:\Quill\` in the QAGRR image). The test-only programs (`HLTEST*.DLL`, `HLBRK.EXE`, `HLCLIP.EXE`, `HOSTLINKW.EXE`, `HLTRAYT.EXE`, the audio probe) are never vendored.
