# Provenance of the vendored Host Link

Everything in this folder was built from one commit of the `v86-host-link` repository, which is public on GitHub, and copied here by `tools/fetch-v86-host-link.sh`. Quill never edits these files: a fix goes to `v86-host-link` first and comes back by running the script again. `tools/check-v86-host-link.sh` holds every file to `SHA256SUMS` and fails on a test-only file.

- **Repository:** `https://github.com/liminal-hq-labs/v86-host-link` (the local checkout is `~/source/liminal-hq-labs/v86-host-link`)
- **Commit:** `845c6e146148243e070aeb6b8a360201310096e5` (Give the kit setup a roomier window and a rendered side image (#8))
- **Licence:** Apache-2.0 OR MIT, the repository's own
- **Built with:** `make win32` (the guest programs: Rust, no C compiler, no C library, a Pentium target; the budgets and the import and instruction scans are that command's checks), `make kit` (the Host Link Kit CD, `kit/dist/hostlink-kit.iso`) and `bun run check:built` in `page/` (the module is the one the repository commits, shown equal to what its package builds)

| File | Bytes | SHA-256 | What it is |
|---|---:|---|---|
| `guest/HLAUDIO.DLL` | 8704 | `c8c4d175abd9f0bb30dcc8fd5382dc5014bd082b224399f48a102441161b098d` | The audio module |
| `guest/HLLOG.DLL` | 5632 | `74d2091ec23de18ce569eb70a0fd7c88e7cbbfe61fd80d2ca244daad9efdcaee` | The log module |
| `guest/HLPOWER.DLL` | 6656 | `e561139babc4366b1b536ba3b95d19e3dd4d5b197ad154b8957782b3ff43c82a` | The power module |
| `guest/HLSYS.DLL` | 7680 | `35ed48f92845edbc81290d38567827419904dd6dedac3ba35ab64afe94cb7b34` | The system information module |
| `guest/HLTRAY.EXE` | 21504 | `9f4d27e14f2f33e66b5065b4066c38db537c7ffb54e787abafff5b5faa69458c` | The tray icon and the Sound card window |
| `guest/HOSTLINK.EXE` | 37376 | `0de97f5c79e862375a6fabe830159d91273b9c7f58384510a1aead9830878c31` | The guest helper: owns COM1, the clipboard, files, time and the screen's size, and loads the modules |
| `host-link.js` | 39811 | `b9f72be6acc0c953b24896a74177582b8328416b19cd0d4a12786ba4e773ac74` | The page's end of the link, one minified ES module |
| `kit/hostlink-kit.iso` | 284672 | `f99001cf02b39fb1f3f714f095d369f6dbe542493fe21bd2b921436a2f82a600` | The Host Link Kit CD (setup, the helpers, AUTORUN.INF) |

The helper looks for `HL*.DLL` beside itself, so the guest programs go together into one folder (`C:\Quill\` in the QAGRR image). The test-only programs (`HLTEST*.DLL`, `HLBRK.EXE`, `HLCLIP.EXE`, `HOSTLINKW.EXE`, `HLTRAYT.EXE`, the audio probe) are never vendored.
