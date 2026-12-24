// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! phairdj-mcp — the standalone Model Context Protocol server of PhairDJ.
//!
//! Requirements: PLUG-007 (MCP bridge for external agents), SEC-005 (the
//! agent access is explicit, bounded and audited).
//!
//! The process speaks JSON-RPC 2.0 over its standard input and its
//! standard output, one message per line.  An MCP client starts it and
//! talks to it:
//!
//! ```text
//! phairdj-mcp --library ~/.local/share/phairdj/library.db
//! ```
//!
//! The standard output carries nothing but JSON-RPC.  Every diagnostic of
//! the process — the help, the warnings, the errors — goes to the standard
//! error, because a client that reads a stray line as a message would
//! lose the session.
//!
//! The server is read-only.  It offers the library and the macro store of
//! the user; the tools that move the decks belong to the running
//! application and are refused here (SEC-006 criterion 2).  Every call —
//! also every refusal — lands in the audit log.

use std::path::PathBuf;
use std::process::ExitCode;

use phairdj_plugins::mcp::headless::{
    run_stdio_server, HeadlessServerOptions, HEADLESS_AUDIT_FILE,
};

/// The name of the program, as it is shown in the usage.
const PROGRAM: &str = "phairdj-mcp";

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();

    if arguments
        .iter()
        .any(|argument| argument == "--help" || argument == "-h")
    {
        print_usage(&mut std::io::stderr());
        return ExitCode::SUCCESS;
    }

    match parse_arguments(&arguments) {
        Ok(Some(options)) => match run_stdio_server(&options) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("{PROGRAM}: {error}");
                ExitCode::FAILURE
            }
        },
        Ok(None) => {
            print_usage(&mut std::io::stderr());
            ExitCode::FAILURE
        }
        Err(message) => {
            eprintln!("{PROGRAM}: {message}");
            print_usage(&mut std::io::stderr());
            ExitCode::FAILURE
        }
    }
}

/// The paths of the server, as the command line named them.
///
/// A path that the command line did not name is filled in with the path
/// of the platform conventions — but only then, so that a server with
/// three explicit paths never touches the directories of the user.
#[derive(Debug, Default)]
struct Paths {
    /// The database of the library.
    library: Option<PathBuf>,
    /// The directory of the macro documents.
    macros: Option<PathBuf>,
    /// The file of the audit log.
    audit: Option<PathBuf>,
    /// True when the server may write macros into the store.
    allow_macro_writes: bool,
}

/// Read the arguments of the command line.
///
/// `None` means that the usage was asked for and the program may stop.
fn parse_arguments(arguments: &[String]) -> Result<Option<HeadlessServerOptions>, String> {
    let mut paths = Paths::default();

    let mut index = 0;
    while index < arguments.len() {
        let argument = arguments[index].as_str();
        match argument {
            "--library" => {
                paths.library = Some(value_after(arguments, &mut index, "--library")?);
            }
            "--macros" => {
                paths.macros = Some(value_after(arguments, &mut index, "--macros")?);
            }
            "--audit" => {
                paths.audit = Some(value_after(arguments, &mut index, "--audit")?);
            }
            "--allow-macro-writes" => {
                paths.allow_macro_writes = true;
            }
            other => return Err(format!("the option '{other}' is not known")),
        }
        index += 1;
    }

    let library = match paths.library {
        Some(path) => path,
        None => default_library_path()?,
    };
    let macros = match paths.macros {
        Some(path) => path,
        None => default_macro_root()?,
    };
    let audit = match paths.audit {
        Some(path) => path,
        None => default_audit_path()?,
    };

    let mut options = HeadlessServerOptions::new(library, macros).with_audit_path(audit);
    options.allow_macro_writes = paths.allow_macro_writes;
    options.client_id = format!("{PROGRAM}-stdio");
    Ok(Some(options))
}

/// The path that follows an option.
fn value_after(arguments: &[String], index: &mut usize, name: &str) -> Result<PathBuf, String> {
    *index += 1;
    arguments
        .get(*index)
        .map(PathBuf::from)
        .ok_or_else(|| format!("the option '{name}' needs a path"))
}

/// The database of the library, as the platform conventions name it.
fn default_library_path() -> Result<PathBuf, String> {
    phairdj_core::config::diagnostics::diagnostics()
        .map(|diagnostics| diagnostics.library_database_path)
        .map_err(|error| format!("the directories of the user could not be found: {error}"))
}

/// The directory of the macro documents, as the platform conventions name it.
fn default_macro_root() -> Result<PathBuf, String> {
    phairdj_macros::MacroStore::default_root()
        .map_err(|error| format!("the macro store could not be found: {error}"))
}

/// The file of the audit log, next to the data of the user.
fn default_audit_path() -> Result<PathBuf, String> {
    phairdj_core::config::diagnostics::diagnostics()
        .map(|diagnostics| diagnostics.user_data_dir.join(HEADLESS_AUDIT_FILE))
        .map_err(|error| format!("the directories of the user could not be found: {error}"))
}

/// Write the usage of the program into the standard error.
fn print_usage(stream: &mut dyn std::io::Write) {
    let _ = writeln!(
        stream,
        "{PROGRAM} — the standalone MCP server of PhairDJ\n\
         \n\
         Usage:\n\
         \x20 {PROGRAM} [--library <path>] [--macros <path>] [--audit <path>]\n\
         \n\
         Options:\n\
         \x20 --library <path>  the database of the library\n\
         \x20 --macros <path>   the directory of the macro documents\n\
         \x20 --audit <path>    the file of the audit log\n\
         \x20 --help            write this text and stop\n\
         \x20 --allow-macro-writes  let the server write macros into the store\n\
         \n\
         The server speaks JSON-RPC 2.0 over the standard input and the\n\
         standard output.  It is read-only: it offers the library and the\n\
         macro store, never the decks.  With --allow-macro-writes it also\n\
         writes new macros into the store of the user; it still never moves\n\
         a deck."
    );
}
