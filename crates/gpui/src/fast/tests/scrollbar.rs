//! Tests of the overlay scroll bar (`fast::scrollbar`): what it paints, where
//! its thumb is, that dragging it and clicking its track scroll, that it takes
//! no layout space, and that it can be turned off.
//!
//! The bar is found as the quads painted in the thumb's colour, which the
//! tests set to one nothing else uses.

use std::{cell::Cell, rc::Rc, time::Duration};

use crate::{
    Background, Bounds, Context, Hsla, InteractiveElement as _, IntoElement, ListAlignment,
    ListState, Modifiers, MouseButton, ParentElement as _, Pixels, Point, Render, ScrollHandle,
    ScrollbarSettings, StatefulInteractiveElement as _, Styled as _, TestAppContext,
    UniformListScrollHandle, VisualTestContext, Window, div, hsla, list, point, px, size,
    uniform_list,
};

const THUMB: Hsla = hsla(0.0, 1.0, 0.5, 1.0);
const TRACK: Hsla = hsla(0.6, 1.0, 0.5, 1.0);
const VIEWPORT: f32 = 100.;

fn settings() -> ScrollbarSettings {
    ScrollbarSettings {
        thumb_color: THUMB,
        thumb_hover_color: THUMB,
        track_color: TRACK,
        ..Default::default()
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Div,
    UniformList,
    List,
}

struct Page {
    kind: Kind,
    /// The content's size.
    content: (f32, f32),
    hidden: Option<bool>,
    /// The child fills the scroller's width instead of taking `content.0`,
    /// so a bar that reserved room would narrow it.
    fill_width: bool,
    /// Left clicks that reached the child.
    clicks: Rc<Cell<usize>>,
    handle: ScrollHandle,
    uniform: UniformListScrollHandle,
    state: ListState,
}

impl Page {
    fn new(kind: Kind, content: (f32, f32)) -> Self {
        Page {
            kind,
            content,
            hidden: None,
            fill_width: false,
            clicks: Rc::default(),
            handle: ScrollHandle::new(),
            uniform: UniformListScrollHandle::new(),
            state: ListState::new(
                (content.1 / 10.) as usize,
                ListAlignment::Top,
                px(1000.),
            ),
        }
    }
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let (width, height) = self.content;
        let rows = (height / 10.) as usize;
        let mut root = div().size_full();
        match self.kind {
            Kind::Div => {
                let clicks = self.clicks.clone();
                let child = div()
                    .debug_selector(|| "child".into())
                    .h(px(height))
                    .on_mouse_down(MouseButton::Left, move |_, _, _| {
                        clicks.set(clicks.get() + 1)
                    });
                let child = if self.fill_width {
                    child.w_full()
                } else {
                    child.w(px(width))
                };
                let mut scroller = div()
                    .id("scroller")
                    .overflow_scroll()
                    .track_scroll(&self.handle)
                    .w(px(VIEWPORT * 2.))
                    .h(px(VIEWPORT))
                    .child(child);
                if let Some(visible) = self.hidden {
                    scroller = scroller.scrollbars(visible);
                }
                root = root.child(scroller);
            }
            Kind::UniformList => {
                let mut scroller = uniform_list("rows", rows, |range, _, _| {
                    range.map(|_| div().h(px(10.)).into_any_element()).collect()
                })
                .track_scroll(&self.uniform)
                .w(px(VIEWPORT * 2.))
                .h(px(VIEWPORT));
                if let Some(visible) = self.hidden {
                    scroller = scroller.scrollbars(visible);
                }
                root = root.child(scroller);
            }
            Kind::List => {
                let mut scroller = list(self.state.clone(), |_, _, _| {
                    div().h(px(10.)).into_any_element()
                })
                .w(px(VIEWPORT * 2.))
                .h(px(VIEWPORT));
                if let Some(visible) = self.hidden {
                    scroller = scroller.scrollbars(visible);
                }
                root = root.child(scroller);
            }
        }
        root
    }
}

fn open(
    cx: &mut TestAppContext,
    page: Page,
    settings: Option<ScrollbarSettings>,
) -> (&mut VisualTestContext, ScrollHandle, UniformListScrollHandle, ListState) {
    if let Some(settings) = settings {
        cx.set_global(settings);
    }
    let handle = page.handle.clone();
    let uniform = page.uniform.clone();
    let state = page.state.clone();
    let (_, cx) = cx.add_window_view(move |_, _| page);
    crate::fast::ui_test::settle(cx);
    (cx, handle, uniform, state)
}

