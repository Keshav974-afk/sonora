use gpui::accesskit::Role;
use gpui::prelude::*;
use gpui::{
    Bounds, Context, DispatchPhase, Entity, FontWeight, MouseButton, MouseMoveEvent, MouseUpEvent,
    Pixels, Point, Render, SharedString, Size,     WeakEntity, Window, canvas, div, point, px, relative,
};
use i18n::t;
use state::{
    DynamicIslandAnchor, DynamicIslandPlace, DynamicIslandSize, History, Playback, PlaybackState,
    Sonora, StatsRange, listening_stats,
};
use ui::{ActiveTheme as _, Artwork, Button, Glass as _, Label, clock, runtime};

/// Room around the desktop capsule so its shadow is not clipped by the window.
pub(crate) const DESKTOP_PAD: f32 = 16.;
/// How far the pointer must move before a press becomes a drag.
const DRAG: f32 = 4.;

/// A compact now-playing capsule that opens into transport, progress and today's listening.
pub struct DynamicIsland {
    playback: Entity<Playback>,
    history: Entity<History>,
    desktop: bool,
    open: bool,
    prefer_open: bool,
    drag: Option<Drag>,
}

struct Drag {
    start: Point<Pixels>,
    origin: Point<Pixels>,
    moved: bool,
}

impl DynamicIsland {
    pub(crate) fn new(cx: &mut Context<Self>) -> Self {
        Self::build(false, cx)
    }

    pub(crate) fn desktop(cx: &mut Context<Self>) -> Self {
        Self::build(true, cx)
    }

    fn build(desktop: bool, cx: &mut Context<Self>) -> Self {
        let playback = Sonora::global(cx).playback.clone();
        let history = Sonora::global(cx).history.clone();
        let settings = Sonora::global(cx).settings.clone();
        let ticks = playback.read(cx).ticks().clone();
        let prefer_open = settings.read(cx).dynamic_island_open();
        cx.observe(&playback, |_, _, cx| cx.notify()).detach();
        cx.observe(&ticks, |_, _, cx| cx.notify()).detach();
        cx.observe(&history, |_, _, cx| cx.notify()).detach();
        cx.observe(&settings, |this, settings, cx| {
            let prefer = settings.read(cx).dynamic_island_open();
            if prefer != this.prefer_open {
                this.prefer_open = prefer;
                this.open = prefer;
            }
            cx.notify();
        })
        .detach();
        Self {
            playback,
            history,
            desktop,
            open: prefer_open,
            prefer_open,
            drag: None,
        }
    }

    pub(crate) fn dragging(&self) -> bool {
        self.drag.as_ref().is_some_and(|drag| drag.moved)
    }

    pub(crate) fn expanded(&self) -> bool {
        self.open
    }

    fn press(&mut self, position: Point<Pixels>, window: &Window, cx: &mut Context<Self>) {
        let origin = match self.desktop {
            true => window.bounds().origin,
            false => self.slot_origin(window, cx),
        };
        self.drag = Some(Drag {
            start: position,
            origin,
            moved: false,
        });
    }

    fn drag_to(&mut self, position: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(drag) = self.drag.as_mut() else {
            return;
        };
        let dx = position.x - drag.start.x;
        let dy = position.y - drag.start.y;
        if !drag.moved && dx.abs() < px(DRAG) && dy.abs() < px(DRAG) {
            return;
        }
        drag.moved = true;
        let origin = drag.origin;
        if self.desktop {
            let bounds = window.bounds();
            window.set_bounds(
                Bounds {
                    origin: point(origin.x + dx, origin.y + dy),
                    size: bounds.size,
                },
                None,
            );
        } else {
            let settings = Sonora::global(cx).settings.clone();
            let x = (origin.x + dx) / px(1.);
            let y = (origin.y + dy) / px(1.);
            settings.update(cx, |settings, cx| {
                settings.set_dynamic_island_spot(x, y, cx)
            });
        }
        cx.notify();
    }

    fn release(&mut self, window: &Window, cx: &mut Context<Self>) {
        let Some(drag) = self.drag.take() else {
            return;
        };
        if drag.moved {
            if self.desktop {
                let origin = window.bounds().origin;
                let settings = Sonora::global(cx).settings.clone();
                settings.update(cx, |settings, cx| {
                    settings.set_dynamic_island_spot(origin.x / px(1.), origin.y / px(1.), cx);
                });
            }
        } else {
            self.open = !self.open;
        }
        cx.notify();
    }

    fn slot_origin(&self, window: &Window, cx: &Context<Self>) -> Point<Pixels> {
        let settings = Sonora::global(cx).settings.read(cx);
        let slot = slot_size(settings.dynamic_island_size(), self.open);
        in_window_origin(
            settings.dynamic_island_anchor(),
            settings.dynamic_island_spot(),
            slot,
            window,
            cx,
        )
    }
}

