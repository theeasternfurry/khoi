use std::time::Duration;

use iced::widget::{Container, column, container, progress_bar, row, text};
use iced::{Background, Border, Color, Element, Length, Subscription, Task, Theme};
use iced_exwlshell::to_layer_message;

use crate::model::Model;
use crate::now_playing::PlaybackState;
use crate::theme::Colors;

#[to_layer_message]
#[derive(Debug, Clone)]
pub enum Message {
    Tick,
    Bands([f32; crate::visualizer::BANDS]),
    ToggleVisualizerMode,
    NowPlaying(PlaybackState),
    MarqueeTick,
}

pub fn namespace() -> String {
    String::from("Khoi")
}

pub fn subscription(model: &Model) -> Subscription<Message> {
    let mut subscriptions = vec![
        iced::time::every(Duration::from_secs(1)).map(|_| Message::Tick),
        crate::visualizer::subscription(&model.visualizer),
        crate::now_playing::subscription(&model.now_playing),
    ];

    if model.now_playing.has_track() {
        subscriptions
            .push(iced::time::every(crate::now_playing::TICK).map(|_| Message::MarqueeTick));
    }

    Subscription::batch(subscriptions)
}

pub fn update(model: &mut Model, message: Message) -> Task<Message> {
    match message {
        Message::Tick => {
            model.refresh();
            Task::none()
        }
        Message::Bands(_) | Message::ToggleVisualizerMode => {
            crate::visualizer::update(&mut model.visualizer, message)
        }
        Message::NowPlaying(_) | Message::MarqueeTick => {
            crate::now_playing::update(&mut model.now_playing, message)
        }
        _ => Task::none(),
    }
}

/// Khung bo góc dùng chung cho các ô thông số và visualizer.
fn card<'a>(colors: Colors, content: impl Into<Element<'a, Message>>) -> Container<'a, Message> {
    container(content)
        .padding(10)
        .width(Length::Fill)
        .style(move |_theme: &Theme| container::Style {
            background: Some(Background::Color(Color {
                a: 0.85,
                ..colors.surface_container
            })),
            border: Border {
                color: colors.outline_variant,
                width: 1.0,
                radius: 12.0.into(),
            },
            ..container::Style::default()
        })
}

/// Đổi màu thanh theo mức sử dụng.
fn level_color(colors: &Colors, percent: f32) -> Color {
    if percent >= 90.0 {
        colors.error
    } else if percent >= 70.0 {
        colors.tertiary
    } else {
        colors.primary
    }
}

fn meter<'a>(
    colors: Colors,
    title: &'static str,
    percent: f32,
    detail: String,
) -> Element<'a, Message> {
    let percent = percent.clamp(0.0, 100.0);
    let accent = level_color(&colors, percent);

    let header = row![
        text(title).size(11).color(colors.on_surface_variant),
        container(
            text(format!("{percent:.0}%"))
                .size(15)
                .color(colors.on_surface)
        )
        .align_right(Length::Fill),
    ];

    let bar = progress_bar(0.0..=100.0, percent)
        .length(Length::Fill)
        .girth(6)
        .style(move |_theme: &Theme| progress_bar::Style {
            background: Background::Color(Color {
                a: 0.15,
                ..colors.on_surface
            }),
            bar: Background::Color(accent),
            border: Border {
                radius: 3.0.into(),
                ..Border::default()
            },
        });

    let footer = text(detail).size(11).color(colors.on_surface_variant);

    card(colors, column![header, bar, footer].spacing(6)).into()
}

pub fn view(model: &Model) -> Element<'_, Message> {
    let colors = model.colors;
    let memory = model.memory();
    let swap = model.swap();

    let cpu = meter(
        colors,
        "CPU",
        model.cpu_percent(),
        format!("{} cores", model.cpu_count()),
    );

    let ram = meter(
        colors,
        "RAM",
        memory.percent() as f32,
        format!("{:.1} / {:.1} GiB", memory.used_gib, memory.total_gib),
    );

    let storage = match model.disk() {
        Some(disk) => meter(
            colors,
            "STORAGE",
            disk.percent() as f32,
            format!("{:.1} / {:.1} GiB", disk.used_gib, disk.total_gib),
        ),
        None => meter(colors, "STORAGE", 0.0, String::from("unavailable")),
    };

    let swap = meter(
        colors,
        "SWAP",
        swap.percent() as f32,
        format!("{:.1} / {:.1} GiB", swap.used_gib, swap.total_gib),
    );

    column![
        row![cpu, ram].spacing(10),
        row![storage, swap].spacing(10),
        card(colors, crate::now_playing::view(&model.now_playing, colors)),
        card(
            colors,
            crate::visualizer::view(&model.visualizer, colors.primary)
        )
        .height(Length::Fill)
        .padding(8),
    ]
    .spacing(10)
    .padding(16)
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

pub fn style(model: &Model, _theme: &Theme) -> iced::theme::Style {
    iced::theme::Style {
        background_color: Color::TRANSPARENT,
        text_color: model.colors.on_surface,
    }
}
