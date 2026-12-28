//! The district plan reserves a clear rectangle between the back wall,
//! shed and party hedge. Dwarf fruit trees stay below the eaves.
use super::*;

#[test]
fn drift_pasture_kitchen_gardens_stay_low_and_clear_of_every_cottage() {
    let board = Board::new(3);
    let id = board
        .map
        .buildings
        .iter()
        .position(|b| b.name == "Drift Pasture")
        .unwrap();
    let mut raised = Vec::new();
    for (index, block) in board.layout(id).blocks.iter().enumerate() {
        block.plots(board.scale, id * 41 + index, |p, lot, plot| {
            if plot.kind != b'c' {
                return;
            }
            let mut land = Batch::default();
            board.back_garden(&mut land, p, lot, plot, false);
            let mut count = 0;
            for [x, y, z] in land.points {
                let q = vec2(x, z);
                let height = (y - board.surface(q)) * board.scale;
                assert!(height < 5. && (q - p).abs().cmplt(lot * 0.5).all());
                if height <= 2. {
                    continue;
                }
                let clear = |b: Plot| assert!((q - b.centre).abs().cmpgt(b.footprint * 0.5).any());
                clear(plot);
                plot.outbuildings(p, lot, board.scale, clear);
                count += 1;
            }
            raised.push(count);
        });
    }
    assert!(
        raised.len() >= 4 && raised.iter().all(|&n| n >= 12),
        "{raised:?}"
    );
}

impl Board {
    pub(super) fn fruit_trees(&self, land: &mut Batch, p: Vec2, size: Vec2, seed: usize) {
        let u = self.scale.recip();
        let count = (size.x / (10. * u)).floor().clamp(2., 5.) as usize;
        let path = size * vec2(1., 0.12);
        self.slab_at(land, p, path, 0.82, 0x9f8863);
        for sign in [-1., 1.] {
            let mid = p + Vec2::Y * sign * size.y * 0.28;
            self.slab_at(land, mid, size * vec2(0.94, 0.32), 0.82, 0x4e6334);
            for i in 0..count {
                let x = (i as f32 + 0.5) / count as f32 - 0.5;
                let q = mid + Vec2::X * x * size.x;
                let leaf = [0x7a8b39, 0x658034, 0x8d9640][(seed + i + usize::from(sign > 0.)) % 3];
                let radius = (size.y * 0.19).min(4. * u);
                self.plant_tree(land, q, radius * 1.45, radius, leaf, Species::Apple);
            }
        }
    }

    // A gravel strip gives access behind the hives. The entrances face
    // a single bank of flowering plants along the other edge.
    pub(super) fn apiary(&self, land: &mut Batch, p: Vec2, size: Vec2, seed: usize) {
        let u = self.scale.recip();
        let bank = p + Vec2::Y * size.y * 0.32;
        self.slab_at(land, bank, size * vec2(0.96, 0.28), 0.82, 0x495e36);
        let count = (size.x / (10. * u)).floor().clamp(2., 5.) as usize;
        let strip = p - Vec2::Y * size.y * 0.19;
        self.slab_at(land, strip, size * vec2(0.94, 0.47), 0.82, 0x928368);
        for i in 0..count {
            let x = ((i as f32 + 0.5) / count as f32 - 0.5) * size.x;
            let q = strip + Vec2::X * x;
            let base = point(q, self.surface(q));
            let paint = [0xcf9544, 0x699693, 0xb7613b][(seed + i) % 3];
            land.block(base + Vec3::Y * 2. * u, vec3(4.6, 3.5, 4.) * u, paint);
            land.block(
                base + Vec3::Y * 3.95 * u,
                vec3(5.2, 0.65, 4.7) * u,
                0xe2cca2,
            );
            land.block(
                base + vec3(0., 1.45, 2.1) * u,
                vec3(3., 0.54, 0.5) * u,
                0x43372e,
            );
            for j in [-1., 1.] {
                let flower = bank + Vec2::X * (x + j * 2.2 * u);
                let h = point(flower, self.surface(flower));
                land.taper(h, 2.3 * u, 1.6 * u, 1.9 * u, 6, 0x677832);
                land.taper(
                    h + Vec3::Y * 1.9 * u,
                    1.6 * u,
                    0.8 * u,
                    0.64 * u,
                    6,
                    if j > 0. { 0xd89347 } else { 0xb96658 },
                );
            }
        }
    }

    pub(super) fn kitchen_garden(
        &self,
        land: &mut Batch,
        p: Vec2,
        size: Vec2,
        seed: usize,
        pool: bool,
    ) {
        let u = self.scale.recip();
        let winter = self.id == 3;
        let path = match self.id {
            3 => 0x788793,
            4 => 0xb19b78,
            _ => 0x8b7959,
        };
        self.slab_at(land, p, size, 0.78, path);
        if pool {
            // A dipping pool for watering cans, flanked by four beds.
            let span = (size - vec2(11., 5.) * u) * 0.5;
            let flower = [0xb2574b, 0xd59a47, 0xac6d77][seed % 3];
            for x in [-1., 1.] {
                for z in [-1., 1.] {
                    let bed = p + vec2(x, z) * (size * 0.5 - span * 0.5 - u);
                    self.slab_at(land, bed, span, 0.82, 0x3c522e);
                    self.slab_at(land, bed, span - 2.6 * u, 1.03, flower);
                }
            }
            let base = point(p, self.surface(p));
            land.taper(base, 3.7 * u, 4. * u, 1.8 * u, 10, 0xc4ad8b);
            land.taper(
                base + Vec3::Y * 1.8 * u,
                3.1 * u,
                3.1 * u,
                0.08 * u,
                10,
                0x467374,
            );
            return;
        }

        // Timber-framed cold beds, some still under glass. Individual
        // panes follow the ground so the ends never float on a slope.
        let pitch = if winter { 11. } else { 7.5 };
        let count = (size.x / (pitch * u)).floor().clamp(1., 6.) as usize;
        let pitch = size.x / count as f32;
        for i in 0..count {
            let q = p + Vec2::X * ((i as f32 + 0.5) * pitch - size.x * 0.5);
            let span = vec2(pitch - 1.5 * u, size.y - 3. * u);
            self.slab_at(land, q, span, 0.82, 0x574132);
            let half = span * 0.5 - 0.6 * u;
            if !winter && (i + seed) % 3 != 1 {
                let leaf = [0x526632, 0x809041, 0x647947][(i + seed / 3) % 3];
                self.slab_at(land, q, half * 2., 1., leaf);
                self.slab_at(land, q, vec2(0.7 * u, half.y * 2.), 1.1, 0x3e542e);
                continue;
            }
            let rib = |x, z| {
                let at = q + vec2(x, z) * half;
                point(at, self.surface(at) + (2.1 - x * 0.9) * u)
            };
            for j in 0..4 {
                let a = j as f32 * 0.5 - 1.;
                let b = a + 0.46;
                let glass = if winter {
                    [0x476478, 0x52777e, 0x598087, 0xbdcdd4][(seed + i + j) % 4]
                } else {
                    [0x719291, 0x91afa9, 0x65878b][(seed + j) % 3]
                };
                land.quad(rib(-1., a), rib(-1., b), rib(1., b), rib(1., a), glass);
            }
            for sign in [-1., 1.] {
                let a = rib(sign, -sign);
                let b = rib(sign, sign);
                let down = Vec3::Y * 3. * u;
                land.quad(a, a - down, b - down, b, 0x886246);
            }
        }
    }
}
