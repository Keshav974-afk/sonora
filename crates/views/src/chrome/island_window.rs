use gpui::prelude::*;
use gpui::{App, Bounds, Context, Entity, Pixels, Point, Render, Size, Window, div, point, px};
use state::{DynamicIslandAnchor, Sonora};
use ui::ActiveTheme as _;

use super::dynamic_island::DynamicIsland;
use crate::root::ui_font;

/// The desktop window that carries the Dynamic Island above other windows.
pub struct IslandWindow {
    island: Entity<DynamicIsland>,
}

impl IslandWindow {
    /// Open at the first frame's actual size and anchor, including the listener's interface scale.
    pub fn initial_bounds(area: Bounds<Pixels>, cx: &App) -> Bounds<Pixels> {
        bounds(DynamicIsland::initial_size(cx), area, cx)
    }

    pub fn new(cx: &mut Context<Self>) -> Self {
        let island = cx.new(DynamicIsland::desktop);
        let settings = Sonora::global(cx).settings.clone();
        cx.observe(&settings, |_, _, cx| cx.notify()).detach();
        Self { island }
    }
}

impl Render for IslandWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let settings = Sonora::global(cx).settings.read(cx);
        let font = ui_font(settings.font(), i18n::language() == i18n::Language::Persian);
        window.set_rem_size(cx.theme().font_size);
        window.set_zoom(settings.interface_scale(), cx);
        div()
            .relative()
            .size_full()
            .font(font)
            .child(self.island.clone())
    }
}

/// Follow the island's spring in the same render that paints it. Only the shadow extends
/// into the transparent room around the silhouette.
pub(super) fn fit(
    slot: Size<Pixels>,
    dragging: bool,
    window: &mut Window,
    cx: &App,
) -> Point<Pixels> {
    let current = window.bounds();
    let area = window
        .display(cx)
        .map_or(current, |display| display.visible_bounds());
    let mut next = bounds(slot, area, cx);
    if dragging {
        next.origin = current.origin;
    }
    if current != next {
        window.set_bounds(next, None);
    }
    let inset = cx.theme().metrics.pad * 1.5;
    point(inset, inset)
}

fn bounds(slot: Size<Pixels>, area: Bounds<Pixels>, cx: &App) -> Bounds<Pixels> {
    let settings = Sonora::global(cx).settings.read(cx);
    let margin = cx.theme().metrics.pad * 1.5;
    let zoom = settings.interface_scale();
    // Native bounds are in display coordinates; GPUI layout and mouse positions are zoomed.
    let size = slot.map(|side| ((side + margin * 2.) * zoom).ceil());
    let left = area.origin.x;
    let top = area.origin.y;
    let right = (area.right() - size.width).max(left);
    let bottom = (area.bottom() - size.height).max(top);
    let center = left + (area.size.width - size.width) / 2.;
    let origin = match (
        settings.dynamic_island_anchor(),
        settings.dynamic_island_spot(),
    ) {
        (DynamicIslandAnchor::Free, Some((x, y))) => point(px(x), px(y)),
        (DynamicIslandAnchor::TopLeft, _) => point(left + margin, top + margin),
        (DynamicIslandAnchor::TopRight, _) => point(right - margin, top + margin),
        (DynamicIslandAnchor::Bottom, _) => point(center, bottom - margin),
        _ => point(center, top + margin),
    };
    Bounds {
        origin: point(
            origin.x.round().clamp(left, right),
            origin.y.round().clamp(top, bottom),
        ),
        size,
    }
}
