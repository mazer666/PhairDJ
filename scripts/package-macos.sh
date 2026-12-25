#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# Copyright (C) 2026 mazer666
#
# package-macos.sh — build the standalone macOS application bundle.
#
# The bundle is `target/package/PhairDJ.app`.  It is self-contained: the
# executable finds the native engine through `@executable_path`, so the
# application starts from the Finder without `DYLD_LIBRARY_PATH` and
# without a development toolchain on the machine.
#
# The script runs on the macOS default shell (/bin/bash, Bash 3.2), so it
# must not use associative arrays or other Bash 4 only features.
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

# ---------------------------------------------------------------------------
# Layout
# ---------------------------------------------------------------------------

bundle_dir="$repo_root/target/package/PhairDJ.app"
contents_dir="$bundle_dir/Contents"
macos_dir="$contents_dir/MacOS"
frameworks_dir="$contents_dir/Frameworks"
resources_dir="$contents_dir/Resources"

native_build_dir="$repo_root/engines/phairdj-audio/native/build"
engine_dylib="$native_build_dir/libphairdj_audio.dylib"
release_binary="$repo_root/target/release/phairdj"

bundle_identifier="io.PhairDJ.PhairDJ"
bundle_name="PhairDJ"
bundle_executable="phairdj"

# The engine is addressed relative to the executable, so the engine and
# every library it needs travel with the application.
engine_reference="@executable_path/../Frameworks/libphairdj_audio.dylib"

log() {
  printf '==> %s\n' "$1"
}

fail() {
  printf 'ERROR  %s\n' "$1" >&2
  exit 1
}

# ---------------------------------------------------------------------------
# Version
# ---------------------------------------------------------------------------

version="$(tr -d '[:space:]' < VERSION)"
[[ -n "$version" ]] || fail "VERSION is empty"

# ---------------------------------------------------------------------------
# Build
# ---------------------------------------------------------------------------

log "building the native audio engine"
if [[ ! -f "$native_build_dir/CMakeCache.txt" ]]; then
  # The packaging build needs no test binaries, and GoogleTest is fetched
  # from the network — the packaging must work without network access.
  cmake -B "$native_build_dir" "$repo_root/engines/phairdj-audio/native" \
    -DCMAKE_BUILD_TYPE=Release -DPHAIRDJ_FETCH_GTEST=OFF
fi
cmake --build "$native_build_dir" --parallel 2

log "building the desktop application"
PHAIRDJ_AUDIO_LIB_DIR="$native_build_dir" \
  cargo build -p phairdj-desktop --release --jobs 2

[[ -f "$release_binary" ]] || fail "the release binary is missing: $release_binary"
[[ -f "$engine_dylib" ]] || fail "the engine library is missing: $engine_dylib"

# ---------------------------------------------------------------------------
# Bundle skeleton
# ---------------------------------------------------------------------------

log "assembling the bundle"
rm -rf "$bundle_dir"
mkdir -p "$macos_dir" "$frameworks_dir" "$resources_dir"

# ---------------------------------------------------------------------------
# Info.plist
# ---------------------------------------------------------------------------

log "writing Info.plist"
cat > "$contents_dir/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key>
    <string>en</string>
    <key>CFBundleExecutable</key>
    <string>$bundle_executable</string>
    <key>CFBundleIconFile</key>
    <string>PhairDJ.icns</string>
    <key>CFBundleIdentifier</key>
    <string>$bundle_identifier</string>
    <key>CFBundleInfoDictionaryVersion</key>
    <string>6.0</string>
    <key>CFBundleName</key>
    <string>$bundle_name</string>
    <key>CFBundleDisplayName</key>
    <string>$bundle_name</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>$version</string>
    <key>CFBundleVersion</key>
    <string>$version</string>
    <key>LSApplicationCategoryType</key>
    <string>public.app-category.music</string>
    <key>LSMinimumSystemVersion</key>
    <string>13.0</string>
    <key>NSPrincipalClass</key>
    <string>NSApplication</string>
    <key>NSHighResolutionCapable</key>
    <true/>
    <key>NSMicrophoneUsageDescription</key>
    <string>PhairDJ asks for the microphone only when you enable an audio input device.</string>
    <key>NSSupportsAutomaticGraphicsSwitching</key>
    <true/>
