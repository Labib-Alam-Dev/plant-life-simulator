//! Tools for painting textures in code: noise that tiles, a canvas to stamp shapes on, normal maps and mipmaps.

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::render_resource::{
    Extent3d, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension,
};

/// A repeatable number from 0 up to 1.
pub fn hash(a: u32, b: u32) -> f32 {
    let mut h = a.wrapping_mul(0x9E37_79B1) ^ b.wrapping_mul(0x85EB_CA77) ^ 0x5bd1_e995;
    h = (h ^ (h >> 16)).wrapping_mul(0x85EB_CA6B);
    h = (h ^ (h >> 13)).wrapping_mul(0xC2B2_AE35);
    ((h ^ (h >> 16)) >> 8) as f32 / 16_777_216.0
}

/// A small random number source, so that every run paints the same textures.
#[derive(Clone)]
pub struct Dice(u32);

impl Dice {
    pub fn new(seed: u32) -> Self {
        Self(seed.wrapping_mul(7919).wrapping_add(17))
    }

    /// From 0 up to 1.
    pub fn roll(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(1);
        hash(self.0, 0x51ab)
    }

    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.roll()
    }
}

pub fn smooth(lo: f32, hi: f32, v: f32) -> f32 {
    let t = ((v - lo) / (hi - lo)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Value noise from 0 to 1 that repeats after `period` whole steps.
pub fn noise(x: f32, y: f32, period: i32, seed: u32) -> f32 {
    let (fx, fy) = (x.floor(), y.floor());
    let (ix, iy) = (fx as i32, fy as i32);
    let at = |dx: i32, dy: i32| {
        hash((ix + dx).rem_euclid(period) as u32 + seed.wrapping_mul(131), (iy + dy).rem_euclid(period) as u32)
    };
    let (tx, ty) = (smooth(0.0, 1.0, x - fx), smooth(0.0, 1.0, y - fy));
    let low = at(0, 0) + (at(1, 0) - at(0, 0)) * tx;
    let high = at(0, 1) + (at(1, 1) - at(0, 1)) * tx;
    low + (high - low) * ty
}

/// Layers of noise over a unit square, from 0 to 1. It tiles when `period` is whole.
pub fn cloud(u: f32, v: f32, period: i32, octaves: u32, seed: u32) -> f32 {
    let (mut sum, mut size, mut total, mut period) = (0.0, 1.0, 0.0, period);
    for i in 0..octaves {
        sum += noise(u * period as f32, v * period as f32, period, seed + i * 17) * size;
        total += size;
        size *= 0.5;
        period *= 2;
    }
    sum / total
}

/// Cracks between scattered cells: the distance to the nearest edge, 0 on an edge. Stretched by `across` and `along`.
pub fn cells(u: f32, v: f32, across: i32, along: i32, seed: u32) -> (f32, f32) {
    let (x, y) = (u * across as f32, v * along as f32);
    let (ix, iy) = (x.floor() as i32, y.floor() as i32);
    let (mut first, mut second, mut id) = (f32::MAX, f32::MAX, 0.0);
    for dy in -1..=1 {
        for dx in -1..=1 {
            let (cx, cy) = ((ix + dx).rem_euclid(across) as u32, (iy + dy).rem_euclid(along) as u32);
            let a = hash(cx + seed * 57, cy);
            let b = hash(cx + seed * 57, cy + 999);
            let far = ((ix + dx) as f32 + a - x).hypot((iy + dy) as f32 + b - y);
            if far < first {
                second = first;
                first = far;
                id = a;
            } else {
                second = second.min(far);
            }
        }
    }
    (second - first, id)
}

/// A square picture in linear light, with a height for relief.
pub struct Canvas {
    pub size: usize,
    pub color: Vec<Vec3>,
    pub alpha: Vec<f32>,
    pub height: Vec<f32>,
}

impl Canvas {
    pub fn new(size: usize, color: Vec3, alpha: f32) -> Self {
        let count = size * size;
        Self { size, color: vec![color; count], alpha: vec![alpha; count], height: vec![0.0; count] }
    }

    /// Fills every pixel from its place in the unit square.
    pub fn paint(size: usize, f: impl Fn(f32, f32) -> (Vec3, f32) + Sync) -> Self {
        let mut canvas = Self::new(size, Vec3::ZERO, 1.0);
        for i in 0..size * size {
            let (u, v) = ((i % size) as f32 / size as f32, (i / size) as f32 / size as f32);
            (canvas.color[i], canvas.height[i]) = f(u, v);
        }
        canvas
    }

    /// Visits the pixels in a box around `at` (in pixels), wrapping round the edges when `wrap` is set.
    /// The callback gets the pixel's index and its offset from `at`.
    pub fn visit(&mut self, at: Vec2, reach: f32, wrap: bool, mut f: impl FnMut(&mut Self, usize, Vec2)) {
        let size = self.size as i32;
        let (x0, x1) = ((at.x - reach).floor() as i32, (at.x + reach).ceil() as i32);
        let (y0, y1) = ((at.y - reach).floor() as i32, (at.y + reach).ceil() as i32);
        for y in y0..=y1 {
            for x in x0..=x1 {
                if !wrap && (x < 0 || y < 0 || x >= size || y >= size) { continue }
                let i = (x.rem_euclid(size) + y.rem_euclid(size) * size) as usize;
                f(self, i, vec2(x as f32, y as f32) - at);
            }
        }
    }

    /// Lays `color` over a pixel.
    pub fn blend(&mut self, i: usize, color: Vec3, cover: f32) {
        let cover = cover.clamp(0.0, 1.0);
        let old = self.alpha[i];
        let alpha = cover + old * (1.0 - cover);
        if alpha > 0.0 {
            self.color[i] = (color * cover + self.color[i] * old * (1.0 - cover)) / alpha;
        }
        self.alpha[i] = alpha;
    }

    /// A line that narrows from `wide` to `thin`, both half widths in pixels.
    pub fn stroke(&mut self, from: Vec2, to: Vec2, wide: f32, thin: f32, color: Vec3) {
        let along = to - from;
        let long = along.length().max(0.001);
        let dir = along / long;
        self.visit((from + to) * 0.5, long * 0.5 + wide + 1.0, false, |c, i, d| {
            let p = d + along * 0.5;
            let t = (p.dot(dir) / long).clamp(0.0, 1.0);
            let off = (p - dir * t * long).length();
            let half = wide + (thin - wide) * t;
            c.blend(i, color * (1.15 - 0.5 * off / half.max(0.5)), half - off + 0.5);
        });
    }

    /// Gives see-through pixels the colour of their surroundings, so that edges don't get dark halos.
    pub fn bleed(&mut self, fallback: Vec3) {
        for (color, alpha) in self.color.iter_mut().zip(&self.alpha) {
            let k = (alpha * 4.0).min(1.0);
            *color = fallback * (1.0 - k) + *color * k;
        }
    }

    fn srgb_bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(self.color.len() * 4);
        for (c, a) in self.color.iter().zip(&self.alpha) {
            let s = Srgba::from(LinearRgba::rgb(c.x, c.y, c.z));
            bytes.extend([s.red, s.green, s.blue, *a].map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8));
        }
        bytes
    }

    /// Slope in the first two channels, then roughness, then height. `relief` is how deep the height map is.
    fn detail_bytes(&self, relief: f32, roughness: impl Fn(f32) -> f32) -> Vec<u8> {
        let n = self.size;
        let mut bytes = Vec::with_capacity(n * n * 4);
        for y in 0..n {
            for x in 0..n {
                let at = |dx: usize, dy: usize| self.height[(x + dx) % n + (y + dy) % n * n];
                let sx = (at(n - 1, 0) - at(1, 0)) * relief;
                let sy = (at(0, n - 1) - at(0, 1)) * relief;
                let slope = vec3(sx, sy, 1.0).normalize();
                let h = at(0, 0).clamp(0.0, 1.0);
                bytes.extend([slope.x * 0.5 + 0.5, slope.y * 0.5 + 0.5, roughness(h), h].map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8));
            }
        }
        bytes
    }

    /// Colour, with relief height in the alpha channel instead of transparency.
    pub fn solid(mut self, relief: f32, roughness: impl Fn(f32) -> f32) -> (Vec<u8>, Vec<u8>) {
        self.alpha.clone_from(&self.height);
        (self.srgb_bytes(), self.detail_bytes(relief, roughness))
    }

    pub fn cutout(&self) -> Vec<u8> {
        self.srgb_bytes()
    }
}

