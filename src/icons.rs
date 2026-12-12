//! Line icons drawn with vector strokes: crisp at any DPI, no icon font, no PNGs.

use egui::{epaint::PathShape, Color32, Painter, Pos2, Stroke, Vec2};
use std::f32::consts::PI;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    Home, Grid, Shapes, Compass, User, Bell, Gear, Search, Cloud, Plus, Star, StarFill,
    Folder, Pencil, EyeOff, External, Check, Close, Minimize, Maximize, Monitor, Users,
    Clock, List, Brush, Image, Cube, Key, Play, Sparkle, ChevronRight, Menu, Bolt, Layers,
    Pose, Bubble, Frame, Wand, Sun, Moon, Heart, Download, Globe, Tag,
}

pub fn draw(p: &Painter, c: Pos2, size: f32, icon: Icon, color: Color32) {
    let h = size / 2.0;
    let w = (size * 0.085).max(1.3);
    let st = Stroke::new(w, color);
    // map normalized [-1,1] coordinates to screen
    let m = |x: f32, y: f32| Pos2::new(c.x + x * h, c.y + y * h);
    let line = |pts: &[(f32, f32)]| {
        let v: Vec<Pos2> = pts.iter().map(|&(x, y)| m(x, y)).collect();
        p.add(PathShape::line(v, st));
    };
    let closed = |pts: &[(f32, f32)]| {
        let v: Vec<Pos2> = pts.iter().map(|&(x, y)| m(x, y)).collect();
        p.add(PathShape::closed_line(v, st));
    };
    let arc = |cx: f32, cy: f32, r: f32, a0: f32, a1: f32| {
        let n = 20;
        let v: Vec<Pos2> = (0..=n)
            .map(|i| {
                let a = a0 + (a1 - a0) * i as f32 / n as f32;
                m(cx + r * a.cos(), cy + r * a.sin())
            })
            .collect();
        p.add(PathShape::line(v, st));
    };
    let rrect = |x0: f32, y0: f32, x1: f32, y1: f32, r: f32| {
        let rect = egui::Rect::from_min_max(m(x0, y0), m(x1, y1));
        p.rect_stroke(rect, (r * h) as u8, st, egui::StrokeKind::Middle);
    };
    let dot = |x: f32, y: f32, r: f32| {
        p.circle_filled(m(x, y), r * h, color);
    };
    match icon {
        Icon::Home => {
            closed(&[(-0.75, -0.05), (0.0, -0.75), (0.75, -0.05), (0.75, 0.8), (0.25, 0.8), (0.25, 0.25), (-0.25, 0.25), (-0.25, 0.8), (-0.75, 0.8)]);
        }
        Icon::Grid => {
            for (x, y) in [(-0.8, -0.8), (0.1, -0.8), (-0.8, 0.1), (0.1, 0.1)] {
                rrect(x, y, x + 0.7, y + 0.7, 0.18);
            }
        }
        Icon::Shapes => {
            p.circle_stroke(m(-0.35, -0.35), 0.42 * h, st);
            rrect(0.0, 0.0, 0.8, 0.8, 0.12);
            closed(&[(0.4, -0.85), (0.85, -0.15), (-0.05, -0.15)]);
        }
        Icon::Compass => {
            p.circle_stroke(c, 0.82 * h, st);
            closed(&[(0.35, -0.35), (0.12, 0.12), (-0.35, 0.35), (-0.12, -0.12)]);
        }
        Icon::User => {
            p.circle_stroke(m(0.0, -0.35), 0.38 * h, st);
            arc(0.0, 0.85, 0.72, PI * 1.05, PI * 1.95);
        }
        Icon::Users => {
            p.circle_stroke(m(-0.25, -0.3), 0.32 * h, st);
            arc(-0.25, 0.8, 0.6, PI * 1.05, PI * 1.95);
            arc(0.4, -0.3, 0.3, -PI * 0.5, PI * 0.5);
            arc(0.45, 0.8, 0.55, PI * 1.4, PI * 1.95);
        }
        Icon::Bell => {
            line(&[(-0.65, 0.45), (-0.5, 0.2), (-0.5, -0.15)]);
            arc(0.0, -0.15, 0.5, PI, 2.0 * PI);
            line(&[(0.5, -0.15), (0.5, 0.2), (0.65, 0.45), (-0.65, 0.45)]);
            arc(0.0, 0.55, 0.2, 0.0, PI);
        }
        Icon::Gear => {
            p.circle_stroke(c, 0.28 * h, st);
            p.circle_stroke(c, 0.62 * h, st);
            for i in 0..8 {
                let a = i as f32 * PI / 4.0;
                line(&[(0.62 * a.cos(), 0.62 * a.sin()), (0.88 * a.cos(), 0.88 * a.sin())]);
            }
        }
        Icon::Search => {
            p.circle_stroke(m(-0.15, -0.15), 0.55 * h, st);
            line(&[(0.27, 0.27), (0.8, 0.8)]);
        }
        Icon::Cloud => {
            arc(-0.35, 0.15, 0.38, PI * 0.5, PI * 1.5);
            arc(0.05, -0.12, 0.45, PI * 1.05, PI * 1.9);
            arc(0.45, 0.2, 0.33, -PI * 0.55, PI * 0.5);
            line(&[(-0.35, 0.53), (0.45, 0.53)]);
        }
        Icon::Plus => {
            line(&[(0.0, -0.75), (0.0, 0.75)]);
            line(&[(-0.75, 0.0), (0.75, 0.0)]);
        }
        Icon::Star | Icon::StarFill => {
            let pts: Vec<(f32, f32)> = (0..10)
                .map(|i| {
                    let r = if i % 2 == 0 { 0.85 } else { 0.38 };
                    let a = -PI / 2.0 + i as f32 * PI / 5.0;
                    (r * a.cos(), r * a.sin() + 0.06)
                })
                .collect();
            if icon == Icon::StarFill {
                let v: Vec<Pos2> = pts.iter().map(|&(x, y)| m(x, y)).collect();
                p.add(PathShape::convex_polygon(vec![v[0], v[2], v[4], v[6], v[8]], color, Stroke::NONE));
                for k in 0..5 {
                    let a = v[(2 * k + 9) % 10];
                    p.add(PathShape::convex_polygon(vec![a, v[2 * k], v[(2 * k + 1) % 10], c], color, Stroke::NONE));
                }
                p.add(PathShape::closed_line(v, Stroke::new(w * 0.6, color)));
            } else {
                closed(&pts);
            }
        }
        Icon::Folder => {
            closed(&[(-0.8, -0.6), (-0.2, -0.6), (0.0, -0.4), (0.8, -0.4), (0.8, 0.65), (-0.8, 0.65)]);
        }
        Icon::Pencil => {
            closed(&[(0.45, -0.8), (0.8, -0.45), (-0.35, 0.7), (-0.8, 0.8), (-0.7, 0.35)]);
            line(&[(0.25, -0.6), (0.6, -0.25)]);
        }
        Icon::EyeOff => {
            arc(0.0, 0.55, 0.95, PI * 1.2, PI * 1.8);
            arc(0.0, -0.55, 0.95, PI * 0.2, PI * 0.8);
            p.circle_stroke(c, 0.22 * h, st);
            line(&[(-0.8, -0.8), (0.8, 0.8)]);
        }
        Icon::External => {
            line(&[(0.1, -0.75), (0.75, -0.75), (0.75, -0.1)]);
            line(&[(0.75, -0.75), (-0.1, 0.1)]);
            line(&[(0.35, 0.3), (0.35, 0.75), (-0.75, 0.75), (-0.75, -0.35), (-0.3, -0.35)]);
        }
        Icon::Check => line(&[(-0.7, 0.05), (-0.2, 0.55), (0.75, -0.5)]),
        Icon::Close => {
            line(&[(-0.6, -0.6), (0.6, 0.6)]);
            line(&[(0.6, -0.6), (-0.6, 0.6)]);
        }
        Icon::Minimize => line(&[(-0.6, 0.0), (0.6, 0.0)]),
        Icon::Maximize => rrect(-0.6, -0.6, 0.6, 0.6, 0.12),
        Icon::Monitor => {
            rrect(-0.85, -0.7, 0.85, 0.4, 0.12);
            line(&[(0.0, 0.4), (0.0, 0.75)]);
            line(&[(-0.4, 0.78), (0.4, 0.78)]);
        }
        Icon::Clock => {
            p.circle_stroke(c, 0.82 * h, st);
            line(&[(0.0, -0.45), (0.0, 0.0), (0.35, 0.25)]);
        }
        Icon::List => {
            for y in [-0.55, 0.0, 0.55] {
                dot(-0.7, y, 0.09);
                line(&[(-0.35, y), (0.8, y)]);
            }
        }
        Icon::Brush => {
            line(&[(0.8, -0.8), (-0.05, 0.15)]);
            closed(&[(-0.05, 0.15), (0.12, 0.32), (-0.2, 0.72), (-0.8, 0.8), (-0.55, 0.35)]);
        }
        Icon::Image => {
            rrect(-0.8, -0.7, 0.8, 0.7, 0.14);
            dot(0.35, -0.3, 0.13);
            line(&[(-0.8, 0.5), (-0.25, -0.05), (0.2, 0.4), (0.45, 0.15), (0.8, 0.5)]);
        }
        Icon::Cube => {
            closed(&[(0.0, -0.85), (0.75, -0.45), (0.75, 0.45), (0.0, 0.85), (-0.75, 0.45), (-0.75, -0.45)]);
            line(&[(-0.75, -0.45), (0.0, -0.05), (0.75, -0.45)]);
            line(&[(0.0, -0.05), (0.0, 0.85)]);
        }
        Icon::Key => {
            p.circle_stroke(m(-0.4, 0.3), 0.35 * h, st);
            line(&[(-0.15, 0.05), (0.75, -0.75)]);
            line(&[(0.45, -0.45), (0.7, -0.2)]);
            line(&[(0.25, -0.25), (0.45, -0.05)]);
        }
        Icon::Play => {
            let v = vec![m(-0.4, -0.65), m(0.65, 0.0), m(-0.4, 0.65)];
            p.add(PathShape::convex_polygon(v, color, Stroke::NONE));
        }
        Icon::Sparkle => {
            let s = |cx: f32, cy: f32, r: f32| {
                let v = vec![m(cx, cy - r), m(cx + r * 0.28, cy - r * 0.28), m(cx + r, cy), m(cx + r * 0.28, cy + r * 0.28), m(cx, cy + r), m(cx - r * 0.28, cy + r * 0.28), m(cx - r, cy), m(cx - r * 0.28, cy - r * 0.28)];
                p.add(PathShape::convex_polygon(v.clone(), Color32::TRANSPARENT, Stroke::NONE));
                p.add(PathShape::closed_line(v, st));
            };
            s(-0.15, 0.1, 0.7);
            s(0.6, -0.55, 0.3);
        }
        Icon::ChevronRight => line(&[(-0.25, -0.6), (0.35, 0.0), (-0.25, 0.6)]),
        Icon::Menu => {
            for y in [-0.5, 0.0, 0.5] {
                line(&[(-0.75, y), (0.75, y)]);
            }
        }
        Icon::Bolt => closed(&[(0.15, -0.9), (-0.55, 0.1), (-0.05, 0.1), (-0.15, 0.9), (0.55, -0.15), (0.05, -0.15)]),
        Icon::Layers => {
            closed(&[(0.0, -0.75), (0.8, -0.3), (0.0, 0.15), (-0.8, -0.3)]);
            line(&[(-0.8, 0.1), (0.0, 0.55), (0.8, 0.1)]);
            line(&[(-0.8, 0.45), (0.0, 0.9), (0.8, 0.45)]);
        }
        Icon::Pose => {
            p.circle_stroke(m(0.0, -0.65), 0.2 * h, st);
            line(&[(0.0, -0.4), (0.0, 0.25)]);
            line(&[(-0.7, -0.35), (0.0, -0.15), (0.7, -0.5)]);
            line(&[(-0.45, 0.85), (0.0, 0.25), (0.5, 0.85)]);
        }
        Icon::Bubble => {
            rrect(-0.8, -0.7, 0.8, 0.4, 0.4);
            line(&[(-0.3, 0.4), (-0.5, 0.85), (0.05, 0.4)]);
        }
        Icon::Frame => {
            rrect(-0.85, -0.8, 0.85, 0.8, 0.08);
            line(&[(-0.85, -0.05), (0.85, -0.2)]);
            line(&[(0.1, -0.15), (-0.1, 0.8)]);
        }
        Icon::Wand => {
            line(&[(-0.75, 0.75), (0.35, -0.35)]);
            let s = Vec2::splat(0.0);
            let _ = s;
            for (x, y) in [(0.55, -0.75), (0.75, -0.2), (0.15, -0.8)] {
                dot(x, y, 0.08);
            }
        }
        Icon::Sun => {
            p.circle_stroke(m(0.0, 0.0), 0.36 * h, st);
            for k in 0..8 {
                let a = k as f32 * std::f32::consts::FRAC_PI_4;
                line(&[(0.58 * a.cos(), 0.58 * a.sin()), (0.85 * a.cos(), 0.85 * a.sin())]);
            }
        }
        Icon::Moon => {
            let n = 24;
            let mut v = vec![];
            for i in 0..=n {
                let a = -1.95 + 3.9 * i as f32 / n as f32;
                v.push(m(0.78 * a.cos() - 0.05, 0.78 * a.sin()));
            }
            for i in 0..=n {
                let a = 1.25 - 2.5 * i as f32 / n as f32;
                v.push(m(0.55 * a.cos() - 0.55, 0.62 * a.sin()));
            }
            p.add(PathShape::closed_line(v, st));
        }
        Icon::Heart => {
            let n = 40;
            let v: Vec<Pos2> = (0..n)
                .map(|i| {
                    let t = i as f32 / n as f32 * std::f32::consts::TAU;
                    let x = 16.0 * t.sin().powi(3);
                    let y = 13.0 * t.cos() - 5.0 * (2.0 * t).cos() - 2.0 * (3.0 * t).cos() - (4.0 * t).cos();
                    m(x / 19.0, -y / 19.0 + 0.05)
                })
                .collect();
            p.add(PathShape::closed_line(v, st));
        }
        Icon::Download => {
            line(&[(0.0, -0.85), (0.0, 0.35)]);
            line(&[(-0.45, -0.1), (0.0, 0.35), (0.45, -0.1)]);
            line(&[(-0.8, 0.45), (-0.8, 0.8), (0.8, 0.8), (0.8, 0.45)]);
        }
        Icon::Globe => {
            p.circle_stroke(m(0.0, 0.0), 0.82 * h, st);
            line(&[(-0.82, 0.0), (0.82, 0.0)]);
            p.add(egui::Shape::ellipse_stroke(m(0.0, 0.0), egui::vec2(0.36 * h, 0.82 * h), st));
        }
        Icon::Tag => {
            closed(&[(-0.8, -0.8), (0.05, -0.8), (0.85, 0.0), (0.0, 0.85), (-0.8, 0.05)]);
            dot(-0.38, -0.38, 0.12);
        }
    }
}
