// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 mazer666
//
//! phairdj-plugins — CLAP host, JS scripting sandbox, and MCP bridge.
//!
//! This crate provides the extensibility layer for PhairDJ.

use phairdj_core::Result;

/// Common interface for all plugin types (CLAP, JS, MCP).
pub trait Plugin {
    /// Unique identifier for the plugin (e.g. "io.phairdj.echo").
    fn id(&self) -> &str;
    /// Human-readable name.
    fn name(&self) -> &str;
    /// Current version.
    fn version(&self) -> &str;
}

pub mod clap;
pub mod js;
pub mod mcp;

/// Discovery service for all local plugins.
pub fn scan_plugins() -> Result<()> {
    // Phase 2: Implement scanning for .clap bundles and .js scripts.
    Ok(())
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    /// A plugin that only implements the identity contract.
    struct DemoPlugin;

    impl Plugin for DemoPlugin {
        fn id(&self) -> &str {
            "io.phairdj.demo"
        }
        fn name(&self) -> &str {
            "Demo"
        }
        fn version(&self) -> &str {
            "1.0.0"
        }
    }

    #[test]
    fn a_plugin_reports_its_identity() {
        let plugin = DemoPlugin;
        assert_eq!(plugin.id(), "io.phairdj.demo");
        assert_eq!(plugin.name(), "Demo");
        assert_eq!(plugin.version(), "1.0.0");
    }

    #[test]
    fn the_plugin_trait_can_be_used_behind_a_pointer() {
        let plugin: Box<dyn Plugin> = Box::new(DemoPlugin);
        assert_eq!(plugin.id(), "io.phairdj.demo");
        assert_eq!(plugin.version(), "1.0.0");
    }

    #[test]
    fn scanning_succeeds_while_the_scanner_is_a_placeholder() {
        // The scanner is a Phase 2 feature.  Today it succeeds without
        // discovering anything — the test pins that behaviour.
        scan_plugins().expect("scan_plugins");
    }

    #[test]
    fn several_plugins_can_be_collected() {
        let plugins: Vec<Box<dyn Plugin>> = vec![Box::new(DemoPlugin), Box::new(DemoPlugin)];
        assert_eq!(plugins.len(), 2);
        assert!(plugins.iter().all(|p| p.id() == "io.phairdj.demo"));
    }

    #[test]
    fn a_plugin_can_be_used_as_a_generic_bound() {
        fn describe(plugin: &dyn Plugin) -> String {
            format!("{} {} ({})", plugin.name(), plugin.version(), plugin.id())
        }
        assert_eq!(
            describe(&DemoPlugin),
            "Demo 1.0.0 (io.phairdj.demo)".to_string()
        );
    }
}
