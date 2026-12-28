//! Small pictures drawn in code: the species cards and the side views of plants.

use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use world::{Habitat, World, part};

use crate::style;

pub struct Canvas {
    pub width: usize,
    pub height: usize,
    /// Red, green, blue and alpha in sRGB, 0 to 1. Colours are not multiplied by alpha.
    pixels: Vec<[f32; 4]>,
}

fn rgba(color: Color) -> [f32; 4] {
    color.to_srgba().to_f32_array()
}

/// A repeatable number from 0 up to 1.
fn chance(n: u32) -> f32 {
    let mut h = n.wrapping_mul(0x9E37_79B1);
    h = (h ^ (h >> 15)).wrapping_mul(0x85EB_CA6B);
    ((h ^ (h >> 13)) >> 8) as f32 / 16_777_216.0
}

impl Canvas {
    pub fn new(width: usize, height: usize) -> Self {
        Self { width, height, pixels: vec![[0.0; 4]; width * height] }
    }

    fn blend(&mut self, x: i32, y: i32, color: [f32; 4], cover: f32) {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 { return }
        let under = &mut self.pixels[y as usize * self.width + x as usize];
        let a = color[3] * cover.clamp(0.0, 1.0);
        let total = a + under[3] * (1.0 - a);
        if total <= 0.0 { return }
        for i in 0..3 { under[i] = (color[i] * a + under[i] * under[3] * (1.0 - a)) / total }
        under[3] = total;
    }

    /// Fills every pixel from a function of its position.
    fn paint(&mut self, mut f: impl FnMut(f32, f32) -> [f32; 4]) {
        for y in 0..self.height {
            for x in 0..self.width { self.pixels[y * self.width + x] = f(x as f32, y as f32) }
        }
    }

    /// A line with round ends and smooth edges.
    pub fn line(&mut self, a: Vec2, b: Vec2, width: f32, color: Color) {
        let color = rgba(color);
        // Thinner than a pixel is drawn as a fainter pixel.
        let (half, strength) = (width.max(1.0) / 2.0, width.min(1.0));
        let reach = half + 1.0;
        let (lo, hi) = (a.min(b) - reach, a.max(b) + reach);
        let along = b - a;
        let size = along.length_squared().max(1e-6);
        for y in lo.y.floor().max(0.0) as i32..=hi.y.ceil().min(self.height as f32) as i32 {
            for x in lo.x.floor().max(0.0) as i32..=hi.x.ceil().min(self.width as f32) as i32 {
                let p = Vec2::new(x as f32, y as f32);
                let t = ((p - a).dot(along) / size).clamp(0.0, 1.0);
                self.blend(x, y, color, (half + 0.5 - p.distance(a + along * t)) * strength);
            }
        }
    }

    pub fn dot(&mut self, at: Vec2, radius: f32, color: Color) {
        self.line(at, at, radius * 2.0, color);
    }

    pub fn into_image(self) -> Image {
        let data = self.pixels.iter().flatten().map(|v| (v * 255.0 + 0.5) as u8).collect();
        let size = Extent3d { width: self.width as u32, height: self.height as u32, depth_or_array_layers: 1 };
        Image::new(size, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default())
    }
}

/// A side view of a real plant, scaled so that small and large plants can be compared by shape.
pub fn side_view(world: &World, id: u32, width: usize, height: usize) -> Canvas {
    let mut canvas = Canvas::new(width, height);
    let plant = &world.plants[id as usize];
    let nodes = world.live_nodes();
    let mine = || nodes.iter().filter(|n| n.plant == id && n.kind != part::REMOVED);
    let (mut side, mut up, mut down) = (0.3f32, 0.3f32, 0.3f32);
    let mut roots: Vec<f32> = mine().filter(|n| n.kind == part::ROOT).map(|n| (n.x - plant.x).abs()).collect();
    roots.sort_by(f32::total_cmp);
    // A few stray roots may run out of the picture. Otherwise they'd make the tree tiny.
    if let Some(reach) = roots.get(roots.len() * 9 / 10) { side = side.max(*reach) }
    for n in mine() {
        if n.kind != part::ROOT { side = side.max((n.x - plant.x).abs()) }
        up = up.max(n.y - plant.y);
        down = down.max(plant.y - n.y);
    }
    let margin = 11.0;
    let scale = ((width as f32 / 2.0 - margin) / side).min((height as f32 - margin * 2.0) / (up + down));
    let ground = margin + (height as f32 - margin * 2.0 - (up + down) * scale) / 2.0 + up * scale;
    let soil = rgba(style::SOIL.with_alpha(0.55));
    canvas.paint(|_, y| if y >= ground { soil } else { [0.0; 4] });
    let place = |x: f32, y: f32| Vec2::new(width as f32 / 2.0 + (x - plant.x) * scale, ground - (y - plant.y) * scale);
    for n in mine() {
        let from = match nodes.get(n.parent as usize) {
            Some(p) => place(p.x, p.y),
            None => place(plant.x, plant.y),
        };
        let color = if n.kind == part::ROOT { style::ROOT } else { style::BARK };
        canvas.line(from, place(n.x, n.y), (n.radius * 2.0 * scale).max(1.1), color);
    }
    for n in mine().filter(|n| n.leaf > 0.01) {
        canvas.dot(place(n.x, n.y), (n.leaf.sqrt() * 0.3 * scale).clamp(1.2, 9.0), style::LEAF.with_alpha(0.5));
    }
    canvas.line(Vec2::new(0.0, ground), Vec2::new(width as f32, ground), 1.0, style::TEXT.with_alpha(0.35));
    canvas
}