/// The bounds of the quads painted in `color`, in logical pixels.
fn quads(cx: &mut VisualTestContext, color: Hsla) -> Vec<Bounds<Pixels>> {
    let background = Background::from(color);
    cx.update(|window, _| {
        let scale = window.scale_factor();
        window
            .painted_quads()
            .into_iter()
            .filter(|quad| quad.background == background)
            .map(|quad| Bounds {
                origin: point(
                    Pixels(quad.bounds.origin.x.0 / scale),
                    Pixels(quad.bounds.origin.y.0 / scale),
                ),
                size: size(
                    Pixels(quad.bounds.size.width.0 / scale),
                    Pixels(quad.bounds.size.height.0 / scale),
                ),
            })
            .collect()
    })
}

fn thumbs(cx: &mut VisualTestContext) -> Vec<Bounds<Pixels>> {
    quads(cx, THUMB)
}

fn close(a: Pixels, b: f32) {
    assert!((a.0 - b).abs() < 1.0, "{} is not within a pixel of {b}", a.0);
}

fn redraw(cx: &mut VisualTestContext) {
    cx.update(|window, _| window.refresh());
    crate::fast::ui_test::settle(cx);
}

#[crate::test]
fn a_bar_is_painted_only_when_the_content_overflows(cx: &mut TestAppContext) {
    for (name, content, expected) in [
        ("vertical", (200., 300.), vec!["v"]),
        ("horizontal", (500., 100.), vec!["h"]),
        ("both", (500., 300.), vec!["v", "h"]),
        ("fits", (200., 100.), vec![]),
    ] {
        let (cx, ..) = open(cx, Page::new(Kind::Div, content), Some(settings()));
        let bars = thumbs(cx);
        assert_eq!(bars.len(), expected.len(), "{name}: {bars:?}");
        for (bar, which) in bars.iter().zip(&expected) {
            if *which == "v" {
                assert!(bar.size.height > bar.size.width, "{name}: tall bar {bar:?}");
                close(bar.right(), 200. - 2.);
            } else {
                assert!(bar.size.width > bar.size.height, "{name}: wide bar {bar:?}");
                close(bar.bottom(), VIEWPORT - 2.);
            }
        }
    }
}

#[crate::test]
fn the_thumb_follows_the_scroll_position(cx: &mut TestAppContext) {
    // 300 tall in a 100 tall box: the track is 96 long, the thumb a third of
    // the content, 32, and 64 of room is 200 of scrolling.
    let (cx, handle, ..) = open(cx, Page::new(Kind::Div, (200., 300.)), Some(settings()));
    let bar = thumbs(cx)[0];
    close(bar.size.height, 32.);
    close(bar.origin.y, 2.);

    handle.set_offset(point(px(0.), px(-100.)));
    redraw(cx);
    let bar = thumbs(cx)[0];
    close(bar.size.height, 32.);
    close(bar.origin.y, 34.);

    handle.set_offset(point(px(0.), px(-200.)));
    redraw(cx);
    let bar = thumbs(cx)[0];
    close(bar.size.height, 32.);
    close(bar.origin.y, 66.);
}

#[crate::test]
fn dragging_the_thumb_scrolls(cx: &mut TestAppContext) {
    let (cx, handle, ..) = open(cx, Page::new(Kind::Div, (200., 300.)), Some(settings()));
    let thumb = thumbs(cx)[0];
    let grab = thumb.center();
    cx.simulate_mouse_move(grab, None, Modifiers::default());
    cx.simulate_mouse_down(grab, MouseButton::Left, Modifiers::default());
    // Half of the thumb's 64 of room is half of the 200 of scrolling.
    let to = point(grab.x, grab.y + px(32.));
    cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::default());
    close(-handle.offset().y, 100.);
    redraw(cx);
    close(thumbs(cx)[0].origin.y, 34.);

    cx.simulate_mouse_move(
        point(grab.x, grab.y + px(500.)),
        MouseButton::Left,
        Modifiers::default(),
    );
    close(-handle.offset().y, 200.);
    cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::default());
    let at = handle.offset();
    cx.simulate_mouse_move(
        point(grab.x, grab.y - px(20.)),
        MouseButton::Left,
        Modifiers::default(),
    );
    assert_eq!(handle.offset(), at, "a released thumb no longer follows");
}