impl Render for DynamicIsland {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let settings = Sonora::global(cx).settings.read(cx);
        if !settings.dynamic_island() {
            return div().into_any_element();
        }
        if self.desktop != (settings.dynamic_island_place() == DynamicIslandPlace::Desktop) {
            return div().into_any_element();
        }
        let playback = self.playback.read(cx);
        let Some(track) = playback.track() else {
            self.open = self.prefer_open;
            return div().into_any_element();
        };
        let theme = *cx.theme();
        let playing = matches!(playback.state(), PlaybackState::Playing);
        let title = SharedString::from(track.name.clone());
        let artist = SharedString::from(track.artists.to_string());
        let cover = track.cover.as_ref().map(ToString::to_string);
        let position = playback.live_position();
        let duration = track.duration;
        let progress = match duration.is_zero() {
            true => 0.,
            false => (position.as_secs_f32() / duration.as_secs_f32()).clamp(0., 1.),
        };
        let show_today = settings.dynamic_island_today();
        let island_size = settings.dynamic_island_size();
        let today = listening_stats(
            self.history.read(cx).tracks(),
            StatsRange::All,
            jiff::Timestamp::now(),
            &jiff::tz::TimeZone::system(),
        );
        let today_label = match today.today_listened.is_zero() {
            true => t!("stats-plays", count = today.today_plays as i64),
            false => runtime(today.today_listened),
        };
        let open = self.open;
        let name = t!("island-label", title = &title);
        let cover_side = px(island_size.cover());
        let dragging = self.dragging();

        let pill = div()
            .id("dynamic-island-pill")
            .role(Role::Button)
            .aria_label(t!("island-toggle"))
            .aria_expanded(open)
            .flex()
            .flex_col()
            .gap_2()
            .px_2()
            .py_1p5()
            .rounded_full()
            .when(open, |this| {
                this.rounded(theme.radius)
                    .px_3()
                    .py_2()
                    .w(px(island_size.open_width()))
            })
            .when(!open, |this| this.max_w(px(island_size.compact_width())))
            .popover_surface(cx)
            .shadow_lg()
            .cursor_pointer()
            .when(dragging, |this| this.cursor_grabbing())
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &gpui::MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.press(event.position, window, cx);
                }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(Artwork::new(cover).size(cover_side).rounded_full())
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .min_w_0()
                            .flex_1()
                            .child(
                                Label::new(title)
                                    .truncate()
                                    .font_weight(FontWeight::SEMIBOLD),
                            )
                            .child(
                                Label::new(artist)
                                    .truncate()
                                    .text_size(theme.text(ui::Text::Small))
                                    .text_color(theme.muted_foreground),
                            ),
                    )
                    .when(show_today, |this| {
                        this.child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1()
                                .px_2()
                                .py_0p5()
                                .rounded_full()
                                .bg(theme.secondary)
                                .child(
                                    Label::new(today_label.clone())
                                        .text_size(theme.text(ui::Text::Small)),
                                ),
                        )
                    }),
            )
            .when(open, |this| {
                this.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(
                            div()
                                .h(px(3.))
                                .w_full()
                                .rounded_full()
                                .bg(theme.secondary)
                                .child(
                                    div()
                                        .h_full()
                                        .w(relative(progress))
                                        .rounded_full()
                                        .bg(theme.primary),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    Label::new(clock(position))
                                        .text_size(theme.text(ui::Text::Small))
                                        .text_color(theme.muted_foreground),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_1()
                                        .child(transport(
                                            "island-previous",
                                            "icons/skip-back.svg",
                                            "player-previous",
                                            cx,
                                            |playback, cx| playback.previous(cx),
                                        ))
                                        .child(transport(
                                            "island-toggle-play",
                                            match playing {
                                                true => "icons/pause.svg",
                                                false => "icons/play.svg",
                                            },
                                            match playing {
                                                true => "play-pause",
                                                false => "common-play",
                                            },
                                            cx,
                                            |playback, cx| playback.toggle_play(cx),
                                        ))
                                        .child(transport(
                                            "island-next",
                                            "icons/skip-forward.svg",
                                            "player-next",
                                            cx,
                                            |playback, cx| playback.next(cx),
                                        )),
                                )
                                .child(
                                    Label::new(clock(duration))
                                        .text_size(theme.text(ui::Text::Small))
                                        .text_color(theme.muted_foreground),
                                ),
                        )
                        .when(show_today, |this| {
                            this.child(
                                Label::new(t!("island-today", time = today_label.as_ref()))
                                    .text_size(theme.text(ui::Text::Small))
                                    .text_color(theme.muted_foreground),
                            )
                        }),
                )
            });

        let island = div()
            .id("dynamic-island")
            .role(Role::Group)
            .aria_label(name)
            .child(pill)
            .child(drag_tracker(cx.entity().downgrade()));

        if self.desktop {
            return div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .child(island)
                .into_any_element();
        }

        let slot = slot_size(island_size, open);
        let origin = self.slot_origin(window, cx);
        div()
            .absolute()
            .inset_0()
            .child(
                div()
                    .absolute()
                    .left(origin.x)
                    .top(origin.y)
                    .w(slot.width)
                    .flex()
                    .justify_center()
                    .child(island),
            )
            .into_any_element()
    }
}

