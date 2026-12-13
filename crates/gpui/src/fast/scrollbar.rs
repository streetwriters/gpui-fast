//! The overlay scroll bar every scroll container draws: a `div` with
//! `overflow_*_scroll`, a `uniform_list` and a `list`.
//!
//! It is modelled on macOS's overlay scrollers. It takes no layout space: it
//! is painted over the container's right and bottom edges, after its content.
//! It shows for a moment when the container first appears, while the content
//! scrolls, and while the pointer is over its strip or drags it, then fades.
//! The thumb can be dragged, and a click on the track beside it scrolls a
//! page toward the click.
//!
//! The bar is on by default. [`crate::Styled::scrollbars`] turns it off for
//! one element, and [`ScrollbarSettings::enabled`] changes the default for
//! the whole app, along with its colours, width and fade timing.

use std::{cell::RefCell, rc::Rc, time::Duration};

use scheduler::Instant;

use crate::{
    App, Axis, Bounds, DispatchPhase, EntityId, Global, Hitbox, Hsla, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, Point, Window, fill, hsla, point, px, size,
};

/// How scroll bars look and behave across an app. Set it as a global to
/// change the default: `cx.set_global(ScrollbarSettings { enabled: false,
/// ..Default::default() })` turns every scroll bar off, and an element turns
/// its own on or off with [`crate::Styled::scrollbars`] either way.
#[derive(Clone, Debug, PartialEq)]
pub struct ScrollbarSettings {
    /// Whether scroll containers draw a bar unless they say otherwise.
    pub enabled: bool,
    /// The thumb's colour.
    pub thumb_color: Hsla,
    /// The thumb's colour while the pointer is over the bar's strip or drags it.
    pub thumb_hover_color: Hsla,
    /// The colour of the track behind the thumb, drawn while the pointer is
    /// over the bar's strip or drags it.
    pub track_color: Hsla,
    /// The thumb's width.
    pub width: Pixels,
    /// How long the bar stays fully shown after the last scroll or hover.
    pub hide_delay: Duration,
    /// How long the bar takes to fade out after that.
    pub fade_duration: Duration,
}

impl Default for ScrollbarSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            thumb_color: hsla(0., 0., 0.5, 0.5),
            thumb_hover_color: hsla(0., 0., 0.5, 0.8),
            track_color: hsla(0., 0., 0.5, 0.15),
            width: px(7.),
            hide_delay: Duration::from_millis(900),
            fade_duration: Duration::from_millis(300),
        }
    }
}

impl Global for ScrollbarSettings {}

/// The space between the bar and the container's edge.
const INSET: Pixels = px(2.);
/// The shortest the thumb gets.
const MIN_THUMB: Pixels = px(24.);

/// What a scroll container's bar remembers between frames.
#[derive(Default)]
pub(crate) struct BarState {
    seen_offset: Option<Point<Pixels>>,
    last_active: Option<Instant>,
    /// A hide timer is waiting; one at a time, however often the bar is
    /// touched while it waits.
    timer_pending: bool,
    /// Whether the last frame painted the bar at all. A faded bar leaves
    /// clicks to the content under it.
    shown: bool,
    hover: Option<Axis>,
    drag: Option<Drag>,
}

#[derive(Clone, Copy)]
struct Drag {
    axis: Axis,
    /// Where on the thumb it was grabbed, from its start.
    grab: Pixels,
}

pub(crate) type SharedBar = Rc<RefCell<BarState>>;

/// A scroll container as the bar sees it.
pub(crate) struct Target {
    pub bounds: Bounds<Pixels>,
    pub hitbox: Hitbox,
    /// Which axes the container scrolls.
    pub scrolls: Point<bool>,
    /// How far it can scroll on each axis.
    pub max: Point<Pixels>,
    /// How far it has scrolled, zero or negative on each axis.
    pub offset: Point<Pixels>,
    pub view: EntityId,
    /// Scrolls an axis to an offset (zero or negative).
    pub set: Rc<dyn Fn(Axis, Pixels, &mut Window, &mut App)>,
    /// Told when a drag of the thumb starts and ends.
    pub drag: Option<Rc<dyn Fn(bool)>>,
}

#[derive(Clone, Copy)]
struct Geometry {
    axis: Axis,
    track: Bounds<Pixels>,
    strip: Bounds<Pixels>,
    thumb: Bounds<Pixels>,
    max: Pixels,
    viewport: Pixels,
    offset: Pixels,
}

