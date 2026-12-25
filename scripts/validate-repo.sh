#!/usr/bin/env bash
# validate-repo.sh — structural gate for the PhairDJ repository.
#
# Checks that cannot be expressed as a Rust test:
#   * workspace topology and dependency direction between layers
#   * licence headers and workspace licence inheritance
#   * absence of the retired TypeScript frontend
#   * retired identifiers (pdj_*, PhraseDJ) outside the legacy archive
#   * file length limits (CODE-001)
#   * version consistency between VERSION, Cargo.toml and the changelog
#
# The script runs on the macOS default shell (/bin/bash, Bash 3.2), so it must
# not use associative arrays or other Bash 4 only features.
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

failures=0

fail() {
  printf 'FAIL  %s\n' "$1" >&2
  failures=$((failures + 1))
}

ok() {
  printf 'ok    %s\n' "$1"
}

# The source files that belong to the repository.
#
# The CMake output directory of the native engine is pruned: it is a gitignored
# build artefact that holds vendored third-party code (GoogleTest) and CMake
# compiler probes.  Those files are generated, never hand-edited, and carry
# their own upstream licences — they are not repository sources.  Every other
# file below the layer directories is scanned, tracked or not.
repo_sources() {
  find core engines formats platform apps \
    -path '*/native/build' -prune -o \
    -type f \( -name '*.rs' -o -name '*.cpp' -o -name '*.hpp' -o -name '*.h' \) -print \
    | sort
}

# ---------------------------------------------------------------------------
# 1. Topology
# ---------------------------------------------------------------------------
for layer in core engines formats platform apps; do
  if [[ ! -d "$layer" ]]; then
    fail "missing workspace layer: $layer"
  else
    ok "layer present: $layer"
  fi
done

for stray in crates native tools; do
  if [[ -e "$stray" ]]; then
    fail "retired top-level directory still present: $stray"
  fi
done

# ---------------------------------------------------------------------------
# 2. Dependency direction
# ---------------------------------------------------------------------------
# macOS ships Bash 3.2, which has no associative arrays.  The allowed
# dependency layers are therefore provided by a helper function instead of a
# `declare -A` map.  The permitted sets are unchanged.
allowed_layers() {
  case "$1" in
    core)     printf '%s\n' "core" ;;
    formats)  printf '%s\n' "core formats" ;;
    engines)  printf '%s\n' "core formats engines" ;;
    platform) printf '%s\n' "core formats engines platform" ;;
    apps)     printf '%s\n' "core formats engines platform apps" ;;
    *)        printf '%s\n' "" ;;
  esac
}

while IFS= read -r manifest; do
  crate_dir="$(dirname "$manifest")"
  layer="$(basename "$(dirname "$crate_dir")")"
  crate_name="$(basename "$crate_dir")"
  allowed="$(allowed_layers "$layer")"
  [[ -n "$allowed" ]] || continue

  while IFS= read -r dep; do
    dep_layer="${dep%%/*}"
    if [[ " $allowed " != *" $dep_layer "* ]]; then
      fail "$crate_name must not depend on $dep (layer $dep_layer is not allowed for $layer)"
    fi
  done < <(grep -oE 'path = "\.\./\.\./[a-z]+/[a-z0-9-]+"' "$manifest" \
           | sed -E 's|path = "\.\./\.\./([a-z]+/[a-z0-9-]+)"|\1|' \
           | sort -u)
done < <(find core engines formats platform apps -mindepth 2 -maxdepth 2 -name Cargo.toml | sort)

# ---------------------------------------------------------------------------
# 3. Licence inheritance
# ---------------------------------------------------------------------------
while IFS= read -r manifest; do
  if ! grep -q 'license.workspace = true' "$manifest"; then
    fail "$manifest does not inherit the workspace licence"
  fi
  if ! grep -q 'publish.workspace = true' "$manifest"; then
    fail "$manifest does not inherit publish = false"
  fi
done < <(find core engines formats platform apps -mindepth 2 -maxdepth 2 -name Cargo.toml)

if ! grep -q 'license = "AGPL-3.0-or-later"' Cargo.toml; then
  fail "the workspace licence must be AGPL-3.0-or-later"
fi

# ---------------------------------------------------------------------------
# 4. Licence headers in sources
# ---------------------------------------------------------------------------
missing_header=0
while IFS= read -r source; do
  if ! head -5 "$source" | grep -q 'SPDX-License-Identifier: AGPL-3.0-or-later'; then
    missing_header=$((missing_header + 1))
    printf 'FAIL  missing SPDX licence header: %s\n' "$source" >&2
  fi
done < <(repo_sources)
if [[ "$missing_header" -eq 0 ]]; then
  ok "all source files carry the AGPL licence header"
