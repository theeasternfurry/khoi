use iced::mouse;
use iced::widget::canvas;
use iced::widget::canvas::{Frame, Geometry, Program};
use iced::{Color, Element, Length, Point, Rectangle, Renderer, Theme};

use super::Visualizer;
use crate::app::Message;

pub fn view<'a>(visualizer: &'a Visualizer, color: Color) -> Element<'a, Message> {
    canvas(BarsCanvas { visualizer, color })
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

struct BarsCanvas<'a> {
    visualizer: &'a Visualizer,
    color: Color,
}

impl<'a> Program<Message> for BarsCanvas<'a> {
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

        let gap = 2.0;
        let bar_width = (bounds.width - gap * (n as f32 - 1.0)) / n as f32;
        let max_height = bounds.height;

        for (i, &value) in bands.iter().enumerate() {
            let value = value.clamp(0.0, 1.0);
            let h = (value * max_height).max(1.0);
            let x = i as f32 * (bar_width + gap);
            let y = max_height - h;

            // Cùng màu nhấn của theme, thanh càng cao càng đậm.
            let color = Color {
                a: 0.45 + 0.55 * value,
                ..self.color
            };

            frame.fill_rectangle(Point::new(x, y), iced::Size::new(bar_width, h), color);
        }

        vec![frame.into_geometry()]
    }
}
