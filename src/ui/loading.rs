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

// ---------------------------------------------------------------------------------------
// Download "flight": when a download starts, the file's icon pops up in the middle of the
// page, arcs over to the toolbar's download button with a small bounce, and lands there as
// the circular progress ring, so it's obvious the file is downloading.

/// Seconds from start until the icon lands on the download button.
pub const DL_FLIGHT_LAND: f32 = 1.0;
/// Seconds until the flight overlay is gone.
pub const DL_FLIGHT_TOTAL: f32 = 1.16;

thread_local! {
    static DL_BUTTON_BOUNDS: std::cell::Cell<Option<Rectangle>> = const { std::cell::Cell::new(None) };
}

/// Where the toolbar's download button was last drawn, in window coordinates.
pub fn dl_button_bounds() -> Option<Rectangle> {
    DL_BUTTON_BOUNDS.with(|b| b.get())
}

/// Draws nothing; remembers where the download button sits so the flight knows where to land.
pub struct DownloadButtonProbe;

impl DownloadButtonProbe {
    pub fn view<'a, Message: 'a>() -> Element<'a, Message> {
        iced::widget::canvas(Self)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }
}

impl<Message> canvas::Program<Message> for DownloadButtonProbe {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        _renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        DL_BUTTON_BOUNDS.with(|b| b.set(Some(bounds)));
        Vec::new()
    }
}

/// Short, upper-case file type for the flying icon ("PDF", "ZIP"); empty when unknown.
pub fn file_kind_label(filename: &str) -> String {
    let name = filename.rsplit(['/', '\\']).next().unwrap_or(filename);
    // Ixo's placeholder until the real name is known.
    if name == "download.bin" {
        return String::new();
    }
    match name.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() && !ext.is_empty() && ext.len() <= 5 => ext
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .take(4)
            .collect::<String>()
            .to_ascii_uppercase(),
        _ => String::new(),
    }
}

pub struct DownloadFlightCanvas {
    /// Seconds since the download started.
    pub t: f32,
    pub label: String,
    /// Offset of the page's centre from the window's centre (sidebar).
    pub origin_dx: f32,
    pub accent: Color,
    pub surface: Color,
}

impl DownloadFlightCanvas {
    pub fn view<'a, Message: 'a>(self) -> Element<'a, Message> {
        iced::widget::canvas(self)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }
}

fn ease_in_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
    }
}

/// Damped spring from 0 to 1 with a little overshoot.
fn spring01(t: f32) -> f32 {
    if t <= 0.0 {
        return 0.0;
    }
    1.0 - (-7.5 * t).exp() * (11.0 * t).cos()
}

impl<Message> canvas::Program<Message> for DownloadFlightCanvas {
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
        let t = self.t;
        if !(0.0..DL_FLIGHT_TOTAL).contains(&t) {
            return Vec::new();
        }
        let origin = Point::new(bounds.width * 0.5 + self.origin_dx, bounds.height * 0.5);
        let target = match dl_button_bounds() {
            Some(b) => Point::new(b.x + b.width * 0.5 - bounds.x, b.y + b.height * 0.5 - bounds.y),
            None => Point::new(bounds.width - 120.0, 18.0),
        };

        // Phases: pop in (0-0.28), float (0.28-0.42), arc to the button (0.42-1.0), land.
        const POP: f32 = 0.28;
        const LIFT: f32 = 0.42;
        let (pos, scale, alpha, tilt) = if t < LIFT {
            let s = spring01(t / POP * 0.55);
            let float = if t > POP { -4.0 * ((t - POP) / (LIFT - POP)).sin() } else { 0.0 };
            (
                Point::new(origin.x, origin.y + float),
                s.max(0.0),
                (t / 0.12).clamp(0.0, 1.0),
                0.0,
            )
        } else if t < DL_FLIGHT_LAND {
            let k = ease_in_out_cubic((t - LIFT) / (DL_FLIGHT_LAND - LIFT));
            // Quadratic Bezier with its control point above the straight line, so the icon
            // arcs up and drops onto the button.
            let ctrl = Point::new(
                origin.x + (target.x - origin.x) * 0.55,
                origin.y.min(target.y) - (origin.y - target.y).abs() * 0.35 - 60.0,
            );
            let u = 1.0 - k;
            let x = u * u * origin.x + 2.0 * u * k * ctrl.x + k * k * target.x;
            let y = u * u * origin.y + 2.0 * u * k * ctrl.y + k * k * target.y;
            (Point::new(x, y), 1.0 - 0.76 * k, 1.0, 0.35 * (k * PI).sin())
        } else {
            // Landed: a small squash-bounce while the icon hands over to the progress ring.
            let k = ((t - DL_FLIGHT_LAND) / (DL_FLIGHT_TOTAL - DL_FLIGHT_LAND)).clamp(0.0, 1.0);
            let bounce = (k * PI).sin() * 0.12;
            (target, 0.24 + bounce, 1.0 - k, 0.0)
        };
        if alpha <= 0.01 || scale <= 0.01 {
            return Vec::new();
        }

