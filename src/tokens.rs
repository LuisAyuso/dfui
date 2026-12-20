//! The scales dfui's widgets are built from: text sizes, corner radii,
//! durations and the control height. Use them in an app's own widgets so a
//! screen keeps one scale.

/// Height of buttons, fields, dropdowns and tab bars, so they line up in a
/// row: Fluent's 40 px target, on a 4 px grid.
pub const CONTROL_HEIGHT: f32 = 40.0;

/// Text sizes in px, each at least 2 px from the next so levels read apart.
pub mod text {
    /// Badges and tooltips; the smallest size Fluent and Material allow.
    pub const SMALL: f32 = 12.0;
    /// Chips, tables, snackbars and secondary text.
    pub const LABEL: f32 = 14.0;
    /// Body text and the labels of buttons, fields and tabs.
    pub const BODY: f32 = 16.0;
    /// Dialog titles.
    pub const TITLE: f32 = 20.0;
    /// Page titles.
    pub const HEADLINE: f32 = 24.0;
}

/// Corner radii in px. Nest them concentrically: a child inset by `p`
/// inside a corner of radius `r` takes `r - p`.
pub mod radius {
    /// Small parts: checkboxes, tooltips, menu rows.
    pub const SMALL: f32 = 4.0;
    /// Controls and floating surfaces: buttons, fields, menus, snackbars.
    pub const MEDIUM: f32 = 8.0;
    /// Large surfaces: dialogs and sheets.
    pub const LARGE: f32 = 16.0;
    /// Fully round ends, whatever the height: chips, toggles, badges.
    pub const PILL: f32 = 999.0;
}

/// Animation durations. Three, like Fluent's, so motion keeps one tempo.
pub mod motion {
    use std::time::Duration;

    /// State changes: hover and press fades, ticks, small growth.
    pub const SHORT: Duration = Duration::from_millis(100);
    /// Controls moving between states: toggles, tabs, the focus ring.
    pub const MEDIUM: Duration = Duration::from_millis(200);
    /// Larger moves: overlays entering and leaving, list rows, progress.
    pub const LONG: Duration = Duration::from_millis(300);
}

/// When pointer input counts as a gesture, as [`Tap`](crate::widgets::Tap) reads it.
pub mod gesture {
    use std::time::Duration;

    /// Held still this long, a press is a long press.
    pub const LONG_PRESS: Duration = Duration::from_millis(500);
    /// A second tap within this long of the first is a double tap.
    pub const DOUBLE_TAP: Duration = Duration::from_millis(300);
    /// A press that moves further than this, logical px, is a drag.
    pub const SLOP: f32 = 10.0;
}