#[crate::test]
fn clicking_the_track_scrolls_a_page(cx: &mut TestAppContext) {
    let (cx, handle, ..) = open(cx, Page::new(Kind::Div, (200., 300.)), Some(settings()));
    let below = point(px(197.), px(95.));
    cx.simulate_mouse_move(below, None, Modifiers::default());
    cx.simulate_mouse_down(below, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_up(below, MouseButton::Left, Modifiers::default());
    close(-handle.offset().y, 100.);
    redraw(cx);
    // The thumb is at 34..66 now: a click above it goes back a page.
    let above = point(px(197.), px(10.));
    cx.simulate_mouse_move(above, None, Modifiers::default());
    cx.simulate_mouse_down(above, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_up(above, MouseButton::Left, Modifiers::default());
    close(-handle.offset().y, 0.);
}

#[crate::test]
fn the_bar_takes_no_layout_space(cx: &mut TestAppContext) {
    let mut bounds = Vec::new();
    for hidden in [Some(true), Some(false)] {
        let mut page = Page::new(Kind::Div, (200., 300.));
        page.hidden = hidden;
        page.fill_width = true;
        let (cx, ..) = open(cx, page, Some(settings()));
        let bars = thumbs(cx).len();
        assert_eq!(bars, usize::from(hidden == Some(true)));
        bounds.push(cx.debug_bounds("child").expect("the child is laid out"));
    }
    assert_eq!(bounds[0], bounds[1]);
    close(bounds[0].size.width, 200.);
}

#[crate::test]
fn the_bar_is_on_without_any_setting(cx: &mut TestAppContext) {
    let (cx, ..) = open(cx, Page::new(Kind::Div, (200., 300.)), None);
    let defaults = ScrollbarSettings::default();
    assert_eq!(quads(cx, defaults.thumb_color.opacity(1.)).len(), 1);
}

#[crate::test]
fn one_element_turns_its_bar_off(cx: &mut TestAppContext) {
    let mut page = Page::new(Kind::Div, (200., 300.));
    page.hidden = Some(false);
    let (cx, ..) = open(cx, page, Some(settings()));
    assert!(thumbs(cx).is_empty());
}

#[crate::test]
fn the_app_turns_every_bar_off_and_an_element_turns_its_own_on(cx: &mut TestAppContext) {
    let off = ScrollbarSettings {
        enabled: false,
        ..settings()
    };
    let (cx, ..) = open(cx, Page::new(Kind::Div, (200., 300.)), Some(off.clone()));
    assert!(thumbs(cx).is_empty());

    let mut page = Page::new(Kind::Div, (200., 300.));
    page.hidden = Some(true);
    let (cx, ..) = open(cx, page, Some(off));
    assert_eq!(thumbs(cx).len(), 1);
}

#[crate::test]
fn virtual_lists_draw_the_bar_when_they_overflow(cx: &mut TestAppContext) {
    for kind in [Kind::UniformList, Kind::List] {
        // Fifty 10 px rows: 500 tall in 100, so the thumb is 96 / 5 long.
        let (cx, ..) = open(cx, Page::new(kind, (200., 500.)), Some(settings()));
        let bars = thumbs(cx);
        assert_eq!(bars.len(), 1, "an overflowing list {}", kind == Kind::List);
        close(bars[0].size.height, 24.);
        close(bars[0].right(), 198.);

        let (cx, ..) = open(cx, Page::new(kind, (200., 100.)), Some(settings()));
        assert!(thumbs(cx).is_empty(), "a list that fits");
    }
}

#[crate::test]
fn virtual_lists_follow_and_drag(cx: &mut TestAppContext) {
    let (cx, _, uniform, _) = open(
        cx,
        Page::new(Kind::UniformList, (200., 500.)),
        Some(settings()),
    );
    let grab = thumbs(cx)[0].center();
    cx.simulate_mouse_move(grab, None, Modifiers::default());
    cx.simulate_mouse_down(grab, MouseButton::Left, Modifiers::default());
    // 72 of room for 400 of scrolling.
    cx.simulate_mouse_move(
        point(grab.x, grab.y + px(36.)),
        MouseButton::Left,
        Modifiers::default(),
    );
    cx.simulate_mouse_up(grab, MouseButton::Left, Modifiers::default());
    redraw(cx);
    close(-uniform.0.borrow().base_handle.offset().y, 200.);

    let (cx, _, _, state) = open(cx, Page::new(Kind::List, (200., 500.)), Some(settings()));
    let grab = thumbs(cx)[0].center();
    cx.simulate_mouse_move(grab, None, Modifiers::default());
    cx.simulate_mouse_down(grab, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_move(
        point(grab.x, grab.y + px(36.)),
        MouseButton::Left,
        Modifiers::default(),
    );
    cx.simulate_mouse_up(grab, MouseButton::Left, Modifiers::default());
    redraw(cx);
    close(-state.scroll_px_offset_for_scrollbar().y, 200.);
}

#[crate::test]
fn the_bar_fades_out_and_hovering_brings_it_back(cx: &mut TestAppContext) {
    let (cx, handle, ..) = open(cx, Page::new(Kind::Div, (200., 300.)), Some(settings()));
    assert_eq!(thumbs(cx).len(), 1);
    let defaults = ScrollbarSettings::default();
    cx.executor()
        .advance_clock(defaults.hide_delay + defaults.fade_duration + Duration::from_millis(50));
    redraw(cx);
    assert!(thumbs(cx).is_empty(), "faded");

    handle.set_offset(point(px(0.), px(-50.)));
    redraw(cx);
    assert_eq!(thumbs(cx).len(), 1, "scrolling shows it");

    cx.executor()
        .advance_clock(defaults.hide_delay + defaults.fade_duration + Duration::from_millis(50));
    redraw(cx);
    assert!(thumbs(cx).is_empty());
    cx.simulate_mouse_move(point(px(197.), px(50.)), None, Modifiers::default());
    redraw(cx);
    assert_eq!(thumbs(cx).len(), 1, "hovering its strip shows it");
    let _: Point<Pixels> = point(px(0.), px(0.));
}

#[crate::test]
fn a_faded_bar_leaves_clicks_to_the_content(cx: &mut TestAppContext) {
    let page = Page::new(Kind::Div, (200., 300.));
    let clicks = page.clicks.clone();
    let (cx, handle, ..) = open(cx, page, Some(settings()));
    let on_strip = point(px(197.), px(95.));
    cx.simulate_mouse_down(on_strip, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_up(on_strip, MouseButton::Left, Modifiers::default());
    assert_eq!(clicks.get(), 0, "a shown bar takes the click");
    close(-handle.offset().y, 100.);

    handle.set_offset(point(px(0.), px(0.)));
    cx.simulate_mouse_move(point(px(50.), px(50.)), None, Modifiers::default());
    redraw(cx);
    let defaults = ScrollbarSettings::default();
    cx.executor()
        .advance_clock(defaults.hide_delay + defaults.fade_duration + Duration::from_millis(50));
    redraw(cx);
    assert!(thumbs(cx).is_empty(), "faded");
    cx.simulate_mouse_down(on_strip, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_up(on_strip, MouseButton::Left, Modifiers::default());
    assert_eq!(clicks.get(), 1, "the child under a faded bar gets the click");
    close(-handle.offset().y, 0.);
}

#[crate::test]
fn the_bar_hides_once_after_a_burst_of_scrolling(cx: &mut TestAppContext) {
    let (cx, handle, ..) = open(cx, Page::new(Kind::Div, (200., 300.)), Some(settings()));
    let defaults = ScrollbarSettings::default();
    for step in 1..=20 {
        handle.set_offset(point(px(0.), px(-(step as f32) * 5.)));
        redraw(cx);
        cx.executor().advance_clock(Duration::from_millis(50));
    }
    assert_eq!(thumbs(cx).len(), 1, "shown while scrolling");
    cx.executor()
        .advance_clock(defaults.hide_delay + defaults.fade_duration + Duration::from_millis(50));
    crate::fast::ui_test::settle(cx);
    assert!(thumbs(cx).is_empty(), "the hide timer repaints it away on its own");
}
