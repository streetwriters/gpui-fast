//! Raising a window with the activation token a notification's click carries.
//!
//! Wayland raises a window for a token from the compositor, and a token the app
//! asks for itself needs an input serial of its own. A click on a notification
//! comes with a token from the notification server; the app passes it on here.

use std::cell::RefCell;

use crate::{PlatformWindow, Window};

#[cfg(test)]
thread_local! {
    static ACTIVATION_TOKENS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// The tokens that reached the platform's default `activate_with_token` on this thread, oldest first. Tests use it to
/// check that a click's token arrives at the platform.
#[cfg(test)]
pub(crate) fn recorded_activation_tokens() -> Vec<String> {
    ACTIVATION_TOKENS.with(|tokens| tokens.borrow().clone())
}

#[cfg(test)]
fn record(token: String) {
    ACTIVATION_TOKENS.with(|tokens| tokens.borrow_mut().push(token));
}

#[cfg(not(test))]
fn record(_token: String) {}

impl Window {
    /// Brings the window forward, passing `token` (the activation token a notification's click carried) to the
    /// platform. Platforms without tokens activate the window as [`Window::activate_window`] does.
    pub fn activate_with_token(&self, token: String) {
        self.platform_window.activate_with_token(token);
    }
}

/// The default for a platform without activation tokens: the window is activated as `activate` does. Wayland passes
/// the token on instead.
pub(crate) fn activate_with_token<W: PlatformWindow + ?Sized>(window: &W, token: String) {
    record(token);
    window.activate();
}