        let w = 54.0 * scale;
        let h = 68.0 * scale;
        let fold = 15.0 * scale;
        let r = 6.0 * scale;
        let with_alpha = |c: Color, a: f32| Color { a: c.a * a * alpha, ..c };

        frame.translate(iced::Vector::new(pos.x, pos.y));
        frame.rotate(tilt);
        let x0 = -w * 0.5;
        let y0 = -h * 0.5;

        // Soft glow behind the icon.
        frame.fill(
            &Path::circle(Point::ORIGIN, w * 0.95),
            with_alpha(self.accent, 0.10),
        );
        // Page with a folded top-right corner.
        let page = Path::new(|b| {
            b.move_to(Point::new(x0 + r, y0));
            b.line_to(Point::new(x0 + w - fold, y0));
            b.line_to(Point::new(x0 + w, y0 + fold));
            b.line_to(Point::new(x0 + w, y0 + h - r));
            b.quadratic_curve_to(Point::new(x0 + w, y0 + h), Point::new(x0 + w - r, y0 + h));
            b.line_to(Point::new(x0 + r, y0 + h));
            b.quadratic_curve_to(Point::new(x0, y0 + h), Point::new(x0, y0 + h - r));
            b.line_to(Point::new(x0, y0 + r));
            b.quadratic_curve_to(Point::new(x0, y0), Point::new(x0 + r, y0));
            b.close();
        });
        frame.fill(&page, with_alpha(self.surface, 0.96));
        frame.stroke(
            &page,
            Stroke::default()
                .with_width((1.6 * scale).max(1.0))
                .with_color(with_alpha(self.accent, 1.0)),
        );
        let corner = Path::new(|b| {
            b.move_to(Point::new(x0 + w - fold, y0));
            b.line_to(Point::new(x0 + w - fold, y0 + fold));
            b.line_to(Point::new(x0 + w, y0 + fold));
            b.close();
        });
        frame.fill(&corner, with_alpha(self.accent, 0.55));

        // Down arrow in the middle of the page.
        let ax = 0.0;
        let ay = y0 + h * 0.40;
        let arrow = Path::new(|b| {
            b.move_to(Point::new(ax, ay - 9.0 * scale));
            b.line_to(Point::new(ax, ay + 7.0 * scale));
            b.move_to(Point::new(ax - 6.0 * scale, ay + 1.5 * scale));
            b.line_to(Point::new(ax, ay + 7.5 * scale));
            b.line_to(Point::new(ax + 6.0 * scale, ay + 1.5 * scale));
        });
        frame.stroke(
            &arrow,
            Stroke::default()
                .with_width((2.2 * scale).max(1.0))
                .with_line_cap(canvas::LineCap::Round)
                .with_line_join(canvas::LineJoin::Round)
                .with_color(with_alpha(self.accent, 1.0)),
        );

        // File type label ("PDF") along the bottom of the page.
        if !self.label.is_empty() && scale > 0.5 {
            frame.fill_text(canvas::Text {
                content: self.label.clone(),
                position: Point::new(0.0, y0 + h * 0.80),
                color: with_alpha(self.accent, 1.0),
                size: iced::Pixels(10.5 * scale),
                font: iced::Font {
                    weight: iced::font::Weight::Bold,
                    ..iced::Font::DEFAULT
                },
                align_x: iced::widget::text::Alignment::Center,
                align_y: iced::alignment::Vertical::Center,
                ..canvas::Text::default()
            });
        }

        vec![frame.into_geometry()]
    }
}

#[cfg(test)]
mod flight_tests {
    use super::file_kind_label;

    #[test]
    fn file_kind_labels() {
        assert_eq!(file_kind_label("report.pdf"), "PDF");
        assert_eq!(file_kind_label("/home/a/setup.tar.gz"), "GZ");
        assert_eq!(file_kind_label("C:\\Users\\a\\Ixo-Setup.exe"), "EXE");
        assert_eq!(file_kind_label("noext"), "");
        assert_eq!(file_kind_label("download.bin"), "");
        assert_eq!(file_kind_label(".bashrc"), "");
        assert_eq!(file_kind_label("weird.verylongext"), "");
    }
}
