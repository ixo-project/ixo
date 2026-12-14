use std::f32::consts::PI;
use std::sync::OnceLock;
use std::time::Instant;

use iced::mouse;
use iced::widget::canvas::{self, Frame, Geometry, Path, Stroke};
use iced::{Color, Element, Length, Point, Rectangle, Renderer, Size, Theme};

static ANIM_EPOCH: OnceLock<Instant> = OnceLock::new();

fn anim_elapsed() -> f32 {
    ANIM_EPOCH.get_or_init(Instant::now).elapsed().as_secs_f32()
}

pub struct LoadingSpinner {
    size: f32,
}

impl LoadingSpinner {
    pub fn view<'a, Message: 'a>(size: f32) -> Element<'a, Message> {
        iced::widget::canvas(Self { size })
            .width(Length::Fixed(size))
            .height(Length::Fixed(size))
            .into()
    }
}

impl<Message> canvas::Program<Message> for LoadingSpinner {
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
        let cx = bounds.width * 0.5;
        let cy = bounds.height * 0.5;
        let r = (self.size * 0.5 - 2.0).max(3.0);
        let angle = (anim_elapsed() * 5.6) % (2.0 * PI);

        // Subtle ember track
        let track = Path::circle(Point::new(cx, cy), r);
        frame.stroke(
            &track,
            Stroke::default()
                .with_width(1.8)
                .with_color(Color::from_rgba(0.976, 0.451, 0.086, 0.22)),
        );

        // Rotating Ember Orange arc
        let arc = Path::new(|b| {
            b.arc(canvas::path::Arc {
                center: Point::new(cx, cy),
                radius: r,
                start_angle: iced::Radians(angle),
                end_angle: iced::Radians(angle + PI * 1.15),
            });
        });
        frame.stroke(
            &arc,
            Stroke::default()
                .with_width(2.0)
                .with_line_cap(canvas::LineCap::Round)
                .with_color(Color::from_rgba(0.984, 0.573, 0.235, 0.96)),
        );

        // Leading bright ember tip
        let tip_a = angle + PI * 1.15;
        let tip = Path::circle(
            Point::new(cx + r * tip_a.cos(), cy + r * tip_a.sin()),
            1.5,
        );
        frame.fill(&tip, Color::from_rgba(1.0, 0.929, 0.835, 1.0));

        vec![frame.into_geometry()]
    }
}

pub struct CometProgressBar;

impl CometProgressBar {
    pub fn view<'a, Message: 'a>() -> Element<'a, Message> {
        iced::widget::canvas(Self)
            .width(Length::Fill)
            .height(Length::Fixed(2.5))
            .into()
    }
}

impl<Message> canvas::Program<Message> for CometProgressBar {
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
        let w = bounds.width.max(1.0);
        let h = bounds.height.max(1.0);

        frame.fill_rectangle(
            Point::ORIGIN,
            Size::new(w, h),
            Color::from_rgba(0.976, 0.451, 0.086, 0.14),
        );

        let cycle = (anim_elapsed() * 1.15) % 1.0;
        let seg_w = (w * 0.30).max(120.0);
        let x = -seg_w + cycle * (w + seg_w);

        frame.fill_rectangle(
            Point::new(x, 0.0),
            Size::new(seg_w, h),
            Color::from_rgba(0.976, 0.451, 0.086, 0.92),
        );
        frame.fill_rectangle(
            Point::new(x + seg_w * 0.78, 0.0),
            Size::new(seg_w * 0.22, h),
            Color::from_rgba(1.0, 0.88, 0.70, 0.98),
        );

        vec![frame.into_geometry()]
    }
}

#[derive(Debug, Clone, Copy)]
pub enum ArrowDir {
    Up,
    Left,
}

pub struct PopoverArrow {
    dir: ArrowDir,
    fill: Color,
    border: Color,
}

impl PopoverArrow {
    pub fn up<'a, Message: 'a>(fill: Color, border: Color) -> Element<'a, Message> {
        iced::widget::canvas(Self {
            dir: ArrowDir::Up,
            fill,
            border,
        })
        .width(Length::Fixed(16.0))
        .height(Length::Fixed(8.0))
        .into()
    }

    pub fn left<'a, Message: 'a>(fill: Color, border: Color) -> Element<'a, Message> {
        iced::widget::canvas(Self {
            dir: ArrowDir::Left,
            fill,
            border,
        })
        .width(Length::Fixed(8.0))
        .height(Length::Fixed(16.0))
        .into()
    }
}

impl<Message> canvas::Program<Message> for PopoverArrow {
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
        let w = bounds.width;
        let h = bounds.height;
        match self.dir {
            ArrowDir::Up => {
                let tri = Path::new(|b| {
                    b.move_to(Point::new(0.0, h));
                    b.line_to(Point::new(w * 0.5, 0.5));
                    b.line_to(Point::new(w, h));
                    b.close();
                });
                frame.fill(&tri, self.fill);
                let edges = Path::new(|b| {
                    b.move_to(Point::new(0.5, h));
                    b.line_to(Point::new(w * 0.5, 0.8));
                    b.line_to(Point::new(w - 0.5, h));
                });
                frame.stroke(&edges, Stroke::default().with_width(1.1).with_color(self.border));
            }
            ArrowDir::Left => {
                let tri = Path::new(|b| {
                    b.move_to(Point::new(w, 0.0));
                    b.line_to(Point::new(0.5, h * 0.5));
                    b.line_to(Point::new(w, h));
                    b.close();
                });
                frame.fill(&tri, self.fill);
                let edges = Path::new(|b| {
                    b.move_to(Point::new(w, 0.5));
                    b.line_to(Point::new(0.8, h * 0.5));
                    b.line_to(Point::new(w, h - 0.5));
                });
                frame.stroke(&edges, Stroke::default().with_width(1.1).with_color(self.border));
            }
        }
        vec![frame.into_geometry()]
    }
}