</dict>
</plist>
PLIST

# ---------------------------------------------------------------------------
# Executable and engine
# ---------------------------------------------------------------------------

log "copying the executable and the engine"
cp "$release_binary" "$macos_dir/$bundle_executable"
chmod +x "$macos_dir/$bundle_executable"
cp "$engine_dylib" "$frameworks_dir/libphairdj_audio.dylib"
chmod +x "$frameworks_dir/libphairdj_audio.dylib"

# The shipped configuration is part of the bundle.  The application looks
# for it next to the executable, so `Contents/MacOS/config` points at the
# copy in `Contents/Resources/config`.
mkdir -p "$resources_dir/config"
cp "$repo_root/config/defaults.toml" "$resources_dir/config/defaults.toml"
cp "$repo_root/config/schema.json" "$resources_dir/config/schema.json"
if [[ -f "$repo_root/assets/icons/PhairDJ.icns" ]]; then
  cp "$repo_root/assets/icons/PhairDJ.icns" "$resources_dir/PhairDJ.icns"
fi
ln -s ../Resources/config "$macos_dir/config"

# ---------------------------------------------------------------------------
# The libraries the engine needs
#
# The engine links PortAudio and libsndfile, and libsndfile links a whole
# codec family.  A bundle that keeps the absolute Homebrew paths of these
# libraries only starts on the machine of the developer, so every library
# outside the system tree travels with the application and is addressed
# through `@loader_path`.
# ---------------------------------------------------------------------------