/// Keeps a drag going after the pointer leaves the capsule.
fn drag_tracker(island: WeakEntity<DynamicIsland>) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |_, _, window, _| {
            let moved = island.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture {
                    moved
                        .update(cx, |this, cx| this.drag_to(event.position, window, cx))
                        .ok();
                }
            });
            let released = island;
            window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                    released
                        .update(cx, |this, cx| this.release(window, cx))
                        .ok();
                }
            });
        },
    )
}

fn transport(
    id: &'static str,
    icon: &'static str,
    label: &'static str,
    cx: &mut Context<DynamicIsland>,
    press: fn(&mut Playback, &mut Context<Playback>),
) -> Button {
    let playback = cx.entity();
    Button::new(id)
        .ghost()
        .icon(icon)
        .tooltip(label)
        .on_click(move |_, _, cx| {
            cx.stop_propagation();
            let island = playback.clone();
            island.update(cx, |island, cx| {
                let playback = island.playback.clone();
                playback.update(cx, press);
            });
        })
}

pub(crate) fn slot_size(size: DynamicIslandSize, open: bool) -> Size<Pixels> {
    let width = match open {
        true => size.open_width(),
        false => size.compact_width(),
    };
    let height = match open {
        true => size.cover() + 112.,
        false => size.cover() + 20.,
    };
    gpui::size(px(width), px(height))
}

pub(crate) fn desktop_window_size(size: DynamicIslandSize, open: bool, today: bool) -> Size<Pixels> {
    let slot = slot_size(size, open);
    let trim = match open && !today {
        true => px(56.),
        false => px(0.),
    };
    gpui::size(
        slot.width + px(DESKTOP_PAD * 2.),
        slot.height + px(DESKTOP_PAD * 2.) - trim,
    )
}

/// Where the desktop window sits for the chosen anchor, or for the spot it was dragged to.
pub(crate) fn desktop_bounds(
    anchor: DynamicIslandAnchor,
    spot: Option<(f32, f32)>,
    window_size: Size<Pixels>,
    area: Bounds<Pixels>,
) -> Bounds<Pixels> {
    let margin = px(12.);
    let max_x = (area.right() - window_size.width).max(area.origin.x);
    let max_y = (area.bottom() - window_size.height).max(area.origin.y);
    let origin = match (anchor, spot) {
        (DynamicIslandAnchor::Free, Some((x, y))) => point(px(x), px(y)),
        (DynamicIslandAnchor::TopLeft, _) => point(area.origin.x + margin, area.origin.y + margin),
        (DynamicIslandAnchor::TopRight, _) => point(max_x - margin, area.origin.y + margin),
        (DynamicIslandAnchor::Bottom, _) => point(
            area.origin.x + (area.size.width - window_size.width) / 2.,
            max_y - margin,
        ),
        _ => point(
            area.origin.x + (area.size.width - window_size.width) / 2.,
            area.origin.y + margin,
        ),
    };
    Bounds {
        origin: point(
            origin.x.clamp(area.origin.x, max_x),
            origin.y.clamp(area.origin.y, max_y),
        ),
        size: window_size,
    }
}

fn in_window_origin(
    anchor: DynamicIslandAnchor,
    spot: Option<(f32, f32)>,
    slot: Size<Pixels>,
    window: &Window,
    cx: &Context<DynamicIsland>,
) -> Point<Pixels> {
    let view = window.viewport_size();
    let margin = px(12.);
    let top = ui::snapped(cx.theme().metrics.title_bar, window) + px(8.);
    let max_x = (view.width - slot.width - margin).max(margin);
    let max_y = (view.height - slot.height - px(88.)).max(top);
    let origin = match (anchor, spot) {
        (DynamicIslandAnchor::Free, Some((x, y))) => point(px(x), px(y)),
        (DynamicIslandAnchor::TopLeft, _) => point(margin, top),
        (DynamicIslandAnchor::TopRight, _) => point(max_x, top),
        (DynamicIslandAnchor::Bottom, _) => {
            point((view.width - slot.width) / 2., max_y)
        }
        _ => point((view.width - slot.width) / 2., top),
    };
    point(origin.x.clamp(margin, max_x), origin.y.clamp(top, max_y))
}
