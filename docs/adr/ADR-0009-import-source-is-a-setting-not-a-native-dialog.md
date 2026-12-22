# ADR-0009 — The import source is a setting, the native folder dialog comes later

**Status:** accepted
**Date:** 2026-12-22
**Milestone:** M1 — Shell & Library
**Requirements:** LIB-002, LIB-003, UI-002, PERF-004

## Context

M1 must let a person point the application at a music folder and get a real,
searchable list of tracks. Two designs were possible.

1. A native folder dialog, opened from the library panel.
2. The music root is a setting; the application scans that root on demand.

A native dialog needs a system library (GTK on Linux, AppKit on macOS). That
means a platform dependency in the desktop crate, a second set of system
packages in the continuous integration, and a dialog that cannot be tested
without a display server.

## Decision

In M1 the import source is the **music root from the settings**. The library
panel offers a scan of that root; the settings surface shows and edits the
root and the other resolved paths. The native folder dialog is deferred to a
later milestone of the shell and is not part of M1.

## Rationale

- The import path is already a first-class setting (`library.music_root`); using it keeps one source of truth instead of two.
- The desktop crate stays free of platform dialog libraries, so the shell keeps building on every runner without extra system packages.
- The logic of the import (scan, idempotence, error reporting) becomes testable without a display server, which is what the acceptance criteria of M1 require.
- The user experience loss is small and temporary: the path can be typed once and then remembered.

## Consequences

- The user types the path of the music folder once in the settings surface. A wrong path produces a diagnosable error in the library panel, not a crash.
- The library panel shows the resolved root and the time of the last scan.
- The shell has no platform dialog dependency at the state of M1.
- The deferred dialog is a visible piece of work: it needs a decision about the dialog library (`rfd` is the usual candidate), about the Linux system packages in the continuous integration, and about the behaviour on a headless machine.

## Alternatives rejected

- **Native dialog in M1.** Rejected because of the platform dependency and the untestable path; it would also have blocked the acceptance criteria of M1 behind a display server.
- **A fixed hard-coded path.** Rejected because it removes the user's choice and would make the setting meaningless.