/// The land a species lives on, for its card. It shows the soil and the water, but not how to grow in it.
pub fn habitat(kind: Habitat, width: usize, height: usize) -> Canvas {
    let mut canvas = Canvas::new(width, height);
    let (w, h) = (width as f32, height as f32);
    let ground = h * 0.62;
    let (soil, water, rock) = match kind {
        Habitat::Loam => (Vec3::new(0.30, 0.20, 0.13), 0.90, 2.0),
        Habitat::Sand => (Vec3::new(0.62, 0.50, 0.33), 2.0, 0.76),
        Habitat::Peat => (Vec3::new(0.17, 0.13, 0.10), 0.70, 2.0),
    };
    canvas.paint(|x, y| {
        let wave = (x * 0.05).sin() * 1.5 + (x * 0.13).sin();
        let speck = (chance(x as u32 + y as u32 * 997) - 0.5) * 0.05;
        let c = if y < ground + wave {
            Vec3::new(0.40, 0.52, 0.52).lerp(Vec3::new(0.66, 0.70, 0.56), y / ground)
        } else if y > h * rock + wave * 2.0 {
            Vec3::splat(0.36) + speck * 1.6
        } else if y > h * water + wave {
            Vec3::new(0.16, 0.34, 0.47) + speck
        } else {
            soil + speck
        };
        [c.x, c.y, c.z, 1.0]
    });
    let at = Vec2::new(w / 2.0, ground + 1.0);
    match kind {
        Habitat::Loam => {
            canvas.line(at, at - Vec2::Y * h * 0.3, 6.0, Color::srgb(0.24, 0.19, 0.14));
            for i in 0..26u32 {
                let turn = chance(i * 3 + 1) * std::f32::consts::TAU;
                let out = Vec2::from_angle(turn) * Vec2::new(w * 0.15, h * 0.15) * chance(i * 5 + 2).sqrt();
                let green = 0.34 + chance(i) * 0.12;
                canvas.dot(at - Vec2::Y * h * 0.4 + out, h * 0.075, Color::srgb(green * 0.66, green, 0.18));
            }
        }
        Habitat::Sand => {
            canvas.line(at, at - Vec2::Y * h * 0.52, 4.0, Color::srgb(0.50, 0.31, 0.20));
            for tier in 0..7 {
                let up = 0.20 + tier as f32 * 0.05;
                let wide = w * (0.13 - tier as f32 * 0.016);
                for side in [-1.0, 1.0] {
                    let from = at - Vec2::Y * h * up;
                    canvas.line(from - Vec2::Y * 4.0, from + Vec2::new(side * wide, 4.0), 5.5, Color::srgb(0.17, 0.32, 0.22));
                }
            }
        }
        Habitat::Peat => {
            canvas.line(at, at - Vec2::Y * h * 0.5, 3.5, Color::srgb(0.90, 0.89, 0.84));
            for i in 0..34u32 {
                let up = 0.2 + chance(i * 3 + 1) * 0.35;
                let out = (chance(i * 7 + 2) - 0.5) * w * 0.17 * (1.25 - up);
                let green = 0.52 + chance(i) * 0.14;
                canvas.dot(at + Vec2::new(out, -h * up), 4.0, Color::srgb(green * 0.8, green, 0.28));
            }
        }
    }
    canvas
}