#[derive(Debug, Clone, Copy)]
pub enum DownloadIconAnim {
    DropIn(f32),
    InProgress(Option<f32>),
    Completed(f32),
}

pub struct DownloadRingCanvas {
    anim: DownloadIconAnim,
}

impl DownloadRingCanvas {
    pub fn view<'a, Message: 'a>(anim: DownloadIconAnim) -> Element<'a, Message> {
        iced::widget::canvas(Self { anim })
            .width(Length::Fixed(22.0))
            .height(Length::Fixed(22.0))
            .into()
    }
}

impl<Message> canvas::Program<Message> for DownloadRingCanvas {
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
        let cx = bounds.width * 0.5;
        let cy = bounds.height * 0.5;
        let r = 8.5_f32;
        let ember = Color::from_rgb8(0xfb, 0x92, 0x3c);
        let ember_track = Color::from_rgba(0.984, 0.573, 0.235, 0.24);

        match self.anim {
            DownloadIconAnim::DropIn(t) => {
                let t = t.clamp(0.0, 1.0);
                let ease = 1.0 - (1.0 - t).powi(3);
                let ring_r = r * (0.55 + 0.45 * ease);
                frame.stroke(
                    &Path::circle(Point::new(cx, cy), ring_r),
                    Stroke::default()
                        .with_width(1.8)
                        .with_color(Color::from_rgba(0.984, 0.573, 0.235, 0.3 + 0.7 * ease)),
                );
                let drop_y = 2.0 + (cy - 2.0) * ease;
                frame.fill(
                    &Path::circle(Point::new(cx, drop_y), 3.2 - 1.0 * ease),
                    ember,
                );
            }
            DownloadIconAnim::InProgress(frac_opt) => {
                frame.stroke(
                    &Path::circle(Point::new(cx, cy), r),
                    Stroke::default().with_width(2.0).with_color(ember_track),
                );
                let start = -PI * 0.5;
                let (arc_start, arc_end) = match frac_opt {
                    Some(frac) => {
                        let sweep = (frac.clamp(0.02, 1.0)) * 2.0 * PI;
                        (start, start + sweep)
                    }
                    None => {
                        let a = (anim_elapsed() * 4.5) % (2.0 * PI);
                        (a, a + PI * 1.1)
                    }
                };
                let arc = Path::new(|b| {
                    b.arc(canvas::path::Arc {
                        center: Point::new(cx, cy),
                        radius: r,
                        start_angle: iced::Radians(arc_start),
                        end_angle: iced::Radians(arc_end),
                    });
                });
                frame.stroke(
                    &arc,
                    Stroke::default()
                        .with_width(2.2)
                        .with_line_cap(canvas::LineCap::Round)
                        .with_color(ember),
                );
                let arrow = Path::new(|b| {
                    b.move_to(Point::new(cx, cy - 3.6));
                    b.line_to(Point::new(cx, cy + 3.4));
                    b.move_to(Point::new(cx - 2.9, cy + 0.6));
                    b.line_to(Point::new(cx, cy + 3.6));
                    b.line_to(Point::new(cx + 2.9, cy + 0.6));
                });
                frame.stroke(
                    &arrow,
                    Stroke::default()
                        .with_width(1.7)
                        .with_line_cap(canvas::LineCap::Round)
                        .with_line_join(canvas::LineJoin::Round)
                        .with_color(ember),
                );
            }
            DownloadIconAnim::Completed(age) => {
                let draw_t = (age / 0.35).clamp(0.0, 1.0);
                let fade = if age > 2.4 {
                    (1.0 - (age - 2.4) / 0.8).clamp(0.0, 1.0)
                } else {
                    1.0
                };
                let green = Color::from_rgba(0.133, 0.773, 0.369, fade);
                frame.stroke(
                    &Path::circle(Point::new(cx, cy), r),
                    Stroke::default()
                        .with_width(1.9)
                        .with_color(Color::from_rgba(0.133, 0.773, 0.369, 0.35 * fade)),
                );
                let p0 = Point::new(cx - 3.6, cy + 0.2);
                let p1 = Point::new(cx - 1.0, cy + 2.8);
                let p2 = Point::new(cx + 4.0, cy - 2.8);
                let check = Path::new(|b| {
                    b.move_to(p0);
                    if draw_t < 0.45 {
                        let k = draw_t / 0.45;
                        b.line_to(Point::new(p0.x + (p1.x - p0.x) * k, p0.y + (p1.y - p0.y) * k));
                    } else {
                        let k = ((draw_t - 0.45) / 0.55).clamp(0.0, 1.0);
                        b.line_to(p1);
                        b.line_to(Point::new(p1.x + (p2.x - p1.x) * k, p1.y + (p2.y - p1.y) * k));
                    }
                });
                frame.stroke(
                    &check,
                    Stroke::default()
                        .with_width(2.0)
                        .with_line_cap(canvas::LineCap::Round)
                        .with_line_join(canvas::LineJoin::Round)
                        .with_color(green),
                );
            }
        }

        vec![frame.into_geometry()]
    }
}