fi

# ---------------------------------------------------------------------------
# 5. No web view in the desktop shell
# ---------------------------------------------------------------------------
# The interface is plain Rust. A web view would bring a browser runtime and a
# script bundle into the application; neither is allowed.
if grep -nE '^[[:space:]]*(wry|tauri|webkit2gtk|servo|electron|deno_core|boa_engine)[[:space:]]*='      apps/desktop/Cargo.toml >/dev/null 2>&1; then
  grep -nE '^[[:space:]]*(wry|tauri|webkit2gtk|servo|electron|deno_core|boa_engine)[[:space:]]*='      apps/desktop/Cargo.toml >&2 || true
  fail "the desktop shell must not depend on a web view"
else
  ok "the desktop shell has no web view dependency"
fi

# ---------------------------------------------------------------------------
# 5. No TypeScript frontend
# ---------------------------------------------------------------------------
# UI-001 criterion 1 names the script bundle as well: the interface is Rust,
# so no TypeScript and no JavaScript may enter the repository.
if git ls-files | grep -qE '\.(ts|tsx|js|jsx|mjs|cjs)$'; then
  git ls-files | grep -E '\.(ts|tsx|js|jsx|mjs|cjs)$' >&2 || true
  fail "script sources are not allowed in this repository"
else
  ok "no TypeScript or JavaScript sources"
fi

# ---------------------------------------------------------------------------
# 6. Retired identifiers
# ---------------------------------------------------------------------------
# The retired identifier prefix must not survive anywhere. The historical
# product name may still appear in prose (the archive, the change log), but
# never in code, configuration or the continuous integration.
# The retired identifier prefix must not survive in code, in configuration
# and in file names. The change log and the archive may name the old
# identifiers on purpose.
if git grep -In -E '\bpdj[_:-]' -- ':!docs/legacy' ':!Cargo.lock' ':!*.md'      ':!scripts/validate-repo.sh' >/dev/null 2>&1; then
  git grep -In -E '\bpdj[_:-]' -- ':!docs/legacy' ':!Cargo.lock' ':!*.md'      ':!scripts/validate-repo.sh' >&2 || true
  fail "retired identifier prefix pdj_ found in code or configuration"
else
  ok "no retired identifier prefix in code or configuration"
fi

if git ls-files | grep -E 'pdj[_:-]' >/dev/null 2>&1; then
  git ls-files | grep -E 'pdj[_:-]' >&2 || true
  fail "a file name still carries the retired identifier prefix"
else
  ok "no file name carries the retired identifier prefix"
fi

if git grep -In -E 'PhraseDJ|phrasedj' -- ':!docs/legacy' ':!Cargo.lock' ':!scripts/validate-repo.sh'      ':!*.md' >/dev/null 2>&1; then
  git grep -In -E 'PhraseDJ|phrasedj' -- ':!docs/legacy' ':!Cargo.lock' ':!scripts/validate-repo.sh'      ':!*.md' >&2 || true
  fail "retired product name found outside the documentation"
else
  ok "no retired product name in code or configuration"
fi

# ---------------------------------------------------------------------------
# 7. File length (CODE-001)
# ---------------------------------------------------------------------------
while IFS= read -r source; do
  lines="$(wc -l < "$source")"
  if [[ "$lines" -gt 900 ]]; then
    fail "$source has $lines lines (hard maximum 900)"
  elif [[ "$lines" -gt 600 ]]; then
    printf 'WARN  %s has %s lines (target is at most 600)\n' "$source" "$lines" >&2
  fi
done < <(repo_sources)

# ---------------------------------------------------------------------------
# 8. Version consistency
# ---------------------------------------------------------------------------
version_file="$(cat VERSION)"
workspace_version="$(grep -m1 '^version = ' Cargo.toml | sed -E 's/version = "(.*)"/\1/')"
if [[ "$version_file" != "$workspace_version" ]]; then
  fail "VERSION ($version_file) and the workspace version ($workspace_version) differ"
else
  ok "version consistent: $version_file"
fi

# ---------------------------------------------------------------------------
# 9. Real-time safety of the audio callback
# ---------------------------------------------------------------------------
# The audio callback of the native engine runs under a real-time deadline:
# it may not allocate, may not take a lock and may not block.  The audit
# lives in its own script, because it has to parse the C++ sources and
# follow the braces of the realtime functions.
if bash scripts/check-rt-safety.sh; then
  ok "the audio callback paths are free of realtime-unsafe primitives"
else
  fail "the audio callback paths contain a realtime-unsafe primitive"
fi

if [[ "$failures" -gt 0 ]]; then
  printf '\n%s structural check(s) failed.\n' "$failures" >&2
  exit 1
fi

printf '\nAll structural checks passed.\n'
