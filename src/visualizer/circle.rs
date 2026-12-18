use iced::mouse;
use iced::widget::canvas;
use iced::widget::canvas::{Frame, Geometry, LineCap, Path, Program};
use iced::{Color, Element, Length, Point, Rectangle, Renderer, Theme};

use super::Visualizer;
use crate::app::Message;

pub fn view<'a>(visualizer: &'a Visualizer, color: Color) -> Element<'a, Message> {
    canvas(CircleCanvas { visualizer, color })
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

struct CircleCanvas<'a> {
    visualizer: &'a Visualizer,
    color: Color,
}

impl<'a> Program<Message> for CircleCanvas<'a> {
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
        let bands = &self.visualizer.bands;
        let n = bands.len();
        if n == 0 {
            return vec![frame.into_geometry()];
        }

        let size = bounds.width.min(bounds.height);
        let center = Point::new(bounds.width / 2.0, bounds.height / 2.0);
        let base_radius = size * 0.22;
        let max_len = size * 0.28;

        // Đối xứng hai bên: mỗi dải xuất hiện 2 lần, bass ở trên cùng, treble ở dưới cùng.
        let spokes = n * 2;

        // Độ dày tia theo chu vi vòng trong để các tia sát nhau, không bị thưa.
        let width = (std::f32::consts::TAU * base_radius / spokes as f32 * 0.7).max(2.0);

        // Vòng tròn trung tâm
        frame.stroke(
            &Path::circle(center, base_radius - width),
            canvas::Stroke::default().with_width(1.0).with_color(Color {
                a: 0.25,
                ..self.color
            }),
        );

        for s in 0..spokes {
            let idx = if s < n { s } else { spokes - 1 - s };
            let value = bands[idx].clamp(0.0, 1.0);

            let angle = (s as f32 + 0.5) / spokes as f32 * std::f32::consts::TAU
                - std::f32::consts::FRAC_PI_2;

            // powf làm các dải yếu nổi lên rõ hơn.
            let len = (value.powf(0.6) * max_len).max(width * 0.5);

            let inner = Point::new(
                center.x + angle.cos() * base_radius,
                center.y + angle.sin() * base_radius,
            );
            let outer = Point::new(
                center.x + angle.cos() * (base_radius + len),
                center.y + angle.sin() * (base_radius + len),
            );

            let color = Color {
                a: 0.45 + 0.55 * value,
                ..self.color
            };

            frame.stroke(
                &Path::line(inner, outer),
                canvas::Stroke::default()
                    .with_width(width)
                    .with_color(color)
                    .with_line_cap(LineCap::Round),
            );
        }

        vec![frame.into_geometry()]
    }
}
