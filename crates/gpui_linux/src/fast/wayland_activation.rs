//! Passes a notification's activation token to `xdg_activation_v1.activate`, which raises the window's surface.

use crate::linux::Globals;
use wayland_client::protocol::wl_surface::WlSurface;

/// Raises `surface` with `token`. Without the activation global nothing is raised, as with `activate`.
pub(crate) fn activate_with_token(globals: &Globals, surface: &WlSurface, token: String) {
    if let Some(activation) = &globals.activation {
        activation.activate(token, surface);
    }
}