fn along(axis: Axis, p: Point<Pixels>) -> Pixels {
    match axis {
        Axis::Vertical => p.y,
        Axis::Horizontal => p.x,
    }
}

fn start_of(axis: Axis, b: Bounds<Pixels>) -> Pixels {
    along(axis, b.origin)
}

fn length_of(axis: Axis, b: Bounds<Pixels>) -> Pixels {
    match axis {
        Axis::Vertical => b.size.height,
        Axis::Horizontal => b.size.width,
    }
}

/// The thumb's start and length within a track of `track` length, for a
/// viewport of `viewport` that has scrolled `offset` (zero or negative) of at
/// most `max`.
pub(crate) fn thumb_span(
    track: Pixels,
    viewport: Pixels,
    max: Pixels,
    offset: Pixels,
) -> (Pixels, Pixels) {
    let content = viewport + max;
    let length = (track * (viewport / content)).max(MIN_THUMB).min(track);
    let fraction = if max > px(0.) {
        (-offset / max).clamp(0., 1.)
    } else {
        0.
    };
    (fraction * (track - length), length)
}

fn geometries(target: &Target, settings: &ScrollbarSettings) -> Vec<Geometry> {
    let bounds = target.bounds;
    let show = |axis: Axis| match axis {
        Axis::Vertical => target.scrolls.y && target.max.y > px(0.),
        Axis::Horizontal => target.scrolls.x && target.max.x > px(0.),
    };
    let both = show(Axis::Vertical) && show(Axis::Horizontal);
    let corner = if both {
        settings.width + INSET * 3.
    } else {
        px(0.)
    };
    let strip_width = settings.width + INSET * 3.;
    let mut out = Vec::new();
    for axis in [Axis::Vertical, Axis::Horizontal] {
        if !show(axis) {
            continue;
        }
        let (track, strip, max, offset, viewport) = match axis {
            Axis::Vertical => {
                let top = bounds.origin.y + INSET;
                let length = (bounds.size.height - INSET * 2. - corner).max(px(0.));
                let x = bounds.right() - INSET - settings.width;
                (
                    Bounds::new(point(x, top), size(settings.width, length)),
                    Bounds::new(
                        point(bounds.right() - strip_width, bounds.origin.y),
                        size(strip_width, (bounds.size.height - corner).max(px(0.))),
                    ),
                    target.max.y,
                    target.offset.y,
                    bounds.size.height,
                )
            }
            Axis::Horizontal => {
                let left = bounds.origin.x + INSET;
                let length = (bounds.size.width - INSET * 2. - corner).max(px(0.));
                let y = bounds.bottom() - INSET - settings.width;
                (
                    Bounds::new(point(left, y), size(length, settings.width)),
                    Bounds::new(
                        point(bounds.origin.x, bounds.bottom() - strip_width),
                        size((bounds.size.width - corner).max(px(0.)), strip_width),
                    ),
                    target.max.x,
                    target.offset.x,
                    bounds.size.width,
                )
            }
        };
        let (start, length) = thumb_span(length_of(axis, track), viewport, max, offset);
        let thumb = match axis {
            Axis::Vertical => Bounds::new(
                point(track.origin.x, track.origin.y + start),
                size(track.size.width, length),
            ),
            Axis::Horizontal => Bounds::new(
                point(track.origin.x + start, track.origin.y),
                size(length, track.size.height),
            ),
        };
        out.push(Geometry {
            axis,
            track,
            strip,
            thumb,
            max,
            viewport,
            offset,
        });
    }
    out
}

