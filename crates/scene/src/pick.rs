//! Finds what a ray from the camera points at, for the interface.

use bevy::prelude::*;
use session::Game;
use world::{NONE, part, soil};

use crate::under::Cut;

/// Where a ray meets the ground, if it does within 200 metres.
pub fn ground_point(game: &Game, ray: Ray3d) -> Option<Vec3> {
    let sim = &game.world;
    let height = |p: Vec3| p.y - sim.ground(p.x, p.z);
    let inside = |p: Vec3| p.x >= 0.0 && p.z >= 0.0 && p.x <= sim.width() && p.z <= sim.length();
    let (mut far, mut above) = (0.0, height(ray.origin) >= 0.0);
    while far < 200.0 {
        // Longer steps farther out, where a small error can't be seen.
        let step = 0.05 + far * 0.02;
        let now = height(ray.get_point(far + step)) >= 0.0;
        if above && !now {
            let (mut lo, mut hi) = (far, far + step);
            for _ in 0..12 {
                let mid = (lo + hi) * 0.5;
                if height(ray.get_point(mid)) >= 0.0 { lo = mid } else { hi = mid }
            }
            let hit = ray.get_point(hi);
            return inside(hit).then_some(hit);
        }
        above = now;
        far += step;
    }
    None
}

/// The point of the grid that a ray meets in the opened ground: a part of a patch in front of the cut, or else its face.
pub fn grid_cell(game: &Game, cut: &Cut, ray: Ray3d) -> Option<usize> {
    if !cut.open { return None }
    let sim = &game.world;
    let step = 0.08;
    for k in 0..500 {
        let p = ray.get_point(k as f32 * step);
        if p.y < 0.0 { return None }
        if p.x < 0.0 || p.z < 0.0 || p.x > sim.width() || p.z > sim.length() || p.y > sim.ground(p.x, p.z) { continue }
        let i = sim.cell(p.x, p.y, p.z);
        if sim.kind[i] == soil::AIR { continue }
        if !cut.dug(p.x, p.z) { return Some(i) }
        if sim.patch[i] != 0 { return Some(i) }
    }
    None
}

/// Which pieces `nearest_node` may find.
#[derive(Clone, Copy, Debug, Default)]
pub struct PickFilter {
    /// Only this plant.
    pub plant: Option<u32>,
    /// Roots instead of shoots. Use it in the underground view.
    pub roots: bool,
}

/// The piece that a ray passes closest to, as an index into the world's nodes. The ray may miss by a hand's breadth at
/// ten metres.
pub fn nearest_node(game: &Game, ray: Ray3d, filter: PickFilter) -> Option<usize> {
    let nodes = game.world.live_nodes();
    let kind = if filter.roots { part::ROOT } else { part::SHOOT };
    let mut best = (1.0, None);
    for (i, n) in nodes.iter().enumerate() {
        if n.kind != kind || filter.plant.is_some_and(|p| p != n.plant) { continue }
        let to = vec3(n.x, n.y, n.z);
        let from = if n.parent == NONE {
            to - vec3(n.dx, n.dy, n.dz) * n.length
        } else {
            let up = &nodes[n.parent as usize];
            vec3(up.x, up.y, up.z)
        };
        let (gap, far) = ray_to_segment(ray, from, to);
        let slack = n.radius + 0.004 + far * 0.012;
        // Among pieces that the ray touches, the front one wins.
        let score = (gap - n.radius).max(0.0) / slack + far * 0.0005;
        if gap < slack && score < best.0 { best = (score, Some(i)) }
    }
    best.1
}

/// The node of the player's plant whose bead a ray passes closest to. Beads are easier to hit than the pieces between.
pub fn nearest_joint(game: &Game, ray: Ray3d, roots: bool) -> Option<usize> {
    let sim = &game.world;
    sim.live_nodes().iter().enumerate()
        .filter(|(_, n)| n.plant == sim.env.player && (n.kind == part::SHOOT || roots && n.kind == part::ROOT))
        .filter_map(|(i, n)| {
            let to = vec3(n.x, n.y, n.z) - ray.origin;
            let far = to.dot(*ray.direction);
            let gap = (to - *ray.direction * far).length();
            (far > 0.0 && gap < n.radius + 0.004 + far * 0.013).then_some((i, gap / far))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}

/// The one of these cells whose middle a ray passes closest to.
pub fn nearest_cell(game: &Game, ray: Ray3d, cells: impl Iterator<Item = usize>) -> Option<usize> {
    cells
        .filter_map(|cell| {
            let to = Vec3::from_array(game.world.middle(cell)) - ray.origin;
            let far = to.dot(*ray.direction);
            let gap = (to - *ray.direction * far).length();
            // Of two that are about as close to the pointer, the front one is meant.
            (far > 0.0 && gap < 0.07 + far * 0.012).then_some((cell, gap / far + far * 0.0004))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(cell, _)| cell)
}

/// Smallest distance between a ray and a segment, and how far along the ray it is.
fn ray_to_segment(ray: Ray3d, from: Vec3, to: Vec3) -> (f32, f32) {
    let (d, e) = (*ray.direction, to - from);
    let w = ray.origin - from;
    let (b, c, f) = (d.dot(e), e.dot(e).max(1e-9), e.dot(w));
    let slant = c - b * b;
    let s = if slant < 1e-9 { 0.0 } else { (f - b * d.dot(w)) / slant }.clamp(0.0, 1.0);
    let on = from + e * s;
    let far = (on - ray.origin).dot(d).max(0.0);
    // Where the ray starts late, or runs along the piece, another point of the piece may be nearer.
    let at = ray.get_point(far);
    (at.distance(from + e * ((at - from).dot(e) / c).clamp(0.0, 1.0)), far)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn measures_the_gap_between_a_ray_and_a_piece() {
        let ray = Ray3d::new(Vec3::ZERO, Dir3::X);
        let (gap, far) = ray_to_segment(ray, vec3(4.0, 1.0, -1.0), vec3(4.0, 1.0, 3.0));
        assert!((gap - 1.0).abs() < 1e-5 && (far - 4.0).abs() < 1e-5);
        // Behind the ray's start, the start itself is the nearest point.
        let (gap, far) = ray_to_segment(ray, vec3(-3.0, 0.0, 0.0), vec3(-2.0, 0.0, 0.0));
        assert!((gap - 2.0).abs() < 1e-5 && far == 0.0);
    }
}
