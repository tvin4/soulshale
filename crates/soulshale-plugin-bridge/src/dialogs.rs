//! Dialogs for plugins (`soulshale.players` 1.2 `show_dialog` / `clear_dialog`): 1.21.1 has
//! no dialog packets, so the calls are accepted and do nothing.

use soulshale_plugin_host::api::Result;

use super::PluginWorld;

/// Shows the player a dialog: 1.21.1 has no dialogs.
pub(super) fn show(_w: &mut PluginWorld<'_>, _player: u128, _dialog: &str) -> Result<()> {
    Ok(())
}

/// Closes the player's dialog: 1.21.1 has no dialogs.
pub(super) fn clear(_w: &mut PluginWorld<'_>, _player: u128) -> Result<()> {
    Ok(())
}