/// Paints the bar of a scroll container, after its content, and listens for
/// the mouse on it.
pub(crate) fn paint(
    state: &SharedBar,
    target: Target,
    hidden: Option<bool>,
    window: &mut Window,
    cx: &mut App,
) {
    let settings = cx
        .try_global::<ScrollbarSettings>()
        .cloned()
        .unwrap_or_default();
    if !hidden.map_or(settings.enabled, |visible| visible) {
        return;
    }
    let geometries = geometries(&target, &settings);
    if geometries.is_empty() {
        return;
    }

    let now = cx.background_executor().now();
    let mouse = window.mouse_position();
    let hovered = target.hitbox.is_hovered(window);
    let hover = geometries
        .iter()
        .find(|g| hovered && g.strip.contains(&mouse))
        .map(|g| g.axis);
    let (alpha, dragging) = {
        let mut st = state.borrow_mut();
        st.hover = hover;
        if st.last_active.is_none() {
            st.last_active = Some(now);
        }
        if st.seen_offset.is_some_and(|seen| seen != target.offset) {
            st.last_active = Some(now);
        }
        st.seen_offset = Some(target.offset);
        if hover.is_some() || st.drag.is_some() {
            st.last_active = Some(now);
        }
        let last_active = st.last_active.unwrap_or(now);
        let elapsed = now.saturating_duration_since(last_active);
        let alpha = if elapsed <= settings.hide_delay {
            1.
        } else if settings.fade_duration.is_zero() {
            0.
        } else {
            1. - (elapsed - settings.hide_delay).as_secs_f32()
                / settings.fade_duration.as_secs_f32()
        };
        if alpha >= 1. {
            if !st.timer_pending {
                st.timer_pending = true;
                let wait = settings.hide_delay - elapsed + Duration::from_millis(1);
                let view = target.view;
                let state = state.clone();
                window
                    .spawn(cx, async move |cx| {
                        cx.background_executor().timer(wait).await;
                        // The frame this asks for starts the next timer if the
                        // bar was touched again meanwhile. A redraw, not a
                        // notify: the content needn't render again, so a
                        // scroll layer keeps compositing.
                        state.borrow_mut().timer_pending = false;
                        cx.update(|window, _| window.refresh()).ok();
                    })
                    .detach();
            }
        } else if alpha > 0. {
            window.request_animation_frame();
        }
        st.shown = alpha > 0.;
        (alpha.clamp(0., 1.), st.drag)
    };

    if alpha > 0. {
        for g in &geometries {
            let active = hover == Some(g.axis) || dragging.is_some_and(|d| d.axis == g.axis);
            let radius = settings.width / 2.;
            if active {
                let mut quad = fill(g.track, settings.track_color.opacity(alpha));
                quad.corner_radii = radius.into();
                window.paint_quad(quad);
            }
            let color = if active {
                settings.thumb_hover_color
            } else {
                settings.thumb_color
            };
            let mut quad = fill(g.thumb, color.opacity(alpha));
            quad.corner_radii = radius.into();
            window.paint_quad(quad);
        }
    }

    listen(state, target, geometries, window);
}

fn listen(state: &SharedBar, target: Target, geometries: Vec<Geometry>, window: &mut Window) {
    let Target {
        hitbox,
        view,
        set,
        drag: drag_hook,
        ..
    } = target;

    window.on_mouse_event({
        let state = state.clone();
        let geometries = geometries.clone();
        let hitbox = hitbox.clone();
        let set = set.clone();
        let drag_hook = drag_hook.clone();
        move |event: &MouseDownEvent, phase, window, cx| {
            if phase != DispatchPhase::Bubble
                || event.button != MouseButton::Left
                || !hitbox.is_hovered(window)
                || !state.borrow().shown
            {
                return;
            }
            for g in &geometries {
                if !g.strip.contains(&event.position) {
                    continue;
                }
                let pointer = along(g.axis, event.position);
                let thumb_start = start_of(g.axis, g.thumb);
                if g.thumb.contains(&event.position) {
                    state.borrow_mut().drag = Some(Drag {
                        axis: g.axis,
                        grab: pointer - thumb_start,
                    });
                    if let Some(hook) = &drag_hook {
                        hook(true);
                    }
                    cx.notify(view);
                } else {
                    let page = if pointer < thumb_start {
                        g.viewport
                    } else {
                        -g.viewport
                    };
                    set(g.axis, (g.offset + page).clamp(-g.max, px(0.)), window, cx);
                }
                cx.stop_propagation();
                return;
            }
        }
    });

    window.on_mouse_event({
        let state = state.clone();
        let geometries = geometries.clone();
        let hitbox = hitbox.clone();
        let set = set.clone();
        let drag_hook = drag_hook.clone();
        move |event: &MouseMoveEvent, phase, window, cx| {
            if phase != DispatchPhase::Bubble {
                return;
            }
            let dragging = state.borrow().drag;
            if let Some(drag) = dragging {
                let Some(g) = geometries.iter().find(|g| g.axis == drag.axis) else {
                    return;
                };
                if event.pressed_button != Some(MouseButton::Left) {
                    state.borrow_mut().drag = None;
                    if let Some(hook) = &drag_hook {
                        hook(false);
                    }
                    cx.notify(view);
                    return;
                }
                let room = length_of(g.axis, g.track) - length_of(g.axis, g.thumb);
                let offset = if room > px(0.) {
                    let start = along(g.axis, event.position) - drag.grab - start_of(g.axis, g.track);
                    -g.max * (start / room).clamp(0., 1.)
                } else {
                    px(0.)
                };
                set(g.axis, offset, window, cx);
                cx.stop_propagation();
                return;
            }
            let hover = geometries
                .iter()
                .find(|g| hitbox.is_hovered(window) && g.strip.contains(&event.position))
                .map(|g| g.axis);
            let changed = {
                let mut st = state.borrow_mut();
                let changed = st.hover != hover;
                st.hover = hover;
                changed
            };
            if changed {
                cx.notify(view);
            }
        }
    });

    window.on_mouse_event({
        let state = state.clone();
        move |event: &MouseUpEvent, phase, _window, cx| {
            if phase != DispatchPhase::Bubble || event.button != MouseButton::Left {
                return;
            }
            if state.borrow_mut().drag.take().is_some() {
                if let Some(hook) = &drag_hook {
                    hook(false);
                }
                cx.notify(view);
                cx.stop_propagation();
            }
        }
    });
}