# The libraries of a binary that are outside the system tree, one path per
# line.  The system libraries are absolute paths under /System or /usr/lib
# and are always present on the machine.  The install name of a library is
# not a dependency of itself and is left out.
runtime_dependencies() {
  local own_name=""
  own_name="$(otool -D "$1" 2>/dev/null | tail -n +2 | head -n 1 | awk '{print $1}')"
  otool -L "$1" | tail -n +2 | awk '{print $1}' | while IFS= read -r path; do
    case "$path" in
      /System/*|/usr/lib/*|@*) continue ;;
      /*) ;;
      *) continue ;;
    esac
    if [[ "$path" == "$own_name" ]]; then
      continue
    fi
    printf '%s\n' "$path"
  done
}

# The path of a library without the symbolic links of its directory.
physical_path() {
  ( cd "$(dirname "$1")" && printf '%s/%s\n' "$(pwd -P)" "$(basename "$1")" )
}

# The closure of the libraries the engine needs.  Every line is the file
# name of the library, a tab and the path the file is copied from.
collect_closure() {
  local root="$1"
  local queue="$root"$'\n'
  local records=""
  local seen=""
  local current dependency name source

  while [[ -n "$queue" ]]; do
    current="${queue%%$'\n'*}"
    if [[ "$current" == "$queue" ]]; then
      queue=""
    else
      queue="${queue#*$'\n'}"
    fi

    while IFS= read -r dependency; do
      [[ -n "$dependency" ]] || continue
      name="$(basename "$dependency")"
      # The same library is reachable under several prefixes; the file
      # name is the identity inside the bundle.
      case " $seen " in
        *" $name "*) continue ;;
      esac
      seen="$seen $name"
      source="$(physical_path "$dependency")"
      records="$records$name"$'\t'"$source"$'\n'
      queue="$queue$dependency"$'\n'
    done < <(runtime_dependencies "$current")
  done

  printf '%s' "$records"
}

log "collecting the libraries the engine needs"
closure="$(collect_closure "$engine_dylib")"
[[ -n "$closure" ]] || fail "the dependency closure of the engine is empty"

# The file names of the closure, as one list, for the membership test.
closure_names=""
while IFS=$'\t' read -r name source; do
  [[ -n "$name" ]] || continue
  closure_names="$closure_names $name"
done <<< "$closure"

# Copy every library of the closure into the bundle.  The libraries are
# copied from their resolved path, because Homebrew links them through
# symbolic links.
while IFS=$'\t' read -r name source; do
  [[ -n "$name" ]] || continue
  cp -L "$source" "$frameworks_dir/$name"
  chmod +x "$frameworks_dir/$name"
  install_name_tool -id "@loader_path/$name" "$frameworks_dir/$name"
done <<< "$closure"

# Every reference to a bundled library is rewritten to `@loader_path`, so
# the libraries address each other by their location and not by the path
# of the build machine.
while IFS=$'\t' read -r name source; do
  [[ -n "$name" ]] || continue
  while IFS= read -r dependency; do
    [[ -n "$dependency" ]] || continue
    dependency_name="$(basename "$dependency")"
    case " $closure_names " in
      *" $dependency_name "*) ;;
      *) continue ;;
    esac
    install_name_tool -change "$dependency" "@loader_path/$dependency_name" \
      "$frameworks_dir/$name"
  done < <(runtime_dependencies "$source")
done <<< "$closure"

# The engine itself references the bundled libraries as well.
while IFS= read -r dependency; do
  [[ -n "$dependency" ]] || continue
  dependency_name="$(basename "$dependency")"
  case " $closure_names " in
    *" $dependency_name "*) ;;
    *) continue ;;
  esac
  install_name_tool -change "$dependency" "@loader_path/$dependency_name" \
    "$frameworks_dir/libphairdj_audio.dylib"
done < <(runtime_dependencies "$engine_dylib")

# The engine is addressed the way the executable asks for it.
install_name_tool -id "$engine_reference" "$frameworks_dir/libphairdj_audio.dylib"

# The executable no longer searches the build tree: the engine is found
# next to the application.
install_name_tool -change "@rpath/libphairdj_audio.dylib" "$engine_reference" \
  "$macos_dir/$bundle_executable"

# A build path in the search list would let the application pick up a
# library of the developer machine, so it is removed.
while IFS= read -r rpath; do
  [[ -n "$rpath" ]] || continue
  install_name_tool -delete_rpath "$rpath" "$macos_dir/$bundle_executable"
done < <(otool -l "$macos_dir/$bundle_executable" \
  | awk '/cmd LC_RPATH/{found=1; next} found && /path /{print $2; found=0}')

install_name_tool -add_rpath "@executable_path/../Frameworks" \
  "$macos_dir/$bundle_executable"

# ---------------------------------------------------------------------------
# Signature
#
# The bundle is signed ad hoc.  macOS refuses to start an application that
# was not signed, and the ad hoc signature is the only signature a
# developer machine can produce without a signing identity.
# ---------------------------------------------------------------------------

log "signing the bundle (ad hoc)"
for library in "$frameworks_dir"/*.dylib; do
  [[ -e "$library" ]] || continue
  codesign --force --sign - "$library"
done
codesign --force --sign - "$macos_dir/$bundle_executable"
codesign --force --deep --sign - "$bundle_dir"

# ---------------------------------------------------------------------------
# Verification
# ---------------------------------------------------------------------------

log "verifying the bundle"

# The dependencies of the executable.  The first line of `otool -L` is the
# path of the file itself and is not a dependency.
load_output="$(otool -L "$macos_dir/$bundle_executable" | tail -n +2)"

case "$load_output" in
  *"$repo_root"*)
    printf '%s\n' "$load_output" >&2
    fail "the executable still links a library of the build tree"
    ;;
esac

if ! printf '%s\n' "$load_output" | grep -q "$engine_reference"; then
  printf '%s\n' "$load_output" >&2
  fail "the executable does not reference the engine through @executable_path"
fi

engine_output="$(otool -L "$frameworks_dir/libphairdj_audio.dylib" | tail -n +2)"
case "$engine_output" in
  *"$repo_root"*|*"/opt/homebrew"*)
    printf '%s\n' "$engine_output" >&2
    fail "the bundled engine still links a library outside the bundle"
    ;;
esac

codesign --verify --deep --strict --verbose=2 "$bundle_dir"

printf '\n%s.app is ready: %s\n' "$bundle_name" "$bundle_dir"
