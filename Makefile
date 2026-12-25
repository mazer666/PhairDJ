# PhairDJ — local developer entry points and the single definition of
# the CI gate.
#
# Every target of this file is what the CI pipeline runs: the workflow
# calls these targets and never repeats a command of its own.  A
# developer can therefore reproduce the gate locally before pushing, and
# the two gates cannot drift apart.
#
# The steps of a gate run one after the other and not as parallel
# prerequisites: two cargo processes in the same workspace wait for the
# package-cache lock of each other.

.PHONY: ci ci-rust rust-gate fmt lint test dsp-verify native test-native ctest-native structure licenses audit coverage docs build run package-macos clean

export PHAIRDJ_AUDIO_LIB_DIR := $(CURDIR)/engines/phairdj-audio/native/build
export LD_LIBRARY_PATH := $(CURDIR)/engines/phairdj-audio/native/build
export DYLD_LIBRARY_PATH := $(CURDIR)/engines/phairdj-audio/native/build
export DEVELOPER_DIR := /Applications/Xcode.app/Contents/Developer

# Whether CMake fetches GoogleTest at configure time.
# The sandbox has no network access; the release machine has it.  The
# Rust workspace build does not need GoogleTest.
PHAIRDJ_FETCH_GTEST ?= ON

# Full gate: the whole release path.
#
# The vulnerability audit is a job of its own in the pipeline, because
# it needs a different tool (cargo-audit); the other gates are here.
ci:
	$(MAKE) structure
	$(MAKE) native
	$(MAKE) rust-gate
	$(MAKE) ctest-native
	$(MAKE) dsp-verify
	$(MAKE) licenses

# Rust-only gate for environments without the native audio toolchain.
#
# The licence gate belongs to this gate as well — a dependency whose
# licence does not fit with AGPL-3.0-or-later must not reach a release
# through the short path.
ci-rust:
	$(MAKE) structure
	$(MAKE) fmt-check
	$(MAKE) lint
	$(MAKE) licenses
	$(MAKE) test

# The Rust gate: format, lint, test.
#
# The native engine must be built before the test suite runs: the
# desktop crate links against it.
rust-gate:
	$(MAKE) fmt-check
	$(MAKE) lint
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

# The DSP gate: the offline render-and-analyse suite of the audio engine.
#
# The two targets of the gate are the offline acceptance suite of the
# engine (`tests/dsp_acceptance`) and the test of the crossfader curves
# (`tests/m5_xfader_curve`).  They run one after the other and not as
# parallel prerequisites: two cargo processes in the same workspace wait
# for the package-cache lock of each other, and the tests measure the
# material of the decks in the temporary directory of the test signals.
#
# Both targets run with a single test thread: the offline render takes
# the frames of a deck out of its ring buffer, and a second thread would
# take the frames of the other test out of the same buffer.
#
# The native library must be built before (the target `native` does
# that): `PHAIRDJ_AUDIO_LIB_DIR` and `DYLD_LIBRARY_PATH` are exported at
# the top of this file, and the Rust facade links against the library
# they point to.
dsp-verify:
	cargo test -p phairdj-audio --test dsp_acceptance -- --test-threads=1 --nocapture
	cargo test -p phairdj-audio --test m5_xfader_curve -- --test-threads=1 --nocapture

# Build the native audio engine.
native:
	cmake -B engines/phairdj-audio/native/build engines/phairdj-audio/native \
		-DCMAKE_BUILD_TYPE=Release \
		-DPHAIRDJ_FETCH_GTEST=$(PHAIRDJ_FETCH_GTEST)
	cmake --build engines/phairdj-audio/native/build --parallel 2

# Build and test the native audio engine.
test-native:
	$(MAKE) native
	$(MAKE) ctest-native

# Run the test suite of the native audio engine.
#
# The engine must be built before: the target `native` does that.
ctest-native:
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

# Measure the test coverage (requires cargo-llvm-cov).
coverage:
	cargo llvm-cov --workspace --all-features --lcov --output-path lcov.info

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
