# Provenance of the vendored Host Link

Everything in this folder was built from one commit of the `v86-host-link` repository, which is public on GitHub, and copied here by `tools/fetch-v86-host-link.sh`. Quill never edits these files: a fix goes to `v86-host-link` first and comes back by running the script again. `tools/check-v86-host-link.sh` holds every file to `SHA256SUMS` and fails on a test-only file.

- **Repository:** `git@github.com:liminal-hq-labs/v86-host-link.git` (the local checkout is `~/source/liminal-hq-labs/v86-host-link`)
- **Commit:** `fc5ac381c23fe62223071a9505b082371a6b629f` (Add a Clock tab to the status window and use standard buttons (#12))
- **Licence:** Apache-2.0 OR MIT, the repository's own
- **Built with:** `make win32` (the guest programs: Rust, no C compiler, no C library, a Pentium target; the budgets and the import and instruction scans are that command's checks), `make kit` (the Host Link Kit CD, `kit/dist/hostlink-kit.iso`) and `bun run check:built` in `page/` (the module is the one the repository commits, shown equal to what its package builds)

| File | Bytes | SHA-256 | What it is |
|---|---:|---|---|
| `guest/HLAUDIO.DLL` | 8704 | `edee7195aaeb161db6a27ddc7fb400855de087f12c46ded055c49393c02ecc9f` | The audio module |
| `guest/HLLOG.DLL` | 5632 | `729ed395094d6bf84834fa157571ec02f660eaeeffb604af44d45125d73518f1` | The log module |
| `guest/HLPOWER.DLL` | 6656 | `a106a507278b1a19c9f1e10bba4557de75dab2794f564f1d8796f1a8c93fe1f8` | The power module |
| `guest/HLSYS.DLL` | 7680 | `e9688edd967e534d4a7c2eb207c2a1716c73e6f52573f536e6ff24bf29b301a5` | The system information module |
| `guest/HLTIME.DLL` | 7680 | `3b5ab3b061b62094e5eec3012f49a44025a35a52ed7d01599d974a0cf262b18d` | The time zone module |
| `guest/HLTRAY.EXE` | 29184 | `7b8434d7e97a0b142549d1eb097a30a3dda2cc3ff01790ad9f5c254005b2ff8e` | The tray icon and the Sound card window |
| `guest/HOSTLINK.EXE` | 37376 | `7e25ac99dbe4d9842e91f62d0a69ec5e88c28f64974d01b8f55b42f3aa18d170` | The guest helper: owns COM1, the clipboard, files, time and the screen's size, and loads the modules |
| `host-link.js` | 40571 | `71bfbf8deb22c95800c69b163ee84c676814bd13a1878ce693501bd3b5924de9` | The page's end of the link, one minified ES module |
| `kit/hostlink-kit.iso` | 290816 | `ff0d49ba9701dacc44bf5e9efd92cf826bde3cf67a3a668fcbc35c952e203eaf` | The Host Link Kit CD (setup, the helpers, AUTORUN.INF) |

The helper looks for `HL*.DLL` beside itself, so the guest programs go together into one folder (`C:\Quill\` in the QAGRR image). The test-only programs (`HLTEST*.DLL`, `HLBRK.EXE`, `HLCLIP.EXE`, `HOSTLINKW.EXE`, `HLTRAYT.EXE`, the audio probe) are never vendored.
