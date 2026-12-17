pub(crate) mod lease;
pub(crate) mod instance;
pub(crate) mod shortcut;
mod desktop;
pub(crate) use desktop::{open, startup_error};
pub(crate) mod checks;
mod launch;
mod pagefile;
mod paths;
mod legacy_config;
pub(crate) use legacy_config::{accept, ready};
mod profile;
pub(crate) use launch::*;
pub(crate) use profile::*;
mod hardware;
pub(crate) use hardware::detect;
pub(crate) use paths::*;

use crate::config::Config;
use anyhow::Result;
use std::path::Path;
pub(crate) fn dry_check(_: Config) -> Result<String> {
    anyhow::bail!("Linux setup is unavailable")
}
pub(crate) fn install_compiler(_: bool) -> Result<String> {
    anyhow::bail!("Linux compiler setup is unavailable")
}
pub(crate) fn host_facts(base: &Path, _: &Config, mut facts: super::Capabilities) -> super::Capabilities {
    facts.import_path = legacy_config::candidate(base).ok().flatten();
    if facts.import_path.is_some() {
        facts.messages.push(("importScope", "Martini imports launcher preferences and small settings/bindings INIs into its own state. Old saves can be imported in Saves; select custom mods and paths again. Old files remain unchanged.".into()));
        if let Err(error) = legacy_config::prior(base) {
            facts.messages.push(("repairConfig", format!("{error:#}")));
        }
    }
    facts
}
