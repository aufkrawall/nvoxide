//! The icons of the user interface.
//!
//! Each icon is a few shapes on a grid of 24 units with the origin in the middle. It is drawn
//! into a texture in exactly the size it has on the screen, with lines that are a whole number
//! of pixels wide and lie on the pixels. Scaling a finished picture or drawing thin lines at
//! any position looks blurred and uneven at these sizes.

use std::{collections::HashMap, f32::consts::PI};

use eframe::egui::{
    self, Color32, ColorImage, Id, Painter, Pos2, Rect, TextureHandle, TextureOptions, Vec2, vec2,
};

const GRID: f32 = 24.0;
/// Width of a line in units of the grid.
const LINE: f32 = 1.75;

enum Shape {
    Segment(Vec2, Vec2),
    Arc {
        center: Vec2,
        radius: f32,
        /// Middle and half of the angle.
        middle: f32,
        half: f32,
    },
    /// Closed, with corners rounded to the outside.
    Area {
        points: Vec<Vec2>,
        rounding: f32,
    },
    /// Removes a disc from everything before it.
    Hole(Vec2, f32),
}

/// Collects the shapes of one icon, in pixels.
struct Pen {
    unit: f32,
    half_line: f32,
    shapes: Vec<Shape>,
}

impl Pen {
    fn new((pixels, line): (usize, usize)) -> Self {
        let unit = pixels as f32 / GRID;
        Self {
            unit,
            half_line: line as f32 / 2.0,
            shapes: Vec::new(),
        }
    }

    /// The middle of the icon is where a line fits the pixels, so whole distances from there
    /// fit as well, and symmetric points stay symmetric.
    fn on_pixels(&self, (x, y): (f32, f32)) -> Vec2 {
        (vec2(x, y) * self.unit).round()
    }

    fn line(&mut self, points: &[(f32, f32)]) {
        self.rounded_line(points, 0.0);
    }

    /// A line whose inner corners have the given radius.
    fn rounded_line(&mut self, points: &[(f32, f32)], radius: f32) {
        let corners: Vec<Vec2> = points.iter().map(|point| self.on_pixels(*point)).collect();
        let radius = radius * self.unit;
        let mut path = Vec::new();
        for (index, corner) in corners.iter().enumerate() {
            let closed = corners.first() == corners.last();
            let last = corners.len() - 1;
            let neighbors = match index {
                0 if closed => Some((corners[last - 1], corners[1])),
                0 => None,
                _ if index < last => Some((corners[index - 1], corners[index + 1])),
                _ if closed => {
                    path.push(path[0]);
                    continue;
                }
                _ => None,
            };
            match neighbors {
                Some((before, after)) if radius > 0.0 => {
                    let start = *corner + (before - *corner).normalized() * radius;
                    let end = *corner + (after - *corner).normalized() * radius;
                    path.extend((0..=8).map(|step| {
                        let t = step as f32 / 8.0;
                        let (a, b) = (start + (*corner - start) * t, *corner + (end - *corner) * t);
                        a + (b - a) * t
                    }));
                }
                _ => path.push(*corner),
            }
        }
        let segments = path.windows(2).map(|pair| Shape::Segment(pair[0], pair[1]));
        self.shapes.extend(segments);
    }

    /// Angles in degrees, clockwise from the right.
    fn arc(&mut self, center: (f32, f32), radius: f32, from: f32, to: f32) {
        self.shapes.push(Shape::Arc {
            center: vec2(center.0, center.1) * self.unit,
            radius: radius * self.unit,
            middle: ((from + to) / 2.0).to_radians(),
            half: ((to - from) / 2.0).to_radians(),
        });
    }

    fn ring(&mut self, center: (f32, f32), radius: f32) {
        self.arc(center, (radius * self.unit).round() / self.unit, 0.0, 360.0);
    }

    fn area(&mut self, points: impl IntoIterator<Item = (f32, f32)>, rounding: f32) {
        let points = points.into_iter().map(|(x, y)| vec2(x, y) * self.unit);
        self.shapes.push(Shape::Area {
            points: points.collect(),
            rounding: rounding * self.unit,
        });
    }

    fn disc(&mut self, center: (f32, f32), radius: f32) {
        self.area([center], radius);
    }

