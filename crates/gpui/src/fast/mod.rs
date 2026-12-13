//! Everything gpui-fast adds to GPUI lives under this module.
//!
//! The rest of this crate is kept as close to upstream GPUI (Zed's
//! `crates/gpui`) as possible, so that pulling in upstream changes stays a
//! matter of merging rather than of rewriting. Upstream files only *call into*
//! this module: a field holding this module's state, a line forwarding a method
//! to it, a hook at the point something happens. The logic itself — data
//! structures, algorithms, bookkeeping, tests — is written here, one file per
//! topic. See `docs/upstream-sync.md` for the rules and how they are checked.
//!
//! Nothing here is glob-imported or glob-re-exported. Code, upstream's or
//! ours, names what it uses by its place in this module —
//! `crate::fast::retained::RetainedSubtrees` — so it is always plain where it
//! comes from. The few items that are public API are exported from the crate
//! root one by one, in `gpui.rs`.

pub(crate) mod a11y;
pub(crate) mod a11y_actions;
pub(crate) mod arena;
pub(crate) mod clip_mask;
pub(crate) mod composition;
#[cfg(any(test, feature = "test-support"))]
pub(crate) mod cpu_render_support;
pub(crate) mod dependencies;
pub(crate) mod dispatch;
pub(crate) mod dynamic_textures;
pub(crate) mod effects;
pub(crate) mod erased_view;
pub(crate) mod external_texture;
pub(crate) mod em_metrics;
pub(crate) mod focus_reads;
pub(crate) mod frame_fit;
pub(crate) mod global_id;
pub(crate) mod activation;
pub(crate) mod glyphs;
pub(crate) mod hitbox_transforms;
pub(crate) mod idle_trim;
pub(crate) mod image_formats;
pub(crate) mod image_scaling;
pub(crate) mod interactive_text;
pub(crate) mod interactivity;
pub(crate) mod layers;
pub(crate) mod layout;
pub(crate) mod layout_bounds;
pub(crate) mod layout_key;
#[cfg(test)]
mod line_break;
pub(crate) mod list_measure;
pub(crate) mod misc;
pub(crate) use misc::window_removed;
pub(crate) mod number_shaping;
pub(crate) mod path_cache;
pub(crate) mod presentation_hold;
pub(crate) mod retained;
pub(crate) mod rounded_clip;
pub(crate) mod rounded_clip_scene;
pub(crate) mod scene;
pub(crate) mod scene_effects;
pub(crate) mod scroll_chain;
pub(crate) mod scrollbar;
pub(crate) mod splice;
pub(crate) mod stats;
pub(crate) mod tab_stops;
pub(crate) mod text;
pub(crate) mod text_keys;
#[cfg(any(test, feature = "test-support", feature = "bench-support"))]
pub(crate) mod installed_rendering;
#[cfg(any(test, feature = "test-support"))]
pub(crate) mod test_rendering;
#[cfg(any(test, feature = "test-support", feature = "bench-support"))]
pub(crate) mod region;
pub(crate) mod text_style;
pub(crate) mod tracked_entities;
pub(crate) mod transform;
pub(crate) mod truncation;
#[cfg(any(test, feature = "test-support"))]
pub(crate) mod ui_test;
pub(crate) mod window_paint;

#[cfg(test)]
mod tests;
