//! The board as a Möbius strip, and the pieces standing on it, as
//! triangles for the rasteriser.
//!
//! Files run round the loop and ranks across it, as in orhun's Ratty
//! sculpture: a point a fraction `u` round and `w` across is
//!
//!   ((R + w cos(t/2)) cos t,  w sin(t/2),  (R + w cos(t/2)) sin t),  t = 2 pi u
//!
//! (the loop lying flat, y up). One more time round gives the same point
//! with `w` negated, which is the join: off the h-file and back onto the
//! a-file with the ranks the other way up. A square is both faces of the
//! band (as if drawn on both sides of the paper), so its piece is drawn on
//! both, standing out along the normal each way.

use crate::raster::{Canvas, Mat3, Projection, Tri, Vec3};
use crate::rules::{Board, Colour, Kind, file, rank};
use std::f32::consts::TAU;

const RADIUS: f32 = 1.0;
/// half the strip's width
const HALF_WIDTH: f32 = 0.82;
/// pieces stand this far above the surface
const LIFT: f32 = 0.004;

#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub yaw: f32,
    pub pitch: f32,
    pub zoom: f32,
}

impl Camera {
    pub const HOME: Camera = Camera { yaw: 0.6, pitch: 0.75, zoom: 1.75 };

    pub fn rotation(&self) -> Mat3 {
        Mat3::rot_y(self.yaw).then(Mat3::rot_x(self.pitch))
    }
}

/// A square's look: its colour, and what is drawn over it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Mark {
    #[default]
    None,
    Selected,
    Target,
    LastMove,
    Check,
    Cursor,
}

pub const LIGHT: [f32; 3] = [214.0, 206.0, 178.0];
pub const DARK: [f32; 3] = [86.0, 124.0, 92.0];
pub const WHITE_PIECE: [f32; 3] = [252.0, 248.0, 236.0];
pub const BLACK_PIECE: [f32; 3] = [44.0, 40.0, 48.0];

pub fn square_rgb(sq: usize, mark: Mark) -> [f32; 3] {
    let base = if (file(sq) + rank(sq)) % 2 == 0 { DARK } else { LIGHT };
    let tint = |c: [f32; 3], k: f32| [base[0] + (c[0] - base[0]) * k, base[1] + (c[1] - base[1]) * k, base[2] + (c[2] - base[2]) * k];
    match mark {
        Mark::None => base,
        Mark::Selected => tint([255.0, 176.0, 0.0], 0.8),
        Mark::Target => tint([80.0, 220.0, 120.0], 0.55),
        Mark::LastMove => tint([240.0, 220.0, 90.0], 0.45),
        Mark::Check => tint([230.0, 40.0, 40.0], 0.8),
        Mark::Cursor => tint([90.0, 180.0, 255.0], 0.6),
    }
}

/// The surface point at loop fraction `u` and `w` across (-1 to 1 edge to
/// edge), and its normal.
fn surface(u: f32, w: f32) -> (Vec3, Vec3) {
    let p = |u: f32, w: f32| {
        let t = u * TAU;
        let w = w * HALF_WIDTH;
        let ring = RADIUS + w * (t / 2.0).cos();
        Vec3::new(ring * t.cos(), w * (t / 2.0).sin(), ring * t.sin())
    };
    let e = 0.001;
    let at = p(u, w);
    let du = p(u + e, w).sub(at);
    let dw = p(u, w + e).sub(at);
    (at, du.cross(dw).norm())
}

/// Loop fraction and across value of the middle of a square: file f round
/// the loop, rank r across (rank 1 at one edge, rank 8 at the other).
fn square_centre(sq: usize) -> (f32, f32) {
    ((file(sq) as f32 + 0.5) / 8.0, (rank(sq) as f32 + 0.5) / 4.0 - 1.0)
}

