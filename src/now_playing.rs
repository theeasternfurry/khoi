//! Hiển thị bài hát Termusic đang phát qua MPRIS, chữ chạy ngang khi quá dài.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use iced::advanced::graphics::text::Paragraph as GraphicsParagraph;
use iced::advanced::text::{
    Alignment, LineHeight, Paragraph as _, Shaping, Text as CoreText, Wrapping,
};
use iced::futures::channel::mpsc::Sender;
use iced::futures::{SinkExt, Stream, StreamExt};
use iced::widget::canvas;
use iced::widget::canvas::{Frame, Geometry, Program};
use iced::widget::{column, container, progress_bar, row, text};
use iced::{
    Background, Border, Color, Font, Length, Pixels, Point, Rectangle, Renderer, Size,
    Subscription, Task, Theme, alignment, mouse,
};
use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::{OwnedValue, Value};

use crate::app::Message;
use crate::theme::Colors;

/// Chu kỳ cập nhật vị trí chữ chạy.
pub const TICK: Duration = Duration::from_millis(33);

const POLL_INTERVAL: Duration = Duration::from_millis(500);
const TEXT_SIZE: f32 = 15.0;
const LINE_HEIGHT: f32 = 1.2;
const SCROLL_SPEED: f32 = 36.0;
const LOOP_GAP: f32 = 48.0;
const MARQUEE_HEIGHT: f32 = 22.0;
const PLACEHOLDER: &str = "Nothing playing";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MarqueeDirection {
    /// Chữ chạy từ phải sang trái.
    #[default]
    RightToLeft,
    /// Chữ chạy từ trái sang phải.
    LeftToRight,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PlaybackStatus {
    Playing,
    Paused,
    #[default]
    Stopped,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Track {
    pub title: String,
    pub artist: String,
}

impl Track {
    fn label(&self) -> String {
        match (self.title.is_empty(), self.artist.is_empty()) {
            (false, false) => format!("{} — {}", self.title, self.artist),
            (false, true) => self.title.clone(),
            (true, false) => self.artist.clone(),
            (true, true) => String::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PlaybackState {
    pub track: Option<Track>,
    pub position: Duration,
    pub duration: Option<Duration>,
    pub status: PlaybackStatus,
}

#[derive(Debug, Clone)]
pub struct NowPlaying {
    pub track: Option<Track>,
    text: String,
    text_width: f32,
    distance: f32,
    direction: MarqueeDirection,
    position: Duration,
    position_synced_at: Instant,
    duration: Option<Duration>,
    status: PlaybackStatus,
}

impl Default for NowPlaying {
    fn default() -> Self {
        Self {
            track: None,
            text: String::new(),
            text_width: 0.0,
            distance: 0.0,
            direction: MarqueeDirection::default(),
            position: Duration::ZERO,
            position_synced_at: Instant::now(),
            duration: None,
            status: PlaybackStatus::Stopped,
        }
    }
}

impl NowPlaying {
    pub fn new(direction: MarqueeDirection) -> Self {
        Self {
            direction,
            ..Self::default()
        }
    }

    pub fn has_track(&self) -> bool {
        self.track.is_some()
    }

    pub fn set_direction(&mut self, direction: MarqueeDirection) {
        self.direction = direction;
    }

    pub fn set_playback(&mut self, state: PlaybackState) {
        self.position = state.position;
        self.position_synced_at = Instant::now();
        self.duration = state.duration;
        self.status = state.status;

        if self.track != state.track {
            self.text = state.track.as_ref().map(Track::label).unwrap_or_default();
            self.text_width = measure_text(&self.text);
            self.distance = 0.0;
            self.track = state.track;
        }
    }

    pub fn advance(&mut self) {
        if self.track.is_some() {
            self.distance += SCROLL_SPEED * TICK.as_secs_f32();
        }
    }

    fn current_position(&self) -> Duration {
        let position = match self.status {
            PlaybackStatus::Playing => self
                .position
                .saturating_add(self.position_synced_at.elapsed()),
            PlaybackStatus::Paused | PlaybackStatus::Stopped => self.position,
        };

        match self.duration {
            Some(duration) if !duration.is_zero() => position.min(duration),
            _ => position,
        }
    }

    fn progress(&self) -> f32 {
        let Some(duration) = self.duration.filter(|duration| !duration.is_zero()) else {
            return 0.0;
        };

        (self.current_position().as_secs_f32() / duration.as_secs_f32()).clamp(0.0, 1.0)
    }
}

pub fn subscription(_now_playing: &NowPlaying) -> Subscription<Message> {
    Subscription::run(termusic_stream)
}

fn termusic_stream() -> impl Stream<Item = Message> {
    iced::stream::channel(4, |mut out: Sender<Message>| async move {
        let (tx, mut rx) = iced::futures::channel::mpsc::unbounded::<PlaybackState>();

        // zbus blocking chạy trong thread riêng để không chặn runtime của iced.
        std::thread::spawn(move || {
            let mut connection: Option<Connection> = None;
            let mut last: Option<PlaybackState> = None;

            while !tx.is_closed() {
                let state = connection_for(&mut connection)
                    .map(read_playback_state)
                    .unwrap_or_default();

                if last.as_ref() != Some(&state) {
                    last = Some(state.clone());
                    if tx.unbounded_send(state).is_err() {
                        break;
                    }
                }

                std::thread::sleep(POLL_INTERVAL);
            }
        });

        while let Some(state) = rx.next().await {
            if out.send(Message::NowPlaying(state)).await.is_err() {
                break;
            }
        }
    })
}

fn connection_for(slot: &mut Option<Connection>) -> Option<&Connection> {
    if slot.is_none() {
        match Connection::session() {
            Ok(connection) => *slot = Some(connection),
            Err(_) => return None,
        }
    }

    slot.as_ref()
}

fn read_playback_state(connection: &Connection) -> PlaybackState {
    let Ok(proxy) = Proxy::new(
        connection,
        "org.mpris.MediaPlayer2.termusic",
        "/org/mpris/MediaPlayer2",
        "org.mpris.MediaPlayer2.Player",
    ) else {
        return PlaybackState::default();
    };

    let Ok(metadata) = proxy.get_property::<HashMap<String, OwnedValue>>("Metadata") else {
        return PlaybackState::default();
    };

    let title = metadata
        .get("xesam:title")
        .and_then(value_as_string)
        .unwrap_or_default();
    let artist = metadata
        .get("xesam:artist")
        .map(value_as_artists)
        .unwrap_or_default()
        .join(", ");

    if title.is_empty() && artist.is_empty() {
        return PlaybackState::default();
    }

    let duration = metadata
        .get("mpris:length")
        .and_then(value_as_micros)
        .map(Duration::from_micros)
        .filter(|duration| !duration.is_zero());
    let position = proxy
        .get_property::<i64>("Position")
        .ok()
        .and_then(|micros| u64::try_from(micros).ok())
        .map(Duration::from_micros)
        .unwrap_or_default();
    let status = proxy
        .get_property::<String>("PlaybackStatus")
        .map(|status| match status.as_str() {
            "Playing" => PlaybackStatus::Playing,
            "Paused" => PlaybackStatus::Paused,
            _ => PlaybackStatus::Stopped,
        })
        .unwrap_or_default();

    PlaybackState {
        track: Some(Track { title, artist }),
        position,
        duration,
        status,
    }
}

fn value_as_string(value: &OwnedValue) -> Option<String> {
    match &**value {
        Value::Str(s) => Some(s.to_string()),
        _ => None,
    }
}

fn value_as_artists(value: &OwnedValue) -> Vec<String> {
    match &**value {
        Value::Str(s) => vec![s.to_string()],
        Value::Array(values) => values
            .iter()
            .filter_map(|value| match value {
                Value::Str(s) => Some(s.to_string()),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

fn value_as_micros(value: &OwnedValue) -> Option<u64> {
    match &**value {
        Value::I64(v) => u64::try_from(*v).ok(),
        Value::U64(v) => Some(*v),
        Value::I32(v) => u64::try_from(*v).ok(),
        Value::U32(v) => Some(u64::from(*v)),
        _ => None,
    }
}

fn measure_text(content: &str) -> f32 {
    if content.is_empty() {
        return 0.0;
    }

    let paragraph = GraphicsParagraph::with_text(CoreText {
        content,
        bounds: Size::new(100_000.0, f32::INFINITY),
        size: Pixels(TEXT_SIZE),
        line_height: LineHeight::Relative(LINE_HEIGHT),
        font: Font::DEFAULT,
        align_x: Alignment::Left,
        align_y: alignment::Vertical::Top,
        shaping: Shaping::default(),
        wrapping: Wrapping::None,
    });

    paragraph.min_width()
}

pub fn update(now_playing: &mut NowPlaying, message: Message) -> Task<Message> {
    match message {
        Message::NowPlaying(state) => {
            now_playing.set_playback(state);
            Task::none()
        }
        Message::MarqueeTick => {
            now_playing.advance();
            Task::none()
        }
        _ => Task::none(),
    }
}

pub fn view<'a>(now_playing: &'a NowPlaying, colors: Colors) -> iced::Element<'a, Message> {
    let header = row![
        text("NOW PLAYING")
            .size(11)
            .color(colors.on_surface_variant),
        container(text("TERMUSIC").size(10).color(colors.primary)).align_right(Length::Fill),
    ];

    let marquee = canvas(MarqueeCanvas {
        now_playing,
        colors,
    })
    .width(Length::Fill)
    .height(Length::Fixed(MARQUEE_HEIGHT));

    let bar = progress_bar(0.0..=100.0, now_playing.progress() * 100.0)
        .length(Length::Fill)
        .girth(4)
        .style(move |_theme: &Theme| progress_bar::Style {
            background: Background::Color(Color {
                a: 0.15,
                ..colors.on_surface
            }),
            bar: Background::Color(colors.primary),
            border: Border {
                radius: 2.0.into(),
                ..Border::default()
            },
        });

    let total = now_playing
        .duration
        .filter(|duration| !duration.is_zero())
        .map(format_time)
        .unwrap_or_else(|| String::from("--:--"));

    let time_row = row![
        text(format_time(now_playing.current_position()))
            .size(11)
            .color(colors.on_surface),
        container(text(total).size(11).color(colors.on_surface_variant)).align_right(Length::Fill),
    ];

    column![header, marquee, bar, time_row].spacing(4).into()
}

fn format_time(duration: Duration) -> String {
    let total_seconds = duration.as_secs();
    let hours = total_seconds / 3600;
    let minutes = (total_seconds % 3600) / 60;
    let seconds = total_seconds % 60;

    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

struct MarqueeCanvas<'a> {
    now_playing: &'a NowPlaying,
    colors: Colors,
}

impl Program<Message> for MarqueeCanvas<'_> {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());

        if self.now_playing.track.is_none() {
            frame.fill_text(canvas::Text {
                content: PLACEHOLDER.to_string(),
                position: Point::new(0.0, 0.0),
                color: self.colors.on_surface_variant,
                size: Pixels(TEXT_SIZE - 1.0),
                line_height: LineHeight::Relative(LINE_HEIGHT),
                max_width: bounds.width,
                ..canvas::Text::default()
            });

            return vec![frame.into_geometry()];
        }

        let x = marquee_x(
            self.now_playing.distance,
            self.now_playing.text_width,
            bounds.width,
            self.now_playing.direction,
        );

        frame.fill_text(canvas::Text {
            content: self.now_playing.text.clone(),
            position: Point::new(x, 0.0),
            max_width: self.now_playing.text_width + 2.0,
            color: self.colors.on_surface,
            size: Pixels(TEXT_SIZE),
            line_height: LineHeight::Relative(LINE_HEIGHT),
            ..canvas::Text::default()
        });

        vec![frame.into_geometry()]
    }
}

fn marquee_x(distance: f32, text_width: f32, view_width: f32, direction: MarqueeDirection) -> f32 {
    if text_width <= view_width || view_width <= 0.0 {
        return 0.0;
    }

    let cycle = text_width + LOOP_GAP + view_width;
    let d = distance.rem_euclid(cycle);

    match direction {
        MarqueeDirection::RightToLeft => {
            if d < text_width {
                -d
            } else if d < text_width + LOOP_GAP {
                view_width
            } else {
                view_width - (d - text_width - LOOP_GAP)
            }
        }
        MarqueeDirection::LeftToRight => {
            if d < view_width {
                d
            } else if d < view_width + LOOP_GAP {
                -text_width
            } else {
                -text_width + (d - view_width - LOOP_GAP)
            }
        }
    }
}