/// Halves a picture until it is one pixel, appending each step. With `cutout`, the share of pixels that pass an
/// alpha test stays the same, so leaves don't thin out in the distance.
fn mipmaps(base: Vec<u8>, size: usize, cutout: bool) -> (Vec<u8>, u32) {
    let cover = |data: &[u8], gain: f32| {
        data.as_chunks::<4>().0.iter().filter(|p| p[3] as f32 * gain >= 128.0).count() as f32 / (data.len() / 4) as f32
    };
    let target = cover(&base, 1.0);
    let (mut all, mut last, mut wide, mut levels) = (base.clone(), base, size, 1);
    while wide > 1 {
        let half = wide / 2;
        let mut next = Vec::with_capacity(half * half * 4);
        for y in 0..half {
            for x in 0..half {
                let spots = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(dx, dy)| ((x * 2 + dx) + (y * 2 + dy) * wide) * 4);
                for channel in 0..4 {
                    next.push((spots.iter().map(|&p| last[p + channel] as u32).sum::<u32>().div_ceil(4)) as u8);
                }
            }
        }
        last = next;
        if cutout {
            let (mut lo, mut hi) = (0.5, 4.0);
            for _ in 0..8 {
                let mid = (lo + hi) * 0.5;
                if cover(&last, mid) < target { lo = mid } else { hi = mid }
            }
            let shown: Vec<u8> = last.as_chunks::<4>().0.iter()
                .flat_map(|p| [p[0], p[1], p[2], (p[3] as f32 * hi).min(255.0) as u8]).collect();
            all.extend(shown);
        } else {
            all.extend(&last);
        }
        wide = half;
        levels += 1;
    }
    (all, levels)
}