/// A piece's outline, as (height, radius) from the foot up, in units of
/// the rank width.
fn profile(k: Kind) -> &'static [(f32, f32)] {
    match k {
        Kind::Pawn => &[(0.0, 0.36), (0.12, 0.32), (0.22, 0.16), (0.42, 0.24), (0.58, 0.16), (0.62, 0.0)],
        Kind::Knight => &[(0.0, 0.40), (0.14, 0.34), (0.30, 0.22), (0.62, 0.26), (0.80, 0.16), (0.86, 0.0)],
        Kind::Bishop => &[(0.0, 0.40), (0.14, 0.34), (0.30, 0.16), (0.62, 0.22), (0.92, 0.10), (1.00, 0.0)],
        Kind::Rook => &[(0.0, 0.42), (0.14, 0.36), (0.30, 0.26), (0.66, 0.28), (0.70, 0.34), (0.82, 0.34), (0.82, 0.0)],
        Kind::Queen => &[(0.0, 0.42), (0.14, 0.36), (0.36, 0.18), (0.86, 0.24), (1.02, 0.32), (1.10, 0.14), (1.14, 0.0)],
        Kind::King => &[(0.0, 0.42), (0.14, 0.36), (0.36, 0.20), (0.92, 0.26), (1.06, 0.20), (1.24, 0.08), (1.32, 0.0)],
    }
}

pub struct Scene {
    pub proj: Projection,
    pub view: Mat3,
}

impl Scene {
    pub fn new(cam: &Camera, w: usize, h: usize, y_scale: f32) -> Scene {
        let dist = 7.0;
        let radius = RADIUS + HALF_WIDTH + 0.1;
        let fit = (w as f32).min(h as f32 / y_scale) * 0.48;
        let focal = fit * (dist - radius) / radius * cam.zoom;
        Scene { proj: Projection { dist, focal, cx: w as f32 / 2.0, cy: h as f32 / 2.0, y_scale }, view: cam.rotation() }
    }

    fn light(&self, n: Vec3, rgb: [f32; 3], two_sided: bool) -> [f32; 3] {
        let l = Vec3::new(-0.3, 0.8, 0.5).norm();
        let d = n.dot(l);
        let d = if two_sided { d.abs() } else { d.max(0.0) };
        let k = 0.45 + 0.6 * d;
        [rgb[0] * k, rgb[1] * k, rgb[2] * k]
    }

    fn tri(&self, out: &mut Vec<Tri>, p: [Vec3; 3], rgb: [f32; 3], pick: u16, cull: bool) {
        let v = [self.view.mul(p[0]), self.view.mul(p[1]), self.view.mul(p[2])];
        let n = v[1].sub(v[0]).cross(v[2].sub(v[0])).norm();
        if cull && n.dot(Vec3::new(0.0, 0.0, self.proj.dist).sub(v[0])) <= 0.0 {
            return;
        }
        out.push(Tri { v, rgb: self.light(n, rgb, !cull), pick });
    }

