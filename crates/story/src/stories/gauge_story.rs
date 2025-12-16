use std::f32::consts::PI;

use gpui::{
    App, AppContext, Bounds, Context, Entity, FocusHandle, Focusable, Hsla, IntoElement,
    ParentElement, PathBuilder, Pixels, Render, RenderOnce, SharedString, Styled, Window, point,
    prelude::FluentBuilder, px,
};
use gpui_component::{ActiveTheme, PixelsExt, StyledExt, h_flex, v_flex};

use crate::section;

/// The level of a gauge, representing different states.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GaugeLevel {
    /// Safe state - typically green
    Safe,
    /// Warning state - typically yellow/orange
    Warning,
    /// Error/Danger state - typically red
    Error,
}

impl GaugeLevel {
    /// Get the display label for this level.
    pub fn label(&self) -> &'static str {
        match self {
            GaugeLevel::Safe => "Safe",
            GaugeLevel::Warning => "Warning",
            GaugeLevel::Error => "Error",
        }
    }

    /// Get the theme-aware color for this level.
    pub fn color(&self, cx: &App) -> Hsla {
        match self {
            GaugeLevel::Safe => cx.theme().green,
            GaugeLevel::Warning => cx.theme().yellow,
            GaugeLevel::Error => cx.theme().red,
        }
    }

    /// Get the light theme-aware color for this level.
    #[allow(dead_code)]
    pub fn color_light(&self, cx: &App) -> Hsla {
        match self {
            GaugeLevel::Safe => cx.theme().green_light,
            GaugeLevel::Warning => cx.theme().yellow_light,
            GaugeLevel::Error => cx.theme().red_light,
        }
    }
}

/// Data needed for painting the gauge
#[derive(Clone)]
struct GaugePaintData {
    size: f32,
    center: f32,
    outer_radius: f32,
    inner_radius: f32,
    tick_inner_radius: f32,
    tick_outer_radius: f32,
    level_color: Hsla,
    muted_color: Hsla,
    background: Hsla,
    /// Normalized value from 0.0 to 1.0
    value_normalized: f32,
    bounds: Bounds<Pixels>,
}

/// A gauge widget that displays a value in a semi-circular dial.
#[derive(IntoElement)]
pub struct Gauge {
    /// The current value of the gauge (0.0 - 100.0)
    value: f32,
    /// The level/state of the gauge
    level: GaugeLevel,
    /// Size of the gauge in pixels
    size: f32,
    /// Optional label to display below the gauge
    label: Option<SharedString>,
    /// Optional sublabel to display below the main label
    sublabel: Option<SharedString>,
}

impl Gauge {
    /// Create a new gauge with a given value and level.
    pub fn new(value: f32, level: GaugeLevel) -> Self {
        Self {
            value: value.clamp(0.0, 100.0),
            level,
            size: 120.0,
            label: None,
            sublabel: None,
        }
    }

    /// Set the size of the gauge.
    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    /// Set the label to display.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Set the sublabel to display.
    pub fn sublabel(mut self, sublabel: impl Into<SharedString>) -> Self {
        self.sublabel = Some(sublabel.into());
        self
    }
}

impl RenderOnce for Gauge {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let size = self.size;
        let center = size / 2.0;
        let outer_radius = size * 0.45;
        let inner_radius = size * 0.32;
        let tick_inner_radius = size * 0.38;
        let tick_outer_radius = size * 0.44;

        let level_color = self.level.color(cx);
        let muted_color = cx.theme().muted_foreground;
        let background = cx.theme().background;

        // Normalize value to 0.0 - 1.0
        let value_normalized = self.value / 100.0;

