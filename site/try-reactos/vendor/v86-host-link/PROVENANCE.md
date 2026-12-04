# Provenance of the vendored Host Link

Everything in this folder was built from one commit of the `v86-host-link` repository, which is public on GitHub, and copied here by `tools/fetch-v86-host-link.sh`. Quill never edits these files: a fix goes to `v86-host-link` first and comes back by running the script again. `tools/check-v86-host-link.sh` holds every file to `SHA256SUMS` and fails on a test-only file.

- **Repository:** `git@github.com:liminal-hq-labs/v86-host-link.git` (the local checkout is `~/source/liminal-hq-labs/v86-host-link`)
- **Commit:** `c962613e12963c7d3b1a21f36c475ae97cff260e` (Give the Host Link Status window an icon and a truthful Power row (#10))
- **Licence:** Apache-2.0 OR MIT, the repository's own
- **Built with:** `make win32` (the guest programs: Rust, no C compiler, no C library, a Pentium target; the budgets and the import and instruction scans are that command's checks), `make kit` (the Host Link Kit CD, `kit/dist/hostlink-kit.iso`) and `bun run check:built` in `page/` (the module is the one the repository commits, shown equal to what its package builds)

| File | Bytes | SHA-256 | What it is |
|---|---:|---|---|
| `guest/HLAUDIO.DLL` | 8704 | `e8952bd8fef37d24912593c6f4f5a64af86fe4f717ad5f6ded0b02da0ce7ef2f` | The audio module |
| `guest/HLLOG.DLL` | 5632 | `97750ae12fc06e9f72f8b8ac6d31e70ff42addf74fa9f9e836019644598088a3` | The log module |
| `guest/HLPOWER.DLL` | 6656 | `58f8475e23ce99183d8f1dccbe98e0f3450c3b444e6e17c762f21accf208dd32` | The power module |
| `guest/HLSYS.DLL` | 7680 | `6ebba564403c222f54afcd01b914492ddc3cd570b1b53690d4b61ce46d29851d` | The system information module |
| `guest/HLTRAY.EXE` | 26624 | `32b0da2010f40cfc28d87bb1ba7f2a365f9634ca8bcaeb7a9649e33c238f1226` | The tray icon and the Sound card window |
| `guest/HOSTLINK.EXE` | 37376 | `42c400ac3ed75a12680ff74555eb55557c4ecf97f47a709f7ccff2c51a9526ea` | The guest helper: owns COM1, the clipboard, files, time and the screen's size, and loads the modules |
| `host-link.js` | 39811 | `b9f72be6acc0c953b24896a74177582b8328416b19cd0d4a12786ba4e773ac74` | The page's end of the link, one minified ES module |
| `kit/hostlink-kit.iso` | 284672 | `371e4a9f4ba090e74184c66385b235e9cae38ddc09352c4fb9080169eeaa19dc` | The Host Link Kit CD (setup, the helpers, AUTORUN.INF) |

The helper looks for `HL*.DLL` beside itself, so the guest programs go together into one folder (`C:\Quill\` in the QAGRR image). The test-only programs (`HLTEST*.DLL`, `HLBRK.EXE`, `HLCLIP.EXE`, `HOSTLINKW.EXE`, `HLTRAYT.EXE`, the audio probe) are never vendored.