pub enum Use {
    /// Colours, stored as sRGB.
    Colour,
    /// Colours with holes.
    Cutout,
    /// Numbers.
    Data,
}

fn finish(data: Vec<u8>, size: usize, layers: u32, levels: u32, kind: &Use) -> Image {
    let format = if matches!(kind, Use::Data) { TextureFormat::Rgba8Unorm } else { TextureFormat::Rgba8UnormSrgb };
    let extent = Extent3d { width: size as u32, height: size as u32, depth_or_array_layers: layers };
    let mut image = Image::new_uninit(extent, TextureDimension::D2, format, RenderAssetUsages::RENDER_WORLD);
    image.data = Some(data);
    image.texture_descriptor.mip_level_count = levels;
    let edge = if matches!(kind, Use::Cutout) { ImageAddressMode::ClampToEdge } else { ImageAddressMode::Repeat };
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: edge,
        address_mode_v: edge,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 8,
        ..default()
    });
    image
}

pub fn image(data: Vec<u8>, size: usize, kind: Use) -> Image {
    let (data, levels) = mipmaps(data, size, matches!(kind, Use::Cutout));
    finish(data, size, 1, levels, &kind)
}

/// Several pictures of one size that a shader can choose between.
pub fn image_array(layers: Vec<Vec<u8>>, size: usize, kind: Use) -> Image {
    let count = layers.len() as u32;
    let (mut all, mut levels) = (Vec::new(), 1);
    for layer in layers {
        let (data, n) = mipmaps(layer, size, false);
        all.extend(data);
        levels = n;
    }
    let mut image = finish(all, size, count, levels, &kind);
    image.texture_view_descriptor =
        Some(TextureViewDescriptor { dimension: Some(TextureViewDimension::D2Array), ..default() });
    image
}
