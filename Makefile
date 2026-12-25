# PhairDJ — local developer entry points.
#
# Every target mirrors what the CI runs, so a developer can reproduce the
# gate locally before pushing.

.PHONY: ci ci-rust fmt lint test test-native structure licenses audit docs build run package-macos clean

export PHAIRDJ_AUDIO_LIB_DIR := $(CURDIR)/engines/phairdj-audio/native/build
export LD_LIBRARY_PATH := $(CURDIR)/engines/phairdj-audio/native/build
export DYLD_LIBRARY_PATH := $(CURDIR)/engines/phairdj-audio/native/build
export DEVELOPER_DIR := /Applications/Xcode.app/Contents/Developer

# Full gate, identical to the CI pipeline.
# The steps run one after the other, so that two cargo processes never
# compete for the package-cache lock of the workspace.
ci:
	$(MAKE) structure
	$(MAKE) fmt-check
	$(MAKE) lint
	$(MAKE) test
	$(MAKE) test-native
	$(MAKE) licenses

# Rust-only gate for environments without the native audio toolchain.
#
# The steps run one after the other and not as parallel prerequisites:
# two cargo processes in the same workspace wait for the package-cache
# lock of each other.  The licence gate belongs to this gate as well —
# a dependency whose licence does not fit with AGPL-3.0-or-later must
# not reach a release through the short path.
ci-rust:
	$(MAKE) structure
	$(MAKE) fmt-check
	$(MAKE) lint
	$(MAKE) licenses
	$(MAKE) test

# Format all sources.
fmt:
	cargo fmt --all

# Verify formatting without changing files.
fmt-check:
	cargo fmt --all -- --check

# Lint with warnings as errors.
lint:
	cargo clippy --workspace --all-targets --all-features -- -D warnings

# Run the Rust test suite.
test:
	cargo test --workspace --all-features

# Build and test the native audio engine.
test-native:
	cmake -B engines/phairdj-audio/native/build engines/phairdj-audio/native -DCMAKE_BUILD_TYPE=Release
	cmake --build engines/phairdj-audio/native/build --parallel
	cd engines/phairdj-audio/native/build && ctest --output-on-failure

# Structural gate: topology, licences, headers, file length, version.
structure:
	bash scripts/validate-repo.sh

# Dependency licence audit (requires cargo-deny).
# The check reads the Cargo.lock of the repository and the local registry
# cache; it does not fetch anything from the network.
licenses:
	cargo deny check licenses

# Vulnerability audit (requires cargo-audit).
audit:
	cargo audit

# Build the API documentation.
docs:
	cargo doc --workspace --no-deps

# Build the desktop application.
build:
	cargo build -p phairdj-desktop --release

# Run the desktop application.
run:
	cargo run -p phairdj-desktop

# Build the standalone macOS application bundle (PLATFORM-002).
# The bundle is target/package/PhairDJ.app and starts from the Finder
# without DYLD_LIBRARY_PATH.
package-macos:
	bash scripts/package-macos.sh

clean:
	cargo clean
	rm -rf engines/phairdj-audio/native/build
	rm -rf target/package
