//! Raising a window with the activation token a notification's click carries.
//!
//! Wayland raises a window for a token from the compositor, and a token the app
//! asks for itself needs an input serial of its own. A click on a notification
//! comes with a token from the notification server; the app passes it on here.

use crate::{PlatformWindow, Window};

impl Window {
    /// Brings the window forward, passing `token` (the activation token a notification's click carried) to the
    /// platform. Platforms without tokens activate the window as [`Window::activate_window`] does.
    pub fn activate_with_token(&self, token: String) {
        self.platform_window.activate_with_token(token);
    }
}

/// The default for a platform without activation tokens: the window is activated as `activate` does. Wayland passes
/// the token on instead.
pub(crate) fn activate_with_token<W: PlatformWindow + ?Sized>(window: &W, _token: String) {
    window.activate();
}
