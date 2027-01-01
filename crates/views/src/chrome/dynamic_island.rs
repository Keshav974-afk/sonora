use gpui::accesskit::Role;
use gpui::prelude::*;
use gpui::{Context, Entity, FontWeight, Render, SharedString, Window, div, px, relative};
use i18n::t;
use router::{Destination, navigate};
use state::{History, Playback, PlaybackState, Sonora, StatsRange, listening_stats};
use ui::{ActiveTheme as _, Artwork, Button, Glass as _, Label, clock, runtime};

/// A compact now-playing capsule that opens into transport, progress and today's listening.
pub(crate) struct DynamicIsland {
    playback: Entity<Playback>,
    history: Entity<History>,
    open: bool,
}

impl DynamicIsland {
    pub(crate) fn new(cx: &mut Context<Self>) -> Self {
        let playback = Sonora::global(cx).playback.clone();
        let history = Sonora::global(cx).history.clone();
        let settings = Sonora::global(cx).settings.clone();
        let ticks = playback.read(cx).ticks().clone();
        cx.observe(&playback, |_, _, cx| cx.notify()).detach();
        cx.observe(&ticks, |_, _, cx| cx.notify()).detach();
        cx.observe(&history, |_, _, cx| cx.notify()).detach();
        cx.observe(&settings, |_, _, cx| cx.notify()).detach();
        Self {
            playback,
            history,
            open: false,
        }
    }
}

impl Render for DynamicIsland {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let settings = Sonora::global(cx).settings.read(cx);
        if !settings.dynamic_island() {
            return div().into_any_element();
        }
        let playback = self.playback.read(cx);
        let Some(track) = playback.track() else {
            self.open = false;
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

        div()
            .id("dynamic-island")
            .role(Role::Group)
            .aria_label(name)
            .flex()
            .flex_col()
            .items_center()
            .child(
                div()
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
                        this.rounded(theme.radius).px_3().py_2().w(px(360.))
                    })
                    .when(!open, |this| this.max_w(px(320.)))
                    .popover_surface(cx)
                    .shadow_lg()
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.open = !this.open;
                        cx.notify();
                    }))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(Artwork::new(cover).size(px(28.)).rounded_full())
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
                            .child(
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
                            .child(
                                Label::new(match playing {
                                    true => t!("island-playing"),
                                    false => t!("island-paused"),
                                })
                                .text_size(theme.text(ui::Text::Small))
                                .text_color(theme.primary),
                            ),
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
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .child(
                                            Label::new(t!(
                                                "island-today",
                                                time = today_label.as_ref()
                                            ))
                                            .text_size(theme.text(ui::Text::Small))
                                            .text_color(theme.muted_foreground),
                                        )
                                        .child(
                                            Button::new("island-open-stats")
                                                .ghost()
                                                .label(t!("nav-stats"))
                                                .on_click(|_, _, cx| {
                                                    cx.stop_propagation();
                                                    navigate(Destination::Stats, cx);
                                                }),
                                        ),
                                ),
                        )
                    }),
            )
            .into_any_element()
    }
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