    fn hole(&mut self, radius: f32) {
        self.shapes
            .push(Shape::Hole(Vec2::ZERO, radius * self.unit));
    }

    /// Distance to the edge of the icon in pixels, negative inside.
    fn distance(&self, point: Vec2) -> f32 {
        let mut result = f32::INFINITY;
        for shape in &self.shapes {
            result = match shape {
                Shape::Segment(a, b) => {
                    result.min(distance_to_segment(point, *a, *b) - self.half_line)
                }
                Shape::Arc {
                    center,
                    radius,
                    middle,
                    half,
                } => {
                    let offset = point - *center;
                    let turned = offset.angle() - middle;
                    let angle = (turned + PI).rem_euclid(2.0 * PI) - PI;
                    let distance = if angle.abs() <= *half {
                        (offset.length() - radius).abs()
                    } else {
                        let end = middle + half.copysign(angle);
                        (offset - Vec2::angled(end) * *radius).length()
                    };
                    result.min(distance - self.half_line)
                }
                Shape::Area { points, rounding } => {
                    result.min(distance_to_area(point, points) - rounding)
                }
                Shape::Hole(center, radius) => result.max(radius - (point - *center).length()),
            };
        }
        result
    }

    fn picture(&self, pixels: usize) -> ColorImage {
        let middle = pixels as f32 / 2.0 - 0.5;
        picture(pixels, |x, y| {
            let point = vec2(x as f32 - middle, y as f32 - middle);
            let coverage = (0.5 - self.distance(point)).clamp(0.0, 1.0);
            (coverage * 255.0).round() as u8
        })
    }
}

/// A white square picture with the given opacity.
fn picture(pixels: usize, alpha: impl Fn(usize, usize) -> u8) -> ColorImage {
    let alpha = (0..pixels * pixels).map(|index| alpha(index % pixels, index / pixels));
    let colors = alpha.map(Color32::from_white_alpha).collect();
    ColorImage::new([pixels, pixels], colors)
}

fn distance_to_segment(point: Vec2, a: Vec2, b: Vec2) -> f32 {
    let along = b - a;
    let position = (point - a).dot(along) / along.length_sq().max(f32::EPSILON);
    (point - a - along * position.clamp(0.0, 1.0)).length()
}

fn distance_to_area(point: Vec2, points: &[Vec2]) -> f32 {
    let mut distance = f32::INFINITY;
    let mut inside = false;
    let mut before = points[points.len() - 1];
    for &corner in points {
        distance = distance.min(distance_to_segment(point, before, corner));
        if (corner.y > point.y) != (before.y > point.y) {
            let share = (point.y - corner.y) / (before.y - corner.y);
            inside ^= point.x < corner.x + share * (before.x - corner.x);
        }
        before = corner;
    }
    if inside { -distance } else { distance }
}

/// The size of an icon and of its lines in pixels. Both are even or both odd, so a line in the
/// middle of the icon covers whole pixels.
fn size_in_pixels(size: f32, pixels_per_point: f32) -> (usize, usize) {
    let pixels = ((size * pixels_per_point).round() as usize).max(4);
    let line = ((pixels as f32 / GRID * LINE).round() as usize).max(1);
    (pixels - (pixels - line) % 2, line)
}

