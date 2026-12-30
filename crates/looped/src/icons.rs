//! The icons, drawn with simple shapes. Each is designed on a square of 24 × 24.

use std::f32::consts::{PI, TAU};

use eframe::egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, vec2};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Play,
    Pause,
    CuePoint,
    Headphones,
    Stars,
    /// With five points, for a rating.
    Star,
    Sync,
    Lock,
    Load,
    Magnet,
    /// Different sounds at the same level.
    Even,
    Tick,
    Folder,
    Refresh,
    /// The lines of the beats.
    Grid,
    /// The pads of the sampler.
    Pads,
    Record,
    Slower,
    Faster,
    /// Of songs.
    List,
    /// A list prepared by the user.
    Disc,
    /// What was played.
    Clock,
    Search,
    Gear,
    /// Up and down, to take more room.
    Taller,
    /// A part on the right.
    Panel,
}

/// Paints an icon around a point.
pub fn paint(painter: &Painter, icon: Icon, centre: Pos2, size: f32, colour: Color32) {
    let scale = size / 24.0;
    let at = |x: f32, y: f32| centre + vec2(x - 12.0, y - 12.0) * scale;
    let shape = |points: &[(f32, f32)]| {
        let points = points.iter().map(|(x, y)| at(*x, *y)).collect();
        painter.add(Shape::convex_polygon(points, colour, Stroke::NONE));
    };
    let block = |left: f32, top: f32, right: f32, bottom: f32| {
        let rect = Rect::from_min_max(at(left, top), at(right, bottom));
        painter.rect_filled(rect, scale, colour);
    };
    // Around a point, from an angle to another one, clockwise from the right.
    let arc = |(x, y): (f32, f32), radius: f32, from: f32, to: f32, width: f32| {
        let points = (0..=24).map(|step| {
            let (sin, cos) = (from + (to - from) * step as f32 / 24.0).sin_cos();
            at(x + cos * radius, y + sin * radius)
        });
        let stroke = Stroke::new(width * scale, colour);
        painter.add(Shape::line(points.collect(), stroke));
    };
    let star = |x: f32, y: f32, size: f32| {
        let thin = size * 0.3;
        shape(&[(x, y - size), (x + thin, y), (x, y + size), (x - thin, y)]);
        shape(&[(x - size, y), (x, y - thin), (x + size, y), (x, y + thin)]);
    };
    match icon {
        Icon::Play => shape(&[(6.0, 3.0), (21.0, 12.0), (6.0, 21.0)]),
        Icon::Panel => {
            block(3.0, 4.0, 12.0, 6.0);
            block(3.0, 18.0, 12.0, 20.0);
            block(3.0, 4.0, 5.0, 20.0);
            block(14.0, 4.0, 21.0, 20.0);
        }
        Icon::Pause => {
            block(5.0, 4.0, 10.5, 20.0);
            block(13.5, 4.0, 19.0, 20.0);
        }
        Icon::CuePoint => {
            block(4.0, 4.0, 7.5, 20.0);
            shape(&[(20.0, 4.0), (20.0, 20.0), (8.5, 12.0)]);
        }
        Icon::Headphones => {
            arc((12.0, 12.5), 8.5, PI, TAU, 2.5);
            block(2.0, 12.0, 7.5, 21.0);
            block(16.5, 12.0, 22.0, 21.0);
        }
        Icon::Stars => {
            star(9.5, 10.5, 8.5);
            star(18.5, 18.5, 4.5);
        }
        Icon::Star => {
            for point in 0..5 {
                let middle = PI * (0.4 * point as f32 - 0.5);
                // Around a centre a little low, or it would look high.
                let at = |angle: f32, far: f32| {
                    let (sin, cos) = angle.sin_cos();
                    (12.0 + cos * far, 13.0 + sin * far)
                };
                // They overlap, so that nothing is seen between them.
                shape(&[
                    at(middle + PI, 2.0),
                    at(middle - PI / 5.0, 5.0),
                    at(middle, 11.5),
                    at(middle + PI / 5.0, 5.0),
                ]);
            }
        }
        Icon::Sync => {
            arc((12.0, 12.0), 7.5, PI * 1.05, PI * 1.7, 2.5);
            arc((12.0, 12.0), 7.5, PI * 0.05, PI * 0.7, 2.5);
            shape(&[(14.0, 1.0), (21.5, 6.5), (13.0, 10.0)]);
            shape(&[(10.0, 23.0), (2.5, 17.5), (11.0, 14.0)]);
        }
        Icon::Refresh => {
            arc((12.0, 12.5), 7.5, PI * -0.1, PI * 1.6, 2.5);
            shape(&[(13.0, 0.5), (20.5, 5.5), (13.0, 10.5)]);
        }
        Icon::Lock => {
            block(4.5, 10.5, 19.5, 21.5);
            arc((12.0, 8.5), 4.8, PI, TAU, 2.5);
            block(6.0, 8.5, 8.5, 11.5);
            block(15.5, 8.5, 18.0, 11.5);
        }
        Icon::Load => {
            block(10.0, 3.0, 14.0, 10.0);
            shape(&[(5.0, 9.5), (19.0, 9.5), (12.0, 17.0)]);
            block(4.0, 19.0, 20.0, 21.5);
        }
        Icon::Magnet => {
            arc((12.0, 13.0), 6.5, 0.0, PI, 4.5);
            for left in [3.25, 16.25] {
                block(left, 9.0, left + 4.5, 13.2);
                block(left, 3.0, left + 4.5, 7.0);
            }
        }
        Icon::Even => {
            block(3.0, 3.0, 21.0, 5.0);
            for left in [3.5, 10.0, 16.5] {
                block(left, 8.0, left + 4.0, 21.0);
            }
        }
        Icon::Tick => {
            let points = [at(4.0, 13.0), at(9.5, 18.5), at(20.0, 6.0)];
            painter.add(Shape::line(points.into(), Stroke::new(3.5 * scale, colour)));
        }
        Icon::Folder => {
            block(3.0, 4.5, 10.5, 9.0);
            block(3.0, 7.0, 21.0, 19.5);
        }
        Icon::Grid => {
            block(3.0, 3.0, 5.5, 21.0);
            block(8.5, 8.0, 10.5, 21.0);
            block(13.5, 8.0, 15.5, 21.0);
            block(18.5, 3.0, 21.0, 21.0);
        }
        Icon::Pads => {
            for (left, top) in [(3.0, 3.0), (13.0, 3.0), (3.0, 13.0), (13.0, 13.0)] {
                block(left, top, left + 8.0, top + 8.0);
            }
        }
        Icon::Record => {
            painter.circle_filled(centre, 7.0 * scale, colour);
        }
        Icon::Slower => {
            shape(&[(12.0, 5.0), (12.0, 19.0), (3.0, 12.0)]);
            shape(&[(21.0, 5.0), (21.0, 19.0), (12.0, 12.0)]);
        }
        Icon::Faster => {
            shape(&[(3.0, 5.0), (12.0, 12.0), (3.0, 19.0)]);
            shape(&[(12.0, 5.0), (21.0, 12.0), (12.0, 19.0)]);
        }
        Icon::List => {
            for top in [4.5, 10.5, 16.5] {
                block(3.0, top, 21.0, top + 3.0);
            }
        }
        Icon::Clock => {
            arc((12.0, 12.0), 8.5, 0.0, TAU, 2.5);
            let hands = [at(12.0, 6.5), at(12.0, 12.5), at(16.0, 14.5)];
            painter.add(Shape::line(hands.into(), Stroke::new(2.0 * scale, colour)));
        }
        Icon::Disc => {
            arc((12.0, 12.0), 6.5, 0.0, TAU, 6.5);
        }
        Icon::Taller => {
            shape(&[(12.0, 2.0), (19.0, 9.5), (5.0, 9.5)]);
            shape(&[(5.0, 14.5), (19.0, 14.5), (12.0, 22.0)]);
        }
        Icon::Gear => {
            arc((12.0, 12.0), 5.6, 0.0, TAU, 4.2);
            for tooth in 0..8 {
                let (sin, cos) = (TAU * tooth as f32 / 8.0).sin_cos();
                let corner = |far: f32, side: f32| {
                    (12.0 + cos * far - sin * side, 12.0 + sin * far + cos * side)
                };
                let (inner, outer) = (6.5, 10.8);
                shape(&[
                    corner(inner, -2.4),
                    corner(outer, -1.6),
                    corner(outer, 1.6),
                    corner(inner, 2.4),
                ]);
            }
        }
        Icon::Search => {
            arc((10.0, 10.0), 6.0, 0.0, TAU, 2.5);
            shape(&[(13.5, 15.5), (15.5, 13.5), (21.5, 19.5), (19.5, 21.5)]);
        }
    }
}