        // Build the gauge visualization using a canvas
        let gauge_canvas = gpui::canvas(
            move |bounds, _window, _cx| GaugePaintData {
                size,
                center,
                outer_radius,
                inner_radius,
                tick_inner_radius,
                tick_outer_radius,
                level_color,
                muted_color,
                background,
                value_normalized,
                bounds,
            },
            move |_bounds, data, window, _cx| {
                // Center of the gauge
                let center_x = data.bounds.origin.x.as_f32() + data.center;
                let center_y = data.bounds.origin.y.as_f32() + data.center * 0.9;

                // Gauge arc parameters:
                // - Start at bottom-left (135° in screen coords)
                // - Go counterclockwise through top to bottom-right (45° in screen coords)
                // - Total sweep is 270°
                //
                // In screen coordinates (Y-axis down):
                // - 0° = right
                // - 90° = down
                // - 180° = left
                // - 270° = up (or -90°)
                //
                // For a gauge opening downward:
                // - Start: 135° (bottom-left, pointing to lower-left)
                // - End: 45° (bottom-right, pointing to lower-right)
                // - Going counterclockwise (through 180°, 270°, 0°)

                let start_angle = 135.0_f32.to_radians(); // Bottom-left
                let sweep_angle = 270.0_f32.to_radians(); // 270° counterclockwise

                // Draw tick marks
                let num_ticks = 30;
                for i in 0..=num_ticks {
                    let t = i as f32 / num_ticks as f32;
                    // Go counterclockwise from start
                    let angle = start_angle + t * sweep_angle;

                    let cos_angle = angle.cos();
                    let sin_angle = angle.sin();

                    let x1 = center_x + data.tick_inner_radius * cos_angle;
                    let y1 = center_y + data.tick_inner_radius * sin_angle;
                    let x2 = center_x + data.tick_outer_radius * cos_angle;
                    let y2 = center_y + data.tick_outer_radius * sin_angle;

                    let mut builder = PathBuilder::stroke(px(1.5));
                    builder.move_to(point(px(x1), px(y1)));
                    builder.line_to(point(px(x2), px(y2)));
                    if let Ok(path) = builder.build() {
                        window.paint_path(path, data.muted_color.opacity(0.5));
                    }
                }

                // Draw the filled arc (value portion)
                let value_sweep = data.value_normalized * sweep_angle;
                draw_arc(
                    center_x,
                    center_y,
                    data.inner_radius,
                    data.outer_radius,
                    start_angle,
                    start_angle + value_sweep,
                    data.level_color,
                    window,
                );

                // Draw the needle
                let needle_angle = start_angle + data.value_normalized * sweep_angle;
                let needle_length = data.outer_radius * 0.85;
                let needle_base_width = 4.0;

                let tip_x = center_x + needle_length * needle_angle.cos();
                let tip_y = center_y + needle_length * needle_angle.sin();

                // Perpendicular offset for base
                let perp_angle = needle_angle + PI / 2.0;
                let base_dx = needle_base_width * 0.5 * perp_angle.cos();
                let base_dy = needle_base_width * 0.5 * perp_angle.sin();

                // Create needle triangle path
                let mut builder = PathBuilder::fill();
                builder.move_to(point(px(center_x - base_dx), px(center_y - base_dy)));
                builder.line_to(point(px(tip_x), px(tip_y)));
                builder.line_to(point(px(center_x + base_dx), px(center_y + base_dy)));
                if let Ok(path) = builder.build() {
                    window.paint_path(path, data.background.opacity(0.95));
                }

                // Draw center circle
                let center_radius = 5.0;
                let mut builder = PathBuilder::fill();
                builder.move_to(point(px(center_x + center_radius), px(center_y)));
                builder.arc_to(
                    point(px(center_radius), px(center_radius)),
                    px(0.0),
                    false,
                    true,
                    point(px(center_x - center_radius), px(center_y)),
                );
                builder.arc_to(
                    point(px(center_radius), px(center_radius)),
                    px(0.0),
                    false,
                    true,
                    point(px(center_x + center_radius), px(center_y)),
                );
                if let Ok(path) = builder.build() {
                    window.paint_path(path, data.background);
                }
            },
        )
        .size(px(size));

