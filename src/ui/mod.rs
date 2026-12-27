pub mod app_icon;
pub mod card_surface;
pub mod cat_style;
pub mod cli_input;
pub mod clip_zoom;
pub mod device_menu;
pub mod quality_menu;
pub mod dirty;
#[cfg(debug_assertions)]
pub mod demo;
pub mod dock;
pub mod editor;
pub mod editor_layout;
pub mod editor_paint;
pub mod editor_popover;
#[cfg(test)]
mod font_coverage;
pub mod fonts;
pub mod frame_clock;
pub mod geometry;
pub mod glass;
pub mod glass_fade;
pub mod glass_policy;
pub mod hotkey_rec;
#[cfg(test)]
mod icon_frames;
pub mod icons;
pub mod live;
pub mod live_mask;
pub mod mascot;
// The setting that turns it on is not there yet.
#[allow(dead_code)]
pub mod mascot3d;
pub mod menu_pop;
pub mod month_grid;
pub mod motion;
pub mod notch_colour;
pub mod notch_fill;
pub mod panel_layout;
pub mod panel_tips;
pub mod peek_face;
pub mod phone_view;
pub mod play;
pub mod render;
pub mod robot;
pub mod settings;
pub mod settings_controls;
pub mod settings_layout;
pub mod settings_search;
pub mod settings_window;
pub mod shelf_motion;
pub mod tray;
pub mod transcript_menu;
pub mod tooltip;
pub mod tray_dot;
pub mod window;
