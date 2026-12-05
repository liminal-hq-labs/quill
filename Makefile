# The single local gate: everything that runs without an emulator.
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT

.PHONY: installer disks sizes installer-dos installer-w31 installer-w95 installer-wine-w95 dos gtk validate fmt clippy test headers floats layers ids unicode-docs unicode goldens wasm bare release-plan

validate: fmt clippy test headers floats layers ids unicode-docs unicode sizes magic wasm bare
	@echo "validate: ok"

fmt:
	cargo fmt --all -- --check

clippy:
	cargo clippy --workspace --all-targets --locked -- -D warnings

test:
	cargo nextest run --workspace --locked
	cargo nextest run -p quill-host --features long-names --test names --test autosave_modes --locked

headers:
	bash scripts/check-headers.sh

floats:
	bash scripts/check-no-floats.sh

# The pixel surface must build for the browser: no_std plus alloc, no operating system.
wasm:
	rustup target add wasm32-unknown-unknown
	cargo check --target wasm32-unknown-unknown -p quill-paint --features pixel --locked

# The job crate must build with no operating system and no allocator: `x86_64-unknown-none` has neither.
bare:
	rustup target add x86_64-unknown-none
	cargo build --release --target x86_64-unknown-none -p quill-job --locked

layers:
	python3 -I scripts/check-layers.py

# The Unicode tables: regenerated from the UCD when ~/.cache/quill-ucd/16.0.0/ has it (see assets/unicode/README.txt), otherwise
# UNITAB.BIN is checked against the committed Rust tables, which is what CI does.
unicode:
	python3 -I scripts/gen-unicode.py --check

ids:
	python3 -I scripts/test_check_ids.py
	python3 -I scripts/check-ids.py

magic:
	bash scripts/check-magic.sh

# The Unicode test documents are generated, and the frozen .QLD 1.0 reader is never edited.
unicode-docs:
	python3 -I scripts/gen-unicode-docs.py --check
	bash scripts/check-frozen-reader.sh

# Rewrites the goldens from the current code. Review the diff like code.
goldens:
	QUILL_UPDATE_GOLDEN=1 cargo nextest run --workspace --locked

# The DOS runtime: format, lints, build and the headless DOSBox golden comparison (fetches the tools first).
installer:
	bash installer/tools/check.sh

disks:
	bash installer/tools/build-disks.sh --stage
	bash installer/tools/verify-disks.sh

# The size gate's own tests (installer/budgets.toml is the one file of budgets); `make disks` runs the gate on real disks.
sizes:
	python3 -I installer/tools/test_size_gate.py

installer-dos:
	bash dos/tools/fetch-tools.sh
	bash installer/tools/e2e-dos.sh

# Needs a Windows 3.11 tree: W31_TREE, or the play harness's base.
installer-w31:
	bash installer/tools/e2e-w31.sh

# Needs the Windows 95 base image of Liminal Installer's test bed (W95_BASE_DIR).
installer-w95:
	bash installer/tools/e2e-w95.sh

# The real SETUP.EXE under Wine (needs `make disks` first): Print to PDF ticked and unticked, the installed program, the uninstall.
installer-wine-w95:
	bash installer/tools/e2e-wine-w95.sh
	bash installer/tools/e2e-wine-assoc.sh

# What a release of TAG (vX.Y.Z or vX.Y.Z-rc.N) would check, without building anything: the tag's shape, the notes and the version
# (scripts/release-plan.py), then every version written down (scripts/check-version.py). The release workflow runs the same code.
# Missing notes or a version that is not the tag's are reported rather than refused, as in a dry run.
release-plan:
	python3 -I scripts/test_release_plan.py
	python3 -I scripts/check-version.py
	@test -n "$(TAG)" || { echo "usage: make release-plan TAG=v0.1.0-rc.1" >&2; exit 2; }
	python3 -I scripts/release-plan.py "$(TAG)" --dry-run

# The GTK4 client has its own workspace and needs the GTK4 development files, so it is not part of `validate`.
gtk:
	cd linux/quill-gtk && cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings && cargo test --locked

dos:
	bash dos/tools/fetch-tools.sh
	bash dos/check.sh