        h_flex()
            .gap_4()
            .items_center()
            .py_4()
            .px_6()
            .rounded_lg()
            .bg(cx.theme().muted.opacity(0.3))
            .child(gauge_canvas)
            .child(
                v_flex()
                    .gap_1()
                    .child(
                        gpui::div()
                            .text_xl()
                            .font_semibold()
                            .text_color(level_color)
                            .child(self.label.unwrap_or_else(|| self.level.label().into())),
                    )
                    .when_some(self.sublabel, |this, sublabel| {
                        this.child(
                            gpui::div()
                                .text_sm()
                                .text_color(cx.theme().muted_foreground)
                                .child(sublabel),
                        )
                    }),
            )
    }
}

fn draw_arc(
    cx: f32,
    cy: f32,
    inner_r: f32,
    outer_r: f32,
    start: f32,
    end: f32,
    color: Hsla,
    window: &mut Window,
) {
    let segments = 32;
    let mut builder = PathBuilder::fill();

    // Outer arc (from start to end)
    for i in 0..=segments {
        let t = i as f32 / segments as f32;
        let angle = start + t * (end - start);
        let x = cx + outer_r * angle.cos();
        let y = cy + outer_r * angle.sin();

        if i == 0 {
            builder.move_to(point(px(x), px(y)));
        } else {
            builder.line_to(point(px(x), px(y)));
        }
    }

    // Inner arc (reverse direction, from end to start)
    for i in (0..=segments).rev() {
        let t = i as f32 / segments as f32;
        let angle = start + t * (end - start);
        let x = cx + inner_r * angle.cos();
        let y = cy + inner_r * angle.sin();
        builder.line_to(point(px(x), px(y)));
    }

    if let Ok(path) = builder.build() {
        window.paint_path(path, color);
    }
}

pub struct GaugeStory {
    focus_handle: FocusHandle,
}

impl GaugeStory {
    fn new(_: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
        }
    }

    pub fn view(window: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|cx| Self::new(window, cx))
    }
}

impl super::Story for GaugeStory {
    fn title() -> &'static str {
        "Gauge"
    }

    fn description() -> &'static str {
        "A gauge component that displays values with different status levels."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

impl Focusable for GaugeStory {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for GaugeStory {
    fn render(&mut self, _: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .size_full()
            .gap_6()
            .p_4()
            .child(
                section("Gauge Levels")
                    .gap_6()
                    .child(
                        Gauge::new(25.0, GaugeLevel::Safe)
                            .size(120.0)
                            .sublabel("Updated To: 2024-12-15"),
                    )
                    .child(
                        Gauge::new(65.0, GaugeLevel::Warning)
                            .size(120.0)
                            .sublabel("Updated To: 2024-12-15"),
                    )
                    .child(
                        Gauge::new(90.0, GaugeLevel::Error)
                            .size(120.0)
                            .sublabel("Updated To: 2024-12-15"),
                    ),
            )
            .child(
                section("Different Sizes")
                    .gap_6()
                    .child(Gauge::new(30.0, GaugeLevel::Safe).size(80.0).label("Small"))
                    .child(
                        Gauge::new(50.0, GaugeLevel::Warning)
                            .size(120.0)
                            .label("Medium"),
                    )
                    .child(
                        Gauge::new(75.0, GaugeLevel::Error)
                            .size(160.0)
                            .label("Large"),
                    ),
            )
            .child(
                section("Custom Values")
                    .gap_6()
                    .child(
                        Gauge::new(0.0, GaugeLevel::Safe)
                            .size(100.0)
                            .label("0%")
                            .sublabel("Minimum"),
                    )
                    .child(
                        Gauge::new(50.0, GaugeLevel::Warning)
                            .size(100.0)
                            .label("50%")
                            .sublabel("Half"),
                    )
                    .child(
                        Gauge::new(100.0, GaugeLevel::Error)
                            .size(100.0)
                            .label("100%")
                            .sublabel("Maximum"),
                    ),
            )
    }
}
