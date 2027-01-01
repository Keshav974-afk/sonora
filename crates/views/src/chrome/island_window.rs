use gpui::prelude::*;
use gpui::{Context, Entity, Render, Window, div};
use state::{DynamicIslandPlace, Sonora};
use ui::ActiveTheme as _;

use super::dynamic_island::{DynamicIsland, desktop_bounds, desktop_window_size};

/// The desktop window that carries the Dynamic Island above other windows.
pub struct IslandWindow {
    island: Entity<DynamicIsland>,
}

impl IslandWindow {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let island = cx.new(DynamicIsland::desktop);
        cx.observe(&island, |_, _, cx| cx.notify()).detach();
        let settings = Sonora::global(cx).settings.clone();
        cx.observe(&settings, |_, _, cx| cx.notify()).detach();
        Self { island }
    }
}

impl Render for IslandWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let settings = Sonora::global(cx).settings.read(cx);
        let open = settings.dynamic_island_open() || self.island.read(cx).expanded();
        let size = desktop_window_size(
            settings.dynamic_island_size(),
            open,
            settings.dynamic_island_today(),
        );
        let dragging = self.island.read(cx).dragging();
        if settings.dynamic_island()
            && settings.dynamic_island_place() == DynamicIslandPlace::Desktop
            && !dragging
        {
            let area = window
                .display(cx)
                .map(|display| display.visible_bounds())
                .unwrap_or_else(|| window.bounds());
            let bounds = desktop_bounds(
                settings.dynamic_island_anchor(),
                settings.dynamic_island_spot(),
                size,
                area,
            );
            if window.bounds() != bounds {
                window.set_bounds(bounds, None);
            }
        } else if window.bounds().size != size {
            window.resize(size);
        }

        window.set_rem_size(cx.theme().font_size);
        window.set_zoom(Sonora::global(cx).settings.read(cx).interface_scale(), cx);
        div().size_full().child(self.island.clone())
    }
}
