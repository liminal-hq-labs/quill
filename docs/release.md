# Releasing

How a Quill release is cut. The owner starts it: agents never push a tag, and never dispatch the workflow with `dry_run` off. The tag is the owner's act and the only gate, and nothing waits for a second approval once it is pushed (CI-6). Behaviour of the pipeline is in [`.github/workflows/release.yml`](../.github/workflows/release.yml) and [`disks.yml`](../.github/workflows/disks.yml); why it is built that way is CI-5 to CI-8 in [decisions.md](decisions.md).

## Table of contents

- [What a release carries](#what-a-release-carries)
- [Before you start](#before-you-start)
- [The order: dry run, candidate, final](#the-order-dry-run-candidate-final)
- [The changelog](#the-changelog)
- [What a dry run shows](#what-a-dry-run-shows)
- [Cutting a release](#cutting-a-release)
- [What the pipeline checks](#what-the-pipeline-checks)
- [Checked by the owner](#checked-by-the-owner)
- [Licence checklist](#licence-checklist)

## What a release carries

Eight files, named for the tag (`vX.Y.Z` or `vX.Y.Z-rc.N`), and GitHub's automatic source archives of the tag:

- `quill-vX.Y.Z-dos.img`, `quill-vX.Y.Z-w31.img` and `quill-vX.Y.Z-w95.img`: the three 1.44 MB installer floppies, labelled `QUILL DOS`, `QUILL W31` and `QUILL W95`. There is no all-in-one disk.
- `quill-vX.Y.Z-dos.zip`, `quill-vX.Y.Z-w31.zip` and `quill-vX.Y.Z-w95.zip`: the same files as each disk, for a machine that cannot write a floppy image.
- `SIZES.txt`: the free space, root files and pack contents of each disk, with every file's packed size.
- `SHA256SUMS`: the sum of each of the other seven files, written after they were named and checked again.

The release body is `docs/releases/X.Y.Z.md`, which must exist and not be empty. A candidate uses `docs/releases/X.Y.Z-rc.N.md` when it exists and the notes of the release it leads to otherwise, and its body begins by saying it is a release candidate.

Every release body then ends with a **`## Changelog`** section that nobody writes: GitHub's generated release notes for the changes since the previous release tag (CI-9). The hand-written file must not contain a Changelog heading; the plan refuses it.

## The changelog

- **Previous tag.** `scripts/release-plan.py` prints `previous_tag`: the closest earlier release tag in version order, where a candidate sorts before its final. `v0.1.0-rc.2` follows `v0.1.0-rc.1`; `v0.1.0` follows the latest candidate (so the final's changelog is what changed since the last candidate); `v0.2.0-rc.1` follows `v0.1.0` or a later patch release. Other tags are ignored.
- **First release.** With no earlier tag the section says "First release: no earlier tag" and links the history, instead of listing every change.
- **What it lists.** The job **Generate the changelog** calls GitHub's `releases/generate-notes` for the tag, the previous tag and the commit being released. It lists merged pull requests (not their commits) grouped by label, with authors and the compare link, as `.github/release.yml` says: Enhancements (`enhancement`), Fixes (`bug`), Documentation, Testing, CI and Build (`ci`, `build`, `chore`) and Other Changes; a pull request labelled `skip-changelog` or `internal` is left out. **A pull request that is not labelled falls under Other Changes, so label every pull request** (the repository already requires a label). A commit pushed straight to `main` is not listed by GitHub.
- **A dry run** shows the generated section in the job summary of **Generate the changelog**, and the assembled `release-notes.md` in the `release-assets` artefact ends with it. The call only returns text; GitHub asks for `contents: write` to make it, so this job has that permission and does nothing else.

## Before you start

1. The [licence checklist](#licence-checklist) below is ticked. The workflow cannot check it; pushing the tag is the statement that it is.
2. `main` holds the commit to release and CI is green on that very commit. The release looks for a successful `CI` run there and refuses without one.
3. The version is `X.Y.Z` everywhere: `make release-plan TAG=vX.Y.Z-rc.1` prints the plan and every disagreement. A candidate carries the final version (`0.1.0` for `v0.1.0-rc.1`); the suffix lives in the tag alone.
4. `docs/releases/X.Y.Z.md` is written, and says only what is in the build.
5. For `v0.1.0` (not the first candidate): the Windows 3.1 guideline checklist and the Windows Me VM install are done from the candidate's images (see [Checked by the owner](#checked-by-the-owner)).

## The order: dry run, candidate, final

1. **Dry run.** Dispatch **Actions → Release → Run workflow** from `main` with `dry_run` on (its default) and the version you intend. Nothing is tagged or published.
2. **Draft (optional).** Dispatch from `main` with `dry_run` off and `leave_draft` on. Everything is built and attached to a draft release you can open and check; it is not published and the tag name is not spent.
3. **Candidate.** Push `vX.Y.Z-rc.1`. It publishes as a GitHub **pre-release**: not the latest release, with a body that says it is a candidate. A problem is fixed on `main` and the next candidate is `-rc.2`. A tag is never moved.
4. **Final.** Push `vX.Y.Z`, or dispatch with `dry_run` off. It publishes as the latest release.

## What a dry run shows

A dry run runs the same jobs as a release and stops before the publish job, which it skips. It never creates a tag or a release. On a branch other than `main` it is allowed, to try a change to the release itself, and warns that the commit is not on `main`. It leaves:

- **The job summaries.** The plan (tag, version, notes, previous tag), the generated changelog, whether CI is green on the commit, the size table, the reproducibility result and the assembled files with their sizes and SHA-256 sums.
- **The workflow artefacts** `disks` (the first build's images and zips) and `release-assets` (the exact files and body a publish would attach), kept 7 days.

A dry run reports a missing notes file, a version that is not the tag's, a commit without a green CI run and DOS or Windows 3.x disks that two builds do not reproduce as warnings, so the rest of the pipeline can be seen before they are fixed. A publish is refused for each.

**It proves** that the disks build from source in the pinned `ci-dos` image, whether two builds give the same DOS and Windows 3.x sums (the Windows 95 disk is excluded, CI-8), that the DOS disk installs and uninstalls under DOSBox Staging and the Windows 95 disk under Wine, and that the files that would be attached exist and match their `SHA256SUMS`. **It does not prove** that the publish step works (`gh release create` with the token, the tag creation, the pre-release flag), that the repository's settings and any tag ruleset allow it, that the licence checklist is complete, or any of the [owner-run checks](#checked-by-the-owner).

## Cutting a release

1. **Push the tag.** From an up-to-date `main`: `git tag -s vX.Y.Z -m "Quill vX.Y.Z"` and `git push origin vX.Y.Z` (or `vX.Y.Z-rc.N`). The run starts by itself. Or dispatch it with `dry_run` off from `main`; the tag is created on that commit when the release is published.
2. Open the run. **Check the release** fails fast on a tag that is not `vX.Y.Z` or `vX.Y.Z-rc.N`, a commit that is not on `main`, missing or empty notes, a version that is not the tag's and a commit without a green CI run.
3. Wait for **Disks** (about an hour: two builds, then the installs). Read the job summary of **Assemble the release files**: the files, sizes and sums.
4. **Publish the release** runs when the files are assembled. It is the only job that changes anything. To stop a run, cancel it in Actions before that job starts. It makes a **draft**, attaches every file, checks that the count matches and only then publishes, so a failed upload leaves an invisible draft and no tag name is spent; **Re-run failed jobs** reuses that draft. With `leave_draft` it stops at the finished draft. A tag that already has a published release is refused: a published release is never changed, and a fix is the next candidate.
5. Open the new release and check `sha256sum -c SHA256SUMS` against a download.

## What the pipeline checks

| Check | Where |
|---|---|
| Tag shape, notes file (no Changelog heading), previous tag, tag version equals the Cargo workspace version, and every other version written down | `scripts/release-plan.py`, `scripts/check-version.py` (tested in `scripts/test_release_plan.py`) |
| Commit is on `main` | **Check the release** |
| `CI` is green on the commit | **Check CI on the commit** |
| Built from source in the pinned `ci-dos` image, no stand-ins | `disks.yml`, `installer/tools/stage.sh`, `build-disks.sh` |
| Labels, packs, byte-equal files, size budgets | `installer/tools/verify-disks.sh`, `size-gate.py` |
| A second build from a clean staging folder gives the same sums for the DOS and Windows 3.x images and zips. The Windows 95 image and zip are compared and only warned about, until the `lld-link` debug GUID in `QUILL32.EXE` is fixed (CI-8) | `disks.yml` (`reproducible`) |
| DOS installs and uninstalls (DOSBox Staging), Windows 95 installs and uninstalls (Wine); a skipped script fails | `disks.yml` (`install-checks`), `installer/tools/e2e-dos.sh`, `e2e-wine-w95.sh` |
| Eight files, sums written and checked after copying | **Assemble the release files** |
| Changelog since the previous tag | **Generate the changelog** (`contents: write`, to call the generator only) |
| Draft, upload, count check, publish; a published tag is refused | **Publish the release** (`contents: write`, here only) |

CI itself runs the version check and the plan's tests on every pull request (the `Version and release plan` job).

## Checked by the owner

The pipeline does not gate these. They are recorded in the release notes.

- **Windows 3.1 guideline checklist** (mnemonics, ellipses, greying, keyboard-only use): required for `v0.1.0`, not for the first candidate. The Win16 install runs in DOSBox-X for the owner; CI has no Windows 3.11.
- **Windows Me VM install** from the candidate's images: required for `v0.1.0`, not for the first candidate.
- **386SX timing and 4 MB memory:** recorded, not a gate.
- **Real hardware, Windows 98 and Me runs:** can wait.
- **Pages go-live:** separate from the release; the try pages deploy by their own workflow.

## Licence checklist

The owner ticks each line before pushing a tag. Pushing the tag is the statement that all are done.

- [ ] Quill's own licence texts (`LICENCE.TXT`, `LICENCE-FULL.TXT`) are on each disk and match the repository's `LICENSE-APACHE` and `LICENSE-MIT`.
- [ ] A third-party notices file on each disk covers CWSDPMI (redistributed as the DOS extender stub, with its licence and where to get its source), the SCOWL word lists the dictionaries are built from, and the Desk fonts, and is installed by the installer.
- [ ] Every Liminal Installer runtime on the disks is covered by the notices (the installer is Apache-2.0 OR MIT).
- [ ] No Microsoft file is on any disk or in any zip. The disks hold Quill's programs, the installer's runtimes, the dictionaries and the fonts.
- [ ] The release notes say it is an experiment, what is not in it (no DOS help yet) and the known installer faults.
- [ ] The Windows 95 and Windows 3.x programs name no trademark in a way that suggests endorsement.
- [ ] The source is the tag: GitHub's automatic archives hold everything the images were built from, and the pinned installer commit (`installer/liminst.rev`) is public.