/// `Interactivity::paint`'s hook: the bar of a `div` or `uniform_list` that
/// scrolls.
pub(crate) fn paint_div(
    interactivity: &crate::Interactivity,
    element_state: Option<&mut crate::InteractiveElementState>,
    bounds: Bounds<Pixels>,
    hitbox: Option<&Hitbox>,
    style: &crate::Style,
    window: &mut Window,
    cx: &mut App,
) {
    let (Some(element_state), Some(hitbox), Some(scroll_offset)) =
        (element_state, hitbox, interactivity.scroll_offset.clone())
    else {
        return;
    };
    let scrolls = point(
        style.overflow.x == crate::Overflow::Scroll,
        style.overflow.y == crate::Overflow::Scroll,
    );
    if !scrolls.x && !scrolls.y {
        return;
    }
    let state = element_state.scrollbar.get_or_insert_with(Default::default).clone();
    let max = crate::fast::layers::wheel::scroll_max(interactivity, bounds, style, window);
    let view = window.current_view();
    let subtrees = crate::fast::retained::enclosing_retained_subtrees(window);
    let container = crate::fast::layers::invalidate::painted_container(window, interactivity);
    let offset = *scroll_offset.borrow();
    let set = Rc::new(move |axis: Axis, value: Pixels, window: &mut Window, cx: &mut App| {
        {
            let mut offset = scroll_offset.borrow_mut();
            match axis {
                Axis::Vertical => offset.y = value,
                Axis::Horizontal => offset.x = value,
            }
        }
        crate::fast::retained::invalidate_retained_subtrees(window, &subtrees);
        crate::fast::layers::invalidate::note_scrolled(window, &container);
        cx.notify(view);
    });
    paint(
        &state,
        Target {
            bounds,
            hitbox: hitbox.clone(),
            scrolls,
            max,
            offset,
            view,
            set,
            drag: None,
        },
        style.scrollbars,
        window,
        cx,
    );
}

/// `List::paint`'s hook: the bar of a `list`.
pub(crate) fn paint_list(
    list: &crate::ListState,
    style: &crate::StyleRefinement,
    bounds: Bounds<Pixels>,
    hitbox: &Hitbox,
    view: EntityId,
    window: &mut Window,
    cx: &mut App,
) {
    let (state, max, offset) = {
        let inner = list.0.borrow();
        let max = inner.max_scroll_offset();
        let offset = if inner.scroll_anchor.is_none()
            && inner.alignment == crate::ListAlignment::Bottom
        {
            -max
        } else {
            let top = inner.logical_scroll_top();
            let (above, ..) = inner.items.find::<crate::ListItemSummary, _>(
                (),
                &crate::Count(top.item_ix),
                sum_tree::Bias::Right,
            );
            -(above.height + top.offset_in_item)
        };
        (inner.fast_scrollbar.clone(), max, offset)
    };
    let list_for_set = list.clone();
    let list_for_drag = list.clone();
    let set = Rc::new(move |_: Axis, value: Pixels, _: &mut Window, cx: &mut App| {
        list_for_set.set_offset_from_scrollbar(point(px(0.), value));
        cx.notify(view);
    });
    let drag = Rc::new(move |started: bool| {
        if started {
            list_for_drag.scrollbar_drag_started();
        } else {
            list_for_drag.scrollbar_drag_ended();
        }
    });
    paint(
        &state,
        Target {
            bounds,
            hitbox: hitbox.clone(),
            scrolls: point(false, true),
            max: point(px(0.), max),
            offset: point(px(0.), offset),
            view,
            set,
            drag: Some(drag),
        },
        style.scrollbars,
        window,
        cx,
    );
}
