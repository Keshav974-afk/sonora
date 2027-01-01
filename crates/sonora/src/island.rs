use gpui::{
    App, AppContext as _, Bounds, TitlebarOptions, WindowBackgroundAppearance, WindowBounds,
    WindowDecorations, WindowKind, WindowOptions, point, px,
};
use state::{DynamicIslandAnchor, DynamicIslandPlace, Sonora};
use ui::ActiveTheme as _;
use views::IslandWindow;

/// Keeps the desktop Dynamic Island open while a song is playing and the island is set to float
/// on the desktop.
pub fn install(cx: &mut App) {
    let settings = Sonora::global(cx).settings.clone();
    let playback = Sonora::global(cx).playback.clone();
    cx.observe(&settings, |_, cx| sync(cx)).detach();
    cx.observe(&playback, |_, cx| sync(cx)).detach();
    cx.on_window_closed(|cx, _| cx.defer(sync)).detach();
    cx.defer(sync);
}

/// Closes the desktop island. Used when the last real window goes away and Sonora should quit.
pub fn close(cx: &mut App) {
    for window in island_windows(cx) {
        window
            .update(cx, |_, window, _| window.remove_window())
            .ok();
    }
}

pub fn sync(cx: &mut App) {
    if wanted(cx) {
        if island_windows(cx).is_empty() {
            open(cx);
        }
    } else if !island_windows(cx).is_empty() {
        close(cx);
    }
}

fn wanted(cx: &App) -> bool {
    let settings = Sonora::global(cx).settings.read(cx);
    if !settings.dynamic_island() || settings.dynamic_island_place() != DynamicIslandPlace::Desktop {
        return false;
    }
    if Sonora::global(cx).playback.read(cx).track().is_none() {
        return false;
    }
    host_open(cx) || tray_holds(cx)
}

fn host_open(cx: &App) -> bool {
    cx.windows().into_iter().any(|window| {
        window.downcast::<views::Root>().is_some()
            || window.downcast::<views::MiniPlayer>().is_some()
    })
}

fn tray_holds(cx: &App) -> bool {
    let settings = Sonora::global(cx).settings.read(cx);
    settings.tray_icon() && settings.close_to_tray()
}

fn island_windows(cx: &App) -> Vec<gpui::AnyWindowHandle> {
    cx.windows()
        .into_iter()
        .filter(|window| window.downcast::<IslandWindow>().is_some())
        .collect()
}

fn open(cx: &mut App) {
    let display = cx.primary_display();
    let settings = Sonora::global(cx).settings.read(cx);
    let size = gpui::size(
        px(settings.dynamic_island_size().compact_width() + 32.),
        px(settings.dynamic_island_size().cover() + 52.),
    );
    let area = display
        .as_ref()
        .map(|display| display.visible_bounds())
        .unwrap_or_else(|| Bounds::centered(None, size, cx));
    let bounds = place(
        settings.dynamic_island_anchor(),
        settings.dynamic_island_spot(),
        size,
        area,
    );
    let font = cx.theme().font_size;
    let opened = cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            display_id: display.map(|display| display.id()),
            window_background: WindowBackgroundAppearance::Transparent,
            kind: WindowKind::PopUp,
            focus: false,
            is_movable: true,
            is_resizable: false,
            is_minimizable: false,
            titlebar: Some(TitlebarOptions {
                title: Some(i18n::t!("island-window-title")),
                appears_transparent: true,
                traffic_light_position: Some(point(px(-80.), px(0.))),
            }),
            window_decorations: Some(WindowDecorations::Client),
            window_min_size: Some(size),
            app_id: Some(crate::assets::app_id().into()),
            ..Default::default()
        },
        move |window, cx| {
            window.set_rem_size(font);
            cx.new(IslandWindow::new)
        },
    );
    cx.spawn(async move |_| {
        if let Err(error) = opened.await {
            log::error!("window: cannot open the Dynamic Island: {error:#}");
        }
    })
    .detach();
}

fn place(
    anchor: DynamicIslandAnchor,
    spot: Option<(f32, f32)>,
    size: gpui::Size<gpui::Pixels>,
    area: Bounds<gpui::Pixels>,
) -> Bounds<gpui::Pixels> {
    let margin = px(12.);
    let max_x = (area.right() - size.width).max(area.origin.x);
    let max_y = (area.bottom() - size.height).max(area.origin.y);
    let origin = match (anchor, spot) {
        (DynamicIslandAnchor::Free, Some((x, y))) => point(px(x), px(y)),
        (DynamicIslandAnchor::TopLeft, _) => point(area.origin.x + margin, area.origin.y + margin),
        (DynamicIslandAnchor::TopRight, _) => point(max_x - margin, area.origin.y + margin),
        (DynamicIslandAnchor::Bottom, _) => point(
            area.origin.x + (area.size.width - size.width) / 2.,
            max_y - margin,
        ),
        _ => point(
            area.origin.x + (area.size.width - size.width) / 2.,
            area.origin.y + margin,
        ),
    };
    Bounds {
        origin: point(
            origin.x.clamp(area.origin.x, max_x),
            origin.y.clamp(area.origin.y, max_y),
        ),
        size,
    }
}
