# Provenance of the vendored Ghostwriter screen saver

`AGQUILL.SCR` is Quill Ghostwriter, the sixth Afterglow screen saver, which ships only in Quill's remix of Afterglow for ReactOS (the Try Quill on ReactOS page) and in Quill's installers. Quill never edits it: a new build comes from `afterglow-savers` and replaces the file, `SHA256SUMS` and this page together. `tools/check-vendored-saver.sh` holds the file to `SHA256SUMS`, and `site/try-reactos/remix/build-with-remix.sh` checks the sum again before it goes into the image.

- **Repository:** `https://github.com/liminal-hq-labs/afterglow-savers`, public
- **Commit:** `d99859406032da2dc36dc0b24d5e9fa29986e01f` (Show the Cracktro's words only when asked and check the savers in ReactOS (#6)), the commit the Afterglow savers build in `reactos-liminal` pinned when this file was built
- **Licence:** Apache-2.0 OR MIT, the repository's own; the licence texts that go into the image are in `site/try-reactos/remix/licences/ghostwriter/`
- **Built with:** `reactos-liminal`'s savers build for the `i586` Win32 target (Rust, no C library, a Pentium target); the file is the one in `qagrr/qagrr.toml` under `[builds.afterglow-savers.outputs]`

| File | Bytes | SHA-256 |
|---|---:|---|
| `AGQUILL.SCR` | 172032 | `b8dbb9eece27e9ef4540debd8aed5943f293cdf05fd14681f785666889c4e74a` |

The commit is the one recorded in the build recipe's lock; the binary was **not** rebuilt from it when it was vendored, so the sum is the build's own, not a reproduction. The corresponding source is the commit above.
