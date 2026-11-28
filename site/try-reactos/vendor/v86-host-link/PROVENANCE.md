# Provenance of the vendored Host Link

Everything in this folder was built from one commit of the `v86-host-link` repository, which is public on GitHub, and copied here by `tools/fetch-v86-host-link.sh`. Quill never edits these files: a fix goes to `v86-host-link` first and comes back by running the script again. `tools/check-v86-host-link.sh` holds every file to `SHA256SUMS` and fails on a test-only file.

- **Repository:** `https://github.com/liminal-hq-labs/v86-host-link` (the local checkout is `~/source/liminal-hq-labs/v86-host-link`)
- **Commit:** `f2fd791e20273d64d54ad0df4f0337df94731d64` (Tell channel modules when the page says hello, and keep tools in step (#1))
- **Licence:** Apache-2.0 OR MIT, the repository's own
- **Built with:** `make win32` (the guest programs: Rust, no C compiler, no C library, a Pentium target; the budgets and the import and instruction scans are that command's checks), `make kit` (the Host Link Kit CD, `kit/dist/hostlink-kit.iso`) and `bun run check:built` in `page/` (the module is the one the repository commits, shown equal to what its package builds)

| File | Bytes | SHA-256 | What it is |
|---|---:|---|---|
| `guest/HLAUDIO.DLL` | 8704 | `c7469c65073323bbeaada1ed7e5f30a51da2ced7e9f25eca14c90cfa2d6f3c13` | The audio module |
| `guest/HLLOG.DLL` | 5632 | `7819dbace33b103f563dae049e9cfd86f8beab7a96b4bb22023a7345e6d3f47a` | The log module |
| `guest/HLPOWER.DLL` | 6656 | `ceb5edad2c4b37e610862c54fde058f7a9f8c0381b21e8ca232efda9b3dca63a` | The power module |
| `guest/HLSYS.DLL` | 7680 | `dec3cc3b6b24ff1a6294dc35669b11346673c39efcf20065e978ce8950713563` | The system information module |
| `guest/HLTRAY.EXE` | 15872 | `bc12a89a050f7064ba8189184c1f03adebfea321666659df08cc836974d1da15` | The tray icon and the Sound card window |
| `guest/HOSTLINK.EXE` | 34816 | `76be1d7883363c4caa4312c0faffba7fdf766abd83eed8d52b54f4b9a6077ef6` | The guest helper: owns COM1, the clipboard, files, time and the screen's size, and loads the modules |
| `host-link.js` | 39687 | `0d03ac0f652ce8f73955bafc7472b7c8a0577b8983557ac57d2ba8e84b0b98d7` | The page's end of the link, one minified ES module |
| `kit/hostlink-kit.iso` | 260096 | `f0cda475f176f5e98507af7be2df63abe1bd66025f65ce5b3d5dd725871589eb` | The Host Link Kit CD (setup, the helpers, AUTORUN.INF) |

The helper looks for `HL*.DLL` beside itself, so the guest programs go together into one folder (`C:\Quill\` in the QAGRR image). The test-only programs (`HLTEST*.DLL`, `HLBRK.EXE`, `HLCLIP.EXE`, `HOSTLINKW.EXE`, `HLTRAYT.EXE`, the audio probe) are never vendored.