type Pictures = HashMap<(&'static str, usize), TextureHandle>;

/// Paints a picture without scaling it. It is made at the first use of this size.
fn paint(
    painter: &Painter,
    rect: Rect,
    color: Color32,
    name: &'static str,
    pixels: usize,
    make: impl FnOnce() -> ColorImage,
) {
    let ctx = painter.ctx();
    let id = Id::unique("icon-pictures");
    let known = ctx.data(|data| {
        let pictures = data.get_temp::<Pictures>(id)?;
        pictures.get(&(name, pixels)).map(TextureHandle::id)
    });
    let texture = known.unwrap_or_else(|| {
        let picture = ctx.load_texture(name, make(), TextureOptions::NEAREST);
        let texture = picture.id();
        ctx.data_mut(|data| {
            let pictures = data.get_temp_mut_or_default::<Pictures>(id);
            pictures.insert((name, pixels), picture);
        });
        texture
    });
    let scale = ctx.pixels_per_point();
    let size = Vec2::splat(pixels as f32);
    let corner = (rect.center().to_vec2() * scale - size / 2.0).round();
    let target = Rect::from_min_size((corner / scale).to_pos2(), size / scale);
    let whole = Rect::from_min_max(Pos2::ZERO, egui::pos2(1.0, 1.0));
    painter.image(texture, target, whole, color);
}

fn draw(painter: &Painter, rect: Rect, color: Color32, name: &'static str, icon: fn(&mut Pen)) {
    let size = rect.width().min(rect.height());
    let sizes = size_in_pixels(size, painter.ctx().pixels_per_point());
    let pixels = sizes.0;
    paint(painter, rect, color, name, pixels, || {
        let mut pen = Pen::new(sizes);
        icon(&mut pen);
        pen.picture(pixels)
    });
}

/// Points on an ellipse; angles in degrees, clockwise from the right.
fn ellipse(center: (f32, f32), radii: (f32, f32), from: f32, to: f32) -> Vec<(f32, f32)> {
    const STEPS: usize = 40;
    (0..=STEPS)
        .map(|step| {
            let angle = (from + (to - from) * step as f32 / STEPS as f32).to_radians();
            (
                center.0 + radii.0 * angle.cos(),
                center.1 + radii.1 * angle.sin(),
            )
        })
        .collect()
}

/// Points at alternating distances from the middle, clockwise from the top.
fn spikes(points: &[(f32, f32)], count: usize) -> Vec<(f32, f32)> {
    let step = 360.0 / count as f32;
    (0..count)
        .flat_map(|index| {
            points.iter().map(move |(angle, radius)| {
                let angle = (index as f32 * step + angle - 90.0).to_radians();
                (radius * angle.cos(), radius * angle.sin())
            })
        })
        .collect()
}

macro_rules! icons {
    ($($(#[$note:meta])* $name:ident: $shapes:expr;)*) => {
        $($(#[$note])*
        pub fn $name(painter: &Painter, rect: Rect, color: Color32) {
            draw(painter, rect, color, stringify!($name), $shapes);
        })*

        #[cfg(test)]
        const ALL: &[(&str, fn(&mut Pen))] = &[$((stringify!($name), $shapes)),*];
    };
}

icons! {
    eye: |pen| {
        // Two arcs through the corners of the eye.
        pen.arc((0.0, 4.4), 10.9, -156.0, -24.0);
        pen.arc((0.0, -4.4), 10.9, 24.0, 156.0);
        pen.ring((0.0, 0.0), 3.0);
    };
    /// Back to the original state: an arrow around a dot, counterclockwise.
    restore_defaults: |pen| {
        pen.arc((0.0, 0.0), 9.0, -152.0, 150.0);
        pen.line(&[(-9.0, -10.0), (-9.0, -4.0), (-3.0, -4.0)]);
        pen.disc((0.0, 0.0), 2.5);
    };
    /// A program window with a plus sign.
    add_application: |pen| {
        pen.rounded_line(&[(10.0, -2.0), (10.0, -9.0), (-10.0, -9.0), (-10.0, 8.0), (-1.0, 8.0)], 2.5);
        pen.line(&[(-10.0, -4.0), (10.0, -4.0)]);
        pen.line(&[(2.0, 6.0), (10.0, 6.0)]);
        pen.line(&[(6.0, 2.0), (6.0, 10.0)]);
    };
    plus_box: |pen| {
        let edge = 8.5;
        let corners = [(-edge, -edge), (edge, -edge), (edge, edge), (-edge, edge), (-edge, -edge)];
        pen.rounded_line(&corners, 2.5);
        pen.line(&[(-4.0, 0.0), (4.0, 0.0)]);
        pen.line(&[(0.0, -4.0), (0.0, 4.0)]);
    };
    trash: |pen| {
        pen.line(&[(-9.0, -6.0), (9.0, -6.0)]);
        pen.rounded_line(&[(-4.0, -6.0), (-4.0, -10.0), (4.0, -10.0), (4.0, -6.0)], 1.5);
        pen.rounded_line(&[(-7.0, -6.0), (-7.0, 10.0), (7.0, 10.0), (7.0, -6.0)], 2.5);
        pen.line(&[(-2.5, -1.0), (-2.5, 5.0)]);
        pen.line(&[(2.5, -1.0), (2.5, 5.0)]);
    };
    copy: |pen| {
        let corners = [(-3.0, -3.0), (10.0, -3.0), (10.0, 10.0), (-3.0, 10.0), (-3.0, -3.0)];
        pen.rounded_line(&corners, 2.5);
        let behind = [(-7.0, 3.0), (-10.0, 3.0), (-10.0, -10.0), (3.0, -10.0), (3.0, -7.0)];
        pen.rounded_line(&behind, 2.5);
    };
    /// Bits that are on and off.
    bits: |pen| {
        for (index, x) in [-7.5, 0.0, 7.5].into_iter().enumerate() {
            for (row, y) in [-5.0, 5.0].into_iter().enumerate() {
                if (index + row) % 2 == 0 {
                    pen.line(&[(x, y - 3.5), (x, y + 3.5)]);
                } else {
                    let (a, b) = (2.25, 3.5);
                    let corners = [(x - a, y - b), (x + a, y - b), (x + a, y + b), (x - a, y + b), (x - a, y - b)];
                    pen.rounded_line(&corners, 1.5);
                }
            }
        }
    };
    export: |pen| {
        pen.rounded_line(&[(-9.0, 4.0), (-9.0, 10.0), (9.0, 10.0), (9.0, 4.0)], 2.5);
        pen.line(&[(0.0, 4.0), (0.0, -10.0)]);
        pen.line(&[(-5.0, -5.0), (0.0, -10.0), (5.0, -5.0)]);
    };
    import: |pen| {
        pen.rounded_line(&[(-9.0, 4.0), (-9.0, 10.0), (9.0, 10.0), (9.0, 4.0)], 2.5);
        pen.line(&[(0.0, 4.0), (0.0, -10.0)]);
        pen.line(&[(-5.0, -1.0), (0.0, 4.0), (5.0, -1.0)]);
    };
    refresh: |pen| {
        for (side, turn) in [(1.0, 0.0), (-1.0, 180.0)] {
            pen.arc((0.0, 0.0), 9.0, turn - 175.0, turn - 28.0);
            pen.line(&[(9.0 * side, -10.0 * side), (9.0 * side, -4.0 * side), (3.0 * side, -4.0 * side)]);
        }
    };
    undo: |pen| {
        pen.rounded_line(&[(-9.0, -3.0), (9.0, -3.0), (9.0, 9.0), (-3.0, 9.0)], 6.0);
        pen.line(&[(-4.0, -8.0), (-9.0, -3.0), (-4.0, 2.0)]);
    };
    check: |pen| {
        pen.half_line *= 1.25;
        pen.line(&[(-9.0, 0.5), (-3.0, 6.5), (9.0, -6.5)]);
    };
    magnifier: |pen| {
        pen.ring((-2.0, -2.0), 7.5);
        pen.line(&[(3.5, 3.5), (10.0, 10.0)]);
    };
    filter: |pen| {
        let funnel = [(-10.0, -8.5), (10.0, -8.5), (2.5, 1.0), (2.5, 9.0), (-2.5, 6.5), (-2.5, 1.0), (-10.0, -8.5)];
        pen.rounded_line(&funnel, 0.5);
    };
    star: |pen| {
        pen.area(spikes(&[(0.0, 9.6), (36.0, 4.4)], 5).into_iter().map(|(x, y)| (x, y + 0.8)), 0.9);
    };
    info: |pen| {
        pen.ring((0.0, 0.0), 9.75);
        pen.line(&[(0.0, 0.0), (0.0, 5.0)]);
        pen.disc((0.0, -4.5), 1.35);
    };
    /// Light and dark: changes the theme.
    half_circle: |pen| {
        pen.ring((0.0, 0.0), 9.75);
        pen.area(ellipse((0.0, 0.0), (9.75, 9.75), -90.0, 90.0), 0.0);
    };
    /// The global profile.
    globe: |pen| {
        pen.ring((0.0, 0.0), 10.0);
        pen.line(&[(-10.0, 0.0), (10.0, 0.0)]);
        // A meridian seen from the front, as two arcs through the poles.
        pen.arc((8.5, 0.0), 13.1, 130.0, 230.0);
        pen.arc((-8.5, 0.0), 13.1, -50.0, 50.0);
    };
    /// Set by the user.
    person: |pen| {
        pen.disc((0.0, -5.0), 5.0);
        pen.area(ellipse((0.0, 10.0), (8.5, 7.5), 180.0, 360.0), 0.8);
    };
    /// Not set.
    gear: |pen| {
        pen.area(spikes(&[(-13.0, 7.2), (-8.0, 10.2), (8.0, 10.2), (13.0, 7.2)], 8), 0.5);
        pen.hole(3.6);
    };
    /// Predefined by the driver.
    chip: |pen| {
        let edge = 6.5;
        let corners = [(-edge, -edge), (edge, -edge), (edge, edge), (-edge, edge), (-edge, -edge)];
        pen.rounded_line(&corners, 1.5);
        pen.area([(-1.5, -1.5), (1.5, -1.5), (1.5, 1.5), (-1.5, 1.5)], 1.0);
        for offset in [-3.0, 3.0] {
            for side in [-1.0, 1.0] {
                pen.line(&[(offset, edge * side), (offset, 10.5 * side)]);
                pen.line(&[(edge * side, offset), (10.5 * side, offset)]);
            }
        }
    };
    chevron_down: |pen| {
        pen.line(&[(-7.5, -4.0), (0.0, 3.5), (7.5, -4.0)]);
    };
    chevron_up: |pen| {
        pen.line(&[(-7.5, 4.0), (0.0, -3.5), (7.5, 4.0)]);
    };
    close_x: |pen| {
        pen.line(&[(-5.75, -5.75), (5.75, 5.75)]);
        pen.line(&[(-5.75, 5.75), (5.75, -5.75)]);
    };
    minus: |pen| {
        pen.line(&[(-8.5, 0.0), (8.5, 0.0)]);
    };
    maximize: |pen| {
        let edge = 8.5;
        pen.line(&[(-edge, -edge), (edge, -edge), (edge, edge), (-edge, edge), (-edge, -edge)]);
    };
    restore: |pen| {
        pen.line(&[(-9.0, -4.5), (4.5, -4.5), (4.5, 9.0), (-9.0, 9.0), (-9.0, -4.5)]);
        // Only the part of the window behind that is visible.
        pen.line(&[(-4.5, -4.5), (-4.5, -9.0), (9.0, -9.0), (9.0, 4.5), (4.5, 4.5)]);
    };
}

/// The little "space invader" on application chips, made of whole pixels.
pub fn invader(painter: &Painter, rect: Rect, color: Color32) {
    const PATTERN: [&[u8; 11]; 8] = [
        b"  #     #  ",
        b"   #   #   ",
        b"  #######  ",
        b" ## ### ## ",
        b"###########",
        b"# ####### #",
        b"# #     # #",
        b"   ## ##   ",
    ];
    const COLUMNS: usize = 11;
    let scale = painter.ctx().pixels_per_point();
    let cell = ((rect.width() * scale) as usize / COLUMNS).max(1);
    let pixels = cell * COLUMNS;
    paint(painter, rect, color, "invader", pixels, || {
        picture(pixels, |x, y| {
            // One free row at the top, two at the bottom.
            let row = (y / cell).checked_sub(1).and_then(|row| PATTERN.get(row));
            let on = row.is_some_and(|row| row[x / cell] == b'#');
            if on { 255 } else { 0 }
        })
    });
}

/// The application icon, scaled once with a good filter.
pub fn logo(painter: &Painter, rect: Rect) {
    let scale = painter.ctx().pixels_per_point();
    let pixels = ((rect.width() * scale).round() as usize).max(1);
    paint(painter, rect, Color32::WHITE, "logo", pixels, || {
        let size = pixels as u32;
        let filter = image::imageops::FilterType::Lanczos3;
        let logo = image::load_from_memory(crate::EMBEDDED_APP_ICON_PNG)
            .map(|logo| logo.resize_exact(size, size, filter).to_rgba8())
            .unwrap_or_else(|_| image::RgbaImage::new(size, size));
        ColorImage::from_rgba_unmultiplied([pixels, pixels], logo.as_raw())
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alpha_of(icon: fn(&mut Pen), size: f32, scale: f32) -> (usize, Vec<u8>) {
        let sizes = size_in_pixels(size, scale);
        let pixels = sizes.0;
        let mut pen = Pen::new(sizes);
        icon(&mut pen);
        let alpha = pen
            .picture(pixels)
            .pixels()
            .iter()
            .map(Color32::a)
            .collect();
        (pixels, alpha)
    }

    #[test]
    fn icons_fit_their_picture_at_every_scale() {
        for (name, icon) in ALL {
            for scale in [1.0, 1.25, 1.5, 1.75, 2.0, 3.0] {
                for size in [13.0, 17.0, 20.0] {
                    let (pixels, alpha) = alpha_of(*icon, size, scale);
                    assert!(alpha.contains(&255), "{name} is only a shadow at {scale}");
                    let edge = |index: usize| {
                        let (x, y) = (index % pixels, index / pixels);
                        x == 0 || y == 0 || x == pixels - 1 || y == pixels - 1
                    };
                    let cut = (0..alpha.len()).any(|index| edge(index) && alpha[index] == 255);
                    assert!(!cut || pixels < 18, "{name} is cut off at {scale}");
                }
            }
        }
    }

    #[test]
    fn symmetric_icons_are_symmetric() {
        let symmetric = [
            "eye",
            "plus_box",
            "trash",
            "export",
            "import",
            "star",
            "info",
            "globe",
            "person",
            "gear",
            "chip",
            "chevron_down",
            "close_x",
        ];
        for (name, icon) in ALL.iter().filter(|(name, _)| symmetric.contains(name)) {
            for scale in [1.0, 1.25, 1.5, 2.0] {
                let (pixels, alpha) = alpha_of(*icon, 17.0, scale);
                for row in alpha.chunks(pixels) {
                    let uneven = (0..pixels).any(|x| row[x].abs_diff(row[pixels - 1 - x]) > 2);
                    assert!(!uneven, "{name} at {scale}: {row:?}");
                }
            }
        }
    }

    #[test]
    fn straight_lines_cover_whole_pixels() {
        for scale in [1.0, 1.25, 1.5, 1.75, 2.0] {
            let (pixels, alpha) = alpha_of(plus_only, 17.0, scale);
            let middle = &alpha[pixels * (pixels / 2)..][..pixels];
            assert!(middle.contains(&255), "{scale}");
            let row = &alpha[pixels * (pixels / 2 - pixels / 6)..][..pixels];
            let blurred = row.iter().filter(|alpha| !matches!(alpha, 0 | 255));
            assert_eq!(blurred.count(), 0, "{scale}: {row:?}");
        }
        fn plus_only(pen: &mut Pen) {
            pen.line(&[(-8.0, 0.0), (8.0, 0.0)]);
            pen.line(&[(0.0, -8.0), (0.0, 8.0)]);
        }
    }

    /// Writes all icons into one picture, to look at them:
    /// `NVOXIDE_ICON_SHEET=icons.png cargo test icon_sheet -- --ignored`
    #[test]
    #[ignore = "makes a picture for people"]
    fn icon_sheet() {
        const CELL: usize = 48;
        let path = std::env::var("NVOXIDE_ICON_SHEET").expect("file name");
        let scales = [1.0, 1.25, 1.5, 2.0];
        let width = (CELL * ALL.len()) as u32;
        let mut sheet = image::RgbImage::from_pixel(
            width,
            (CELL * scales.len()) as u32,
            image::Rgb([26, 29, 35]),
        );
        for (row, scale) in scales.into_iter().enumerate() {
            for (column, (_, icon)) in ALL.iter().enumerate() {
                let (pixels, alpha) = alpha_of(*icon, 17.0, scale);
                for (index, alpha) in alpha.iter().enumerate() {
                    let x = column * CELL + 6 + index % pixels;
                    let y = row * CELL + 6 + index / pixels;
                    let pixel = sheet.get_pixel_mut(x as u32, y as u32);
                    for channel in &mut pixel.0 {
                        let share = f32::from(*alpha) / 255.0;
                        *channel = (f32::from(*channel) * (1.0 - share) + 215.0 * share) as u8;
                    }
                }
            }
        }
        sheet.save(path).expect("write the picture");
    }
}