    pub fn triangles(&self, board: &Board, marks: &[Mark; 64]) -> Vec<Tri> {
        let mut out = Vec::with_capacity(64 * 8 + 32 * 60);
        // the squares, a few slices each along the loop so the strip curves
        const SLICES: usize = 4;
        for sq in 0..64 {
            let (f, r) = (file(sq) as f32, rank(sq) as f32);
            let rgb = square_rgb(sq, marks[sq]);
            let (w0, w1) = (r / 4.0 - 1.0, (r + 1.0) / 4.0 - 1.0);
            for s in 0..SLICES {
                let u0 = (f + s as f32 / SLICES as f32) / 8.0;
                let u1 = (f + (s + 1) as f32 / SLICES as f32) / 8.0;
                let (a, b, c, d) = (surface(u0, w0).0, surface(u1, w0).0, surface(u1, w1).0, surface(u0, w1).0);
                self.tri(&mut out, [a, b, c], rgb, sq as u16 + 1, false);
                self.tri(&mut out, [a, c, d], rgb, sq as u16 + 1, false);
            }
        }
        // the pieces, turned on a lathe about the square's normal, on both
        // faces of the band: a square is both sides of the strip, so its
        // piece shows from whichever side you are looking at
        let rank_width = 2.0 * HALF_WIDTH / 8.0;
        for sq in 0..64 {
            let Some(p) = board.at(sq) else { continue };
            let (u, w) = square_centre(sq);
            let (base, n0) = surface(u, w);
            let (along, _) = surface(u + 0.001, w);
            let t1 = along.sub(base).norm();
            for side in [1.0f32, -1.0] {
                let n = n0.scale(side);
                let t2 = n.cross(t1).norm();
                let rgb = if p.colour == Colour::White { WHITE_PIECE } else { BLACK_PIECE };
                let pr = profile(p.kind);
                let scale = rank_width * 1.35;
                const SEG: usize = 7;
                let ring = |h: f32, rad: f32, i: usize| {
                    let a = i as f32 / SEG as f32 * TAU;
                    base.add(n.scale(LIFT + h * scale)).add(t1.scale(a.cos() * rad * scale)).add(t2.scale(a.sin() * rad * scale))
                };
                for k in 0..pr.len() - 1 {
                    let ((h0, r0), (h1, r1)) = (pr[k], pr[k + 1]);
                    for i in 0..SEG {
                        let (a, b, c, d) = (ring(h0, r0, i), ring(h0, r0, i + 1), ring(h1, r1, i + 1), ring(h1, r1, i));
                        // the winding turns over with the face
                        let (a, c) = if side > 0.0 { (a, c) } else { (c, a) };
                        if r0 > 0.0 || side < 0.0 {
                            self.tri(&mut out, [a, b, c], rgb, sq as u16 + 1, false);
                        }
                        if r1 > 0.0 || side < 0.0 {
                            self.tri(&mut out, [a, c, d], rgb, sq as u16 + 1, false);
                        }
                    }
                }
                // a knight gets a head leaning forward (toward its enemy)
                if p.kind == Kind::Knight {
                    let fwd = t2.scale(if p.colour == Colour::White { 1.0 } else { -1.0 });
                    let c = base.add(n.scale(LIFT + 0.7 * scale)).add(fwd.scale(0.22 * scale));
                    let (x, y, z) = (t1.scale(0.14 * scale), n.scale(0.16 * scale), fwd.scale(0.3 * scale));
                    let corners = [c.sub(x).sub(y).sub(z), c.add(x).sub(y).sub(z), c.add(x).add(y).sub(z), c.sub(x).add(y).sub(z), c.sub(x).sub(y).add(z), c.add(x).sub(y).add(z), c.add(x).add(y).add(z), c.sub(x).add(y).add(z)];
                    for q in [[0, 3, 2, 1], [4, 5, 6, 7], [0, 1, 5, 4], [3, 7, 6, 2], [0, 4, 7, 3], [1, 2, 6, 5]] {
                        let [a, b, c2, d] = q.map(|i| corners[i]);
                        self.tri(&mut out, [a, b, c2], rgb, sq as u16 + 1, false);
                        self.tri(&mut out, [a, c2, d], rgb, sq as u16 + 1, false);
                    }
                }
            }
        }
        out
    }

    pub fn draw(&self, canvas: &mut Canvas, board: &Board, marks: &[Mark; 64]) {
        canvas.clear([14.0, 18.0, 22.0], [4.0, 6.0, 8.0]);
        for t in self.triangles(board, marks) {
            canvas.draw(&self.proj, &t);
        }
    }
}

/// The squares either side of a square across the join, for tests.
#[allow(dead_code)]
pub fn surface_point(sq: usize) -> Vec3 {
    let (u, w) = square_centre(sq);
    surface(u, w).0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::{square, step};

    #[test]
    fn neighbours_across_the_join_touch() {
        // a1's left neighbour is h8: in the drawing their middles are as far
        // apart as any two squares beside each other round the loop
        let a1 = square(0, 0);
        let (h8, crossed) = step(a1, -1, 0).unwrap();
        assert!(crossed);
        let across = surface_point(a1).sub(surface_point(h8)).len();
        let beside = surface_point(a1).sub(surface_point(square(1, 0))).len();
        assert!((across - beside).abs() < 0.05, "across {across} beside {beside}");
    }

    #[test]
    fn the_middle_square_is_what_the_mouse_finds() {
        let b = Board::start();
        let cam = Camera { yaw: 0.0, pitch: 1.3, zoom: 1.0 };
        let sc = Scene::new(&cam, 120, 120, 1.0);
        let mut c = Canvas::new(120, 120);
        sc.draw(&mut c, &b, &[Mark::None; 64]);
        // something of the board is under the middle of the loop's near side
        let hits = (0..120).filter(|&y| c.pick_at(60, y) > 0).count();
        assert!(hits > 10, "{hits}");
    }
}
