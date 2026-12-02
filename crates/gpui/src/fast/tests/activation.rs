//! Tests of `Window::activate_with_token`. The test platform has no tokens, so a window given one must be made
//! active as `activate_window` makes it.

use crate::{AnyWindowHandle, AppContext as _, Context, IntoElement, Render, TestAppContext, Window, div};
use crate::platform::Platform as _;

struct Empty;

impl Render for Empty {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

#[test]
fn activate_with_token_makes_the_window_active() {
    let mut cx = TestAppContext::single();
    let first = cx.add_window(|_, _| Empty);
    let _second = cx.add_window(|_, _| Empty);
    let first_handle: AnyWindowHandle = first.into();
    assert_ne!(cx.test_platform.active_window(), Some(first_handle));
    cx.update_window(first.into(), |_, window, _| window.activate_with_token("token".into()))
        .unwrap();
    assert_eq!(cx.test_platform.active_window(), Some(first_handle));
    assert_eq!(crate::fast::activation::recorded_activation_tokens(), vec!["token".to_string()]);
}
