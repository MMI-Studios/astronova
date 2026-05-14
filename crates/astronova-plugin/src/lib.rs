//! Plugin boundary for Astronova.
//!
//! This crate is where CLAP, VST3, AU, or other host-specific adapters should
//! live. It is deliberately separate from `dsp56362` so the emulator can be
//! distributed without plugin framework dependencies.

use astronova_core::SupernovaEngine;

/// Current minimal plugin API version for host adapter experiments.
pub const ASTRONOVA_PLUGIN_API_VERSION: u32 = 1;

/// Opaque plugin state placeholder.
#[derive(Debug, Default)]
pub struct AstronovaPlugin {
    engine: Option<SupernovaEngine>,
}

impl AstronovaPlugin {
    /// Creates an unloaded plugin instance.
    #[must_use]
    pub const fn new() -> Self {
        Self { engine: None }
    }

    /// Returns true when firmware has been loaded into the engine.
    #[must_use]
    pub const fn has_engine(&self) -> bool {
        self.engine.is_some()
    }
}

/// Returns the plugin API version exposed by this placeholder binary.
#[must_use]
pub const fn astronova_plugin_api_version() -> u32 {
    ASTRONOVA_PLUGIN_API_VERSION
}

#[cfg(test)]
mod tests {
    use super::{ASTRONOVA_PLUGIN_API_VERSION, AstronovaPlugin};

    #[test]
    fn starts_without_loaded_firmware() {
        let plugin = AstronovaPlugin::new();
        assert!(!plugin.has_engine());
        assert_eq!(ASTRONOVA_PLUGIN_API_VERSION, 1);
    }
}
