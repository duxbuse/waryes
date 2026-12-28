//! Command-scale architecture. Each landmark uses its one rules footprint.
use super::*;
use isle_rules::maps::LandmarkKind::{self, *};

const SHALE: u32 = 0x3f4349;
const STONE: u32 = 0x97897a;
const ASHLAR: u32 = 0xc4b59a;
const COPPER: u32 = 0x45877d;
const GLASS: u32 = 0x264454;
const BRASS: u32 = 0xe1ad5e;
const RUST: u32 = 0xa64c32;
const STEEL: u32 = 0x596d79;
const BONE: u32 = 0xe4ded0;
const LIGHT: u32 = 0xff9c51;

pub(super) fn draw(
    geo: &mut Geometry,
    kind: LandmarkKind,
    centre: Vec2,
    half: Vec2,
    base: f32,
    height: f32,
    board: usize,
) {
    let site = Site {
        origin: point(centre, base),
        along: if half.y > half.x { -Vec3::Z } else { Vec3::X } * half.max_element(),
        across: if half.y > half.x { Vec3::X } else { Vec3::Z } * half.min_element(),
        height,
        board,
        variant: woods::pattern((centre * 200.).round().as_ivec2()) as usize,
    };
    let start = geo.land.points.len();
    // The rules base is the high corner. Extend the plinth into the slope.
    let footing = match kind {
        Nave | BellTower | Keep | Bastion | Wall | SignalTower | Spire => 0x70685d,
        _ => 0x626366,
    };
    geo.land.block(
        point(centre, base - 0.10 + height * 0.035),
        point(half * 2., 0.20 + height * 0.07),
        footing,
    );
    match kind {
        Nave if board == 1 => site.cathedral(geo),
        Nave => site.nave(geo),
        BellTower | Spire => site.belfry(geo, kind == Spire),
        Keep | Bastion | Wall => site.fort(geo, kind),
        FishHall | MarketHall => site.hall(geo, kind == MarketHall),
        Hangar => site.hangar(geo),
        SignalTower | Lighthouse | ControlTower => site.beacon(geo, kind),
        Terminal => site.terminal(geo),
        Warehouse => site.warehouse(geo),
        Headframe => site.headframe(geo),
        Crusher => site.crusher(geo),
    }
    geo.land.architecture(start, board);
}

// The long side runs from -1 to 1 on local X. Local height 1 is the
// gameplay roof. Rotating the frame keeps all faces wound outwards.
struct Site {
    origin: Vec3,
    along: Vec3,
    across: Vec3,
    height: f32,
    board: usize,
    variant: usize,
}

impl Site {
    fn at(&self, x: f32, y: f32, z: f32) -> Vec3 {
        self.origin + self.along * x + Vec3::Y * (y * self.height) + self.across * z
    }

    fn block(&self, batch: &mut Batch, a: [f32; 3], b: [f32; 3], paint: u32) {
        let [x, y, z] = a;
        let lo = self.at(x, y, z);
        let [x, y, z] = b;
        let hi = self.at(x, y, z);
        batch.block((lo + hi) * 0.5, (hi - lo).abs(), paint);
    }

    // Hipped roofs, curtain walls and tapered machinery use two
    // concentric rings. Rectangles can collapse to a ridge or a point.
    fn hip(&self, land: &mut Batch, xz: [f32; 2], bottom: [f32; 3], top: [f32; 3], paint: u32) {
        let corners = |[w, y, d]: [f32; 3]| {
            [(-1., -1.), (-1., 1.), (1., 1.), (1., -1.)]
                .map(|(x, z)| self.at(xz[0] + x * w, y, xz[1] + z * d))
        };
        let low = corners(bottom);
        let high = corners(top);
        for i in 0..4 {
            let j = (i + 1) % 4;
            land.quad(low[i], low[j], high[j], high[i], paint);
        }
        let [a, b, c, d] = high;
        land.quad(a, b, c, d, paint);
    }

    // Glazing on both long elevations. Face the panes outwards on either side.
    fn windows(
        &self,
        geo: &mut Geometry,
        depth: f32,
        x: [f32; 2],
        y: [f32; 2],
        count: usize,
        width: f32,
    ) {
        let pitch = (x[1] - x[0]) / count as f32;
        for i in 0..count {
            let a = x[0] + (i as f32 + 0.5) * pitch;
            let w = pitch * width * 0.5;
            for sign in [-1., 1.] {
                let l = a - sign * w;
                let r = a + sign * w;
                let lit = (i + self.variant).is_multiple_of(4);
                let (batch, colour) = if lit {
                    (&mut geo.fire, LIGHT)
                } else {
                    (&mut geo.land, GLASS)
                };
                let z = sign * depth;
                batch.quad(
                    self.at(l, y[0], z),
                    self.at(r, y[0], z),
                    self.at(r, y[1], z),
                    self.at(l, y[1], z),
                    colour,
                );
            }
        }
    }

    fn ring(&self, batch: &mut Batch, centre: [f32; 2], y: [f32; 2], radii: [f32; 2], paint: u32) {
        let unit = self.across.length();
        batch.taper(
            self.at(centre[0], y[0], centre[1]),
            radii[0] * unit,
            radii[1] * unit,
            (y[1] - y[0]) * self.height,
            12,
            paint,
        );
    }

    // The cathedral in Cinder Airport keeps its copper vault, lantern and aisles.
    fn cathedral(&self, geo: &mut Geometry) {
        let land = &mut geo.land;
        self.block(land, [-0.94, 0.07, -0.84], [0.94, 0.32, 0.84], ASHLAR);
        self.hip(
            land,
            [0., 0.],
            [0.96, 0.32, 0.88],
            [0.9, 0.54, 0.37],
            0x395f5e,
        );
        self.block(land, [-0.88, 0.31, -0.43], [0.88, 0.72, 0.43], STONE);
        self.hip(
            land,
            [0., 0.],
            [0.92, 0.72, 0.51],
            [0.79, 0.965, 0.],
            COPPER,
        );
        self.block(land, [-0.8, 0.953, -0.03], [0.8, 0.977, 0.03], BRASS);
        self.block(land, [0.13, 0.07, -0.96], [0.52, 0.72, 0.96], ASHLAR);
        self.hip(
            land,
            [0.325, 0.],
            [0.23, 0.72, 1.],
            [0., 0.95, 0.81],
            COPPER,
        );
        self.ring(land, [0.325, 0.], [0.84, 0.975], [0.34, 0.28], 0x395f5e);
        self.ring(land, [0.325, 0.], [0.975, 1.], [0.29, 0.26], BRASS);
        for side in [-1., 1.] {
            for x in [-0.87, -0.62, -0.37, -0.12, 0.13, 0.52, 0.7, 0.88] {
                self.hip(
                    land,
                    [x, side * 0.77],
                    [0.038, 0.07, 0.21],
                    [0.021, 0.57, 0.026],
                    STONE,
                );
            }
        }
        self.windows(geo, 0.44, [-0.87, 0.13], [0.55, 0.69], 8, 0.52);
        self.windows(geo, 0.44, [0.52, 0.88], [0.55, 0.69], 3, 0.52);
        self.windows(geo, 0.97, [0.175, 0.475], [0.24, 0.66], 5, 0.73);
    }

    // A roofed choir survives at one end. The other half has lost the roof,
    // leaving alternating fragments of the aisles and transverse rib arches.
    fn nave(&self, geo: &mut Geometry) {
        let land = &mut geo.land;
        self.block(land, [-0.98, 0.07, -0.88], [0.98, 0.12, 0.88], ASHLAR);
        self.block(land, [-0.93, 0.12, -0.70], [0.94, 0.135, 0.70], 0x56534b);
        self.block(land, [-0.92, 0.13, -0.10], [0.94, 0.14, 0.10], 0xb8a686);
        self.block(land, [-0.95, 0.12, -0.48], [-0.13, 0.72, 0.48], STONE);
        self.hip(
            land,
            [-0.54, 0.],
            [0.45, 0.72, 0.56],
            [0.39, 0.99, 0.],
            SHALE,
        );
        self.block(land, [-0.93, 0.978, -0.026], [-0.15, 1., 0.026], COPPER);
        self.block(land, [-0.78, 0.12, -0.96], [-0.46, 0.55, 0.96], STONE);
        self.hip(
            land,
            [-0.62, 0.],
            [0.19, 0.55, 1.],
            [0., 0.86, 0.95],
            0x524f4e,
        );
        for side in [-1., 1.] {
            self.block(
                land,
                [-0.94, 0.12, side * 0.74],
                [0.97, 0.24, side * 0.86],
                STONE,
            );
            for (i, h) in [0.42, 0.64, 0.47, 0.57, 0.34, 0.28, 0.41, 0.30]
                .into_iter()
                .enumerate()
            {
                let x = -0.895 + i as f32 * 0.253;
                self.hip(
                    land,
                    [x, side * 0.81],
                    [0.046, 0.115, 0.17],
                    [0.03, h, 0.10],
                    ASHLAR,
                );
            }
            // Polygonal half arches, built as short stone voussoirs.
            for (x, ribs) in [(0.04, 5), (0.35, 3), (0.66, 1), (0.89, 2)] {
                self.block(
                    land,
                    [x - 0.032, 0.13, side * 0.36],
                    [x + 0.032, 0.56, side * 0.48],
                    STONE,
                );
                for j in 0..ribs {
                    let p = |s: f32, step: i32, r: f32| {
                        let tilt = step as f32 * std::f32::consts::FRAC_PI_2 / 5.;
                        self.at(
                            x + s * side * 0.032,
                            0.56 + 0.34 * tilt.sin() * r,
                            0.48 * tilt.cos() * side * r,
                        )
                    };
                    let [a, b, c, d] = [
                        p(1., j, 1.),
                        p(1., j, 0.75),
                        p(1., j + 1, 0.75),
                        p(1., j + 1, 1.),
                    ];
                    let [e, f, g, h] = [
                        p(-1., j, 1.),
                        p(-1., j, 0.75),
                        p(-1., j + 1, 0.75),
                        p(-1., j + 1, 1.),
                    ];
                    let paint = if j % 2 == 0 { ASHLAR } else { 0xa99983 };
                    land.quad(a, b, c, d, paint);
                    land.quad(h, g, f, e, paint);
                    land.quad(d, h, e, a, paint);
                    land.quad(b, f, g, c, STONE);
                    if j + 1 == ribs && ribs < 5 {
                        land.quad(c, g, h, d, paint);
                    }
                }
            }
            // Stone from the collapsed vault has fallen into the side aisles.
            for (i, x) in [0.19, 0.43, 0.52, 0.68, 0.81].into_iter().enumerate() {
                let z = side * (0.22 + 0.13 * ((self.variant + i) % 3) as f32);
                self.hip(
                    land,
                    [x, z],
                    [0.041, 0.133, 0.076],
                    [0.022, 0.20 + i as f32 * 0.01, 0.04],
                    STONE,
                );
            }
        }
        self.windows(geo, 0.486, [-0.95, -0.13], [0.42, 0.66], 7, 0.4);
        self.windows(geo, 0.965, [-0.76, -0.48], [0.28, 0.49], 3, 0.45);
    }

    fn belfry(&self, geo: &mut Geometry, cathedral: bool) {
        let land = &mut geo.land;
        let roof = if self.board == 1 { COPPER } else { 0x48525c };
        self.hip(
            land,
            [0., 0.],
            [0.98, 0.07, 0.98],
            [0.68, 0.20, 0.68],
            STONE,
        );
        self.block(land, [-0.63, 0.20, -0.63], [0.63, 0.63, 0.63], 0xaf9c82);
        for y in [0.36, 0.49, 0.62] {
            self.block(land, [-0.72, y, -0.72], [0.72, y + 0.018, 0.72], ASHLAR);
        }
        for x in [-0.65, 0.65] {
            for z in [-0.65, 0.65] {
                let h = if cathedral { 0.70 } else { 0.47 };
                self.hip(land, [x, z], [0.24, 0.11, 0.24], [0.105, h, 0.105], STONE);
                self.hip(land, [x, z], [0.14, h, 0.14], [0., h + 0.14, 0.], roof);
            }
        }
        if cathedral {
            self.ring(land, [0., 0.], [0.638, 0.718], [0.56, 0.47], ASHLAR);
            self.ring(land, [0., 0.], [0.718, 0.974], [0.54, 0.035], roof);
            self.ring(land, [0., 0.], [0.755, 0.768], [0.49, 0.46], BRASS);
        } else {
            self.hip(
                land,
                [0., 0.],
                [0.81, 0.638, 0.81],
                [0.28, 0.825, 0.28],
                roof,
            );
            self.block(land, [-0.24, 0.825, -0.24], [0.24, 0.9, 0.24], SHALE);
            self.hip(land, [0., 0.], [0.35, 0.9, 0.35], [0., 0.984, 0.], COPPER);
        }
        self.ring(land, [0., 0.], [0.96, 1.], [0.05, 0.025], BRASS);
        for sign in [-1., 1.] {
            for z in [-0.24, 0., 0.24] {
                self.block(
                    land,
                    [sign * 0.625, 0.525, z - 0.062],
                    [sign * 0.642, 0.596, z + 0.062],
                    SHALE,
                );
            }
        }
        // A stone rose in the chapel, a brass-rimmed dial on the belfry.
        let radius = self.across.length().min(self.height * 0.5) * 0.178;
        for side in [-1., 1.] {
            let centre = self.at(0., 0.434, side * 0.647);
            let radial = |i: usize| {
                let a = i as f32 * std::f32::consts::TAU / 16.;
                (self.along.normalize() * (a.cos() * side) + Vec3::Y * a.sin()) * radius
            };
            for i in 0..16 {
                let a = radial(i);
                let b = radial(i + 1);
                let paint = if cathedral && i % 2 == 0 {
                    COPPER
                } else {
                    SHALE
                };
                land.tri(centre, centre + a, centre + b, paint);
                land.quad(
                    centre + a,
                    centre + a * 1.23,
                    centre + b * 1.23,
                    centre + b,
                    BRASS,
                );
            }
            if !cathedral {
                let axle = centre + self.across * (side * 0.018);
                for i in [2, 7] {
                    land.tri(
                        axle - radial(i + 4) * 0.12,
                        axle + radial(i) * 0.92,
                        axle + radial(i + 4) * 0.12,
                        BONE,
                    );
                }
            }
        }
        self.windows(geo, 0.647, [-0.4, 0.4], [0.519, 0.596], 3, 0.63);
        self.windows(geo, 0.647, [-0.4, 0.4], [0.249, 0.32], 2, 0.4);
    }

    fn fort(&self, geo: &mut Geometry, kind: LandmarkKind) {
        let land = &mut geo.land;
        let height = match kind {
            Wall => 1.,
            Bastion => 0.84,
            _ => 0.68,
        };
        let wall = [0x786e67, 0x877666, 0x978572][self.variant % 3];
        let slate = [0x633e4b, 0x634f50, 0x3c545e, 0x824b3c][self.variant % 4];
        self.hip(land, [0., 0.], [1., 0.07, 0.99], [0.95, 0.27, 0.85], wall);
        self.block(
            land,
            [-0.95, 0.27, -0.85],
            [0.95, height * 0.78, 0.85],
            STONE,
        );
        self.block(
            land,
            [-0.99, height * 0.78, -0.94],
            [0.99, height * 0.82, 0.94],
            ASHLAR,
        );
        self.block(
            land,
            [-0.96, height * 0.82, -0.8],
            [0.96, height * 0.84, 0.8],
            SHALE,
        );
        let count = if kind == Wall { 13 } else { 7 };
        for s in [-1., 1.] {
            self.block(
                land,
                [-0.99, height * 0.82, s * 0.79],
                [0.99, height * 0.91, s * 0.94],
                wall,
            );
            // Crenels sit on an inset walkway, so they cast separate shadows.
            let pitch = 1.98 / count as f32;
            for i in 0..count {
                let x = -0.99 + i as f32 * pitch;
                self.block(
                    land,
                    [x, height * 0.91, s * 0.79],
                    [x + pitch * 0.62, height, s * 0.94],
                    ASHLAR,
                );
            }
        }
        match kind {
            Keep => {
                // A recessed entrance and raised portcullis between flanking towers.
                for s in [-1., 1.] {
                    self.block(
                        land,
                        [-0.235, 0.082, s * 0.85],
                        [0.235, 0.412, s * 0.97],
                        ASHLAR,
                    );
                    self.block(
                        land,
                        [-0.18, 0.081, s * 0.97],
                        [0.18, 0.38, s * 0.98],
                        0x27242a,
                    );
                    for i in -3..=3 {
                        let x = i as f32 * 0.047;
                        self.block(
                            land,
                            [x - 0.007, 0.24, s * 0.98],
                            [x + 0.007, 0.38, s * 0.99],
                            0x715443,
                        );
                    }
                    let x = s * 0.585;
                    self.block(
                        land,
                        [x - 0.29, 0.535, -0.67],
                        [x + 0.29, 0.765, 0.67],
                        wall,
                    );
                    self.block(
                        land,
                        [x - 0.31, 0.765, -0.73],
                        [x + 0.31, 0.79, 0.73],
                        ASHLAR,
                    );
                    self.hip(land, [x, 0.], [0.33, 0.79, 0.785], [0., 1., 0.33], slate);
                    for side in [-1., 1.] {
                        self.block(
                            land,
                            [x - 0.062, 0.302, side * 0.86],
                            [x + 0.062, 0.51, side * 0.876],
                            slate,
                        );
                        self.block(
                            land,
                            [x - 0.068, 0.471, side * 0.876],
                            [x + 0.068, 0.496, side * 0.885],
                            BRASS,
                        );
                        for edge in [-0.22, 0.22] {
                            self.hip(
                                land,
                                [x + edge, side * 0.87],
                                [0.047, 0.13, 0.119],
                                [0.039, 0.53, 0.04],
                                wall,
                            );
                        }
                    }
                }
                self.hip(
                    land,
                    [0., 0.],
                    [0.36, 0.58, 0.48],
                    [0.3, 0.77, 0.],
                    0x424b57,
                );
                self.windows(geo, 0.677, [-0.83, -0.34], [0.665, 0.728], 3, 0.37);
                self.windows(geo, 0.677, [0.34, 0.83], [0.665, 0.728], 3, 0.37);
            }
            Bastion => {
                for side in [-1., 1.] {
                    self.block(
                        land,
                        [side * 0.82, 0.69, -0.8],
                        [side * 0.95, 0.747, 0.8],
                        wall,
                    );
                    for i in -2..=2 {
                        let z = i as f32 * 0.306;
                        self.block(
                            land,
                            [side * 0.82, 0.747, z - 0.093],
                            [side * 0.95, height, z + 0.093],
                            ASHLAR,
                        );
                    }
                }
                self.ring(land, [0., 0.], [0.69, 0.79], [0.62, 0.57], wall);
                self.ring(land, [0., 0.], [0.79, 1.], [0.67, 0.12], slate);
                self.windows(geo, 0.858, [-0.92, 0.92], [0.42, 0.54], 5, 0.15);
            }
            _ => {
                for x in [-0.85, -0.25, 0.42, 0.87] {
                    self.hip(land, [x, 0.], [0.032, 0.10, 1.], [0.027, 0.74, 0.89], wall);
                }
                self.windows(geo, 0.86, [-0.87, 0.87], [0.53, 0.68], 7, 0.085);
            }
        }
    }

    fn beacon(&self, geo: &mut Geometry, kind: LandmarkKind) {
        let land = &mut geo.land;
        let middle = [0., 0.];
        match kind {
            Lighthouse => {
                self.ring(land, middle, [0.07, 0.18], [0.95, 0.78], SHALE);
                self.ring(land, middle, [0.18, 0.4], [0.75, 0.616], BONE);
                self.ring(land, middle, [0.4, 0.575], [0.616, 0.51], 0xb4372b);
                self.ring(land, middle, [0.575, 0.735], [0.51, 0.41], BONE);
                self.ring(land, middle, [0.735, 0.78], [0.68, 0.68], SHALE);
                self.ring(land, middle, [0.78, 0.925], [0.41, 0.41], 0xf1ce78);
                for i in 0..8 {
                    let angle = i as f32 * std::f32::consts::FRAC_PI_4;
                    let offset = Vec2::from_angle(angle) * 0.41;
                    self.block(
                        land,
                        [offset.x - 0.028, 0.78, offset.y - 0.028],
                        [offset.x + 0.028, 0.927, offset.y + 0.028],
                        SHALE,
                    );
                }
                self.ring(land, middle, [0.925, 0.95], [0.52, 0.51], SHALE);
                self.ring(land, middle, [0.95, 1.], [0.51, 0.09], RUST);
            }
            ControlTower => {
                self.block(land, [-0.93, 0.07, -0.92], [0.93, 0.21, 0.92], 0xbcbcb2);
                self.block(land, [-0.95, 0.21, -0.96], [0.95, 0.23, 0.96], STEEL);
                self.hip(land, middle, [0.51, 0.23, 0.5], [0.37, 0.77, 0.37], BONE);
                self.block(land, [-0.16, 0.23, -0.52], [0.16, 0.78, 0.52], 0x405966);
                self.ring(land, middle, [0.713, 0.82], [0.43, 0.86], STEEL);
                self.ring(land, middle, [0.82, 0.849], [0.97, 0.97], BRASS);
                self.ring(land, middle, [0.849, 0.948], [0.69, 0.88], GLASS);
                self.ring(land, middle, [0.948, 0.978], [0.96, 0.94], BONE);
                self.ring(land, middle, [0.978, 1.], [0.77, 0.77], SHALE);
                self.windows(geo, 0.53, [-0.145, 0.145], [0.61, 0.646], 2, 0.60);
                self.windows(geo, 0.929, [-0.85, 0.85], [0.14, 0.176], 8, 0.68);
            }
            _ => {
                self.hip(land, middle, [1., 0.07, 1.], [0.65, 0.625, 0.65], STONE);
                self.block(land, [-0.85, 0.332, -0.85], [0.85, 0.357, 0.85], ASHLAR);
                self.block(land, [-0.75, 0.506, -0.75], [0.75, 0.528, 0.75], ASHLAR);
                for side in [-1., 1.] {
                    self.block(
                        land,
                        [-0.19, 0.07, side * 0.902],
                        [0.19, 0.26, side * 0.998],
                        SHALE,
                    );
                    self.block(
                        land,
                        [-0.24, 0.25, side * 0.89],
                        [0.24, 0.274, side],
                        ASHLAR,
                    );
                    for x in [-0.27, 0.27] {
                        self.block(
                            land,
                            [x - 0.044, 0.404, side * 0.73],
                            [x + 0.044, 0.466, side * 0.794],
                            SHALE,
                        );
                    }
                }
                self.block(land, [-0.92, 0.625, -0.92], [0.92, 0.665, 0.92], ASHLAR);
                self.block(land, [-0.78, 0.665, -0.78], [0.78, 0.79, 0.78], 0x51404a);
                self.hip(
                    land,
                    middle,
                    [0.975, 0.79, 0.975],
                    [0.40, 0.915, 0.4],
                    0x823d43,
                );
                self.ring(land, middle, [0.915, 0.955], [0.38, 0.25], BRASS);
                self.ring(&mut geo.fire, middle, [0.955, 1.], [0.215, 0.05], LIGHT);
                self.windows(geo, 0.798, [-0.64, 0.64], [0.69, 0.766], 3, 0.46);
            }
        }
    }

    fn hall(&self, geo: &mut Geometry, market: bool) {
        let land = &mut geo.land;
        let (roof, canvas, wall) = if market {
            let tile = [0x9b4338, 0x6a514a, 0x9e6746, 0x4e6267][self.variant % 4];
            let fabric = [BRASS, 0x98463a, 0x698873][self.variant % 3];
            (tile, fabric, 0xc4a780)
        } else {
            let steel = [0x457373, 0x658788, 0x536873][self.variant % 3];
            (steel, 0x628594, 0x938a7c)
        };
        self.block(land, [-0.975, 0.07, -0.68], [0.975, 0.58, 0.68], wall);
        self.hip(land, [0., 0.], [1., 0.58, 0.79], [0.84, 0.96, 0.], roof);
        self.block(land, [-0.85, 0.94, -0.04], [0.85, 1., 0.04], BONE);
        for sign in [-1., 1.] {
            // Cloth canopies rise from the arcades on the civic hall.
            // The fish market has much deeper, continuous loading eaves.
            for i in 0..10 {
                let x = -0.965 + i as f32 * 0.193;
                let hue = if market && i % 2 == 0 { BONE } else { canvas };
                let high = self.at(x, 0.53, sign * 0.665);
                let low = self.at(x, 0.425, sign * 0.96);
                let dx = self.along * 0.193;
                if sign > 0. {
                    land.quad(high, low, low + dx, high + dx, hue);
                } else {
                    land.quad(high, high + dx, low + dx, low, hue);
                }
                self.block(
                    land,
                    [x, 0.375, sign * 0.947],
                    [x + 0.193, 0.426, sign * 0.969],
                    hue,
                );
                if i % 2 == 0 {
                    self.block(
                        land,
                        [x, 0.07, sign * 0.9],
                        [x + 0.029, 0.45, sign * 0.94],
                        SHALE,
                    );
                }
            }
        }
        if market && self.variant.is_multiple_of(2) {
            // A louvred ridge lights the longer arcades.
            self.block(land, [-0.57, 0.82, -0.28], [0.57, 0.93, 0.28], GLASS);
            self.hip(
                land,
                [0., 0.],
                [0.60, 0.93, 0.32],
                [0.55, 0.994, 0.05],
                COPPER,
            );
        } else {
            for x in [-0.64, -0.27, 0.10, 0.47] {
                for sign in [-1., 1.] {
                    let p =
                        |a: f32, z: f32| self.at(x + 0.17 * a, 0.972 - 0.38 * z / 0.79, z * sign);
                    let side = if sign > 0. { 0. } else { 1. };
                    land.quad(
                        p(side, 0.21),
                        p(side, 0.50),
                        p(1. - side, 0.50),
                        p(1. - side, 0.21),
                        GLASS,
                    );
                }
            }
        }
        self.windows(
            geo,
            0.69,
            [-0.91, 0.91],
            [0.11, 0.43],
            if market { 9 } else { 6 },
            0.72,
        );
    }

    // The engine works and airframe shop face the two turbine gantries.
    // Roof monitors span the workshops, leaving both doors unobstructed.
    fn service_hangar(&self, geo: &mut Geometry, maintenance: bool) {
        let east = self.origin.x > 0.;
        let (wall, roof, trim) = match (maintenance, east) {
            (true, false) => (0x675456, 0xa14d36, 0xebac4e),
            (true, true) => (0x445864, 0x356967, 0xcbd4be),
            (false, false) => (0x465466, 0x556678, 0xe6c693),
            (false, true) => (0x655f51, 0x8c8c78, 0xae4426),
        };
        let land = &mut geo.land;
        self.block(land, [-0.99, 0.07, -0.96], [0.99, 0.64, 0.96], wall);
        if maintenance {
            self.block(land, [-1., 0.64, -1.], [1., 0.73, 1.], roof);
            let count = if east { 3 } else { 2 };
            let half = 0.86 / count as f32;
            for i in 0..count {
                let z = -0.86 + (2 * i + 1) as f32 * half;
                self.hip(
                    land,
                    [0., z],
                    [0.982, 0.728, half],
                    [0.87, 0.89, half * 0.39],
                    tint(roof, 1.25),
                );
                self.block(
                    land,
                    [-0.859, 0.88, z - half * 0.39],
                    [0.859, 0.975, z + half * 0.39],
                    GLASS,
                );
                self.block(
                    land,
                    [-0.89, 0.975, z - half * 0.46],
                    [0.89, 1., z + half * 0.46],
                    BONE,
                );
                for x in [-0.62, -0.31, 0., 0.31, 0.62] {
                    self.block(
                        land,
                        [x - 0.014, 0.885, z - half * 0.405],
                        [x + 0.014, 0.974, z + half * 0.405],
                        STEEL,
                    );
                }
            }
        } else {
            // Light flight sheds have paired gables and a recessed valley.
            for x in [-0.5, 0.5] {
                self.hip(land, [x, 0.], [0.5, 0.638, 1.], [0.068, 0.97, 0.92], roof);
                self.block(land, [x - 0.056, 0.97, -0.91], [x + 0.056, 1., 0.91], trim);
            }
        }
        for sign in [-1., 1.] {
            let z = |a: f32| a * sign;
            self.block(
                land,
                [-0.91, 0.07, z(0.96)],
                [0.91, 0.57, z(0.975)],
                0x282e35,
            );
            self.block(land, [-0.986, 0.547, z(0.963)], [0.986, 0.634, z(1.)], trim);
            // Telescoping door leaves gathered at the jambs on the working side.
            for side in [-1., 1.] {
                let gap = if sign > 0. && maintenance {
                    0.42
                } else {
                    0.013
                };
                for i in 0..3 {
                    let step = (0.90 - gap) / 3.;
                    let x = gap + i as f32 * step;
                    self.block(
                        land,
                        [side * x, 0.075, z(0.975)],
                        [side * (x + step - 0.016), 0.54, z(0.99)],
                        STEEL,
                    );
                }
            }
        }
        self.windows(geo, 0.996, [-0.89, 0.89], [0.409, 0.474], 14, 0.78);
    }

    fn hangar(&self, geo: &mut Geometry) {
        let stand = (self.origin.x.abs() * water::METRES).round() as i32;
        if self.board == 1 && matches!(stand, 430 | 970) {
            self.service_hangar(geo, stand == 970);
            return;
        }
        let land = &mut geo.land;
        // Bays up to 120 m wide are hardened shelters. A deep concrete collar
        // surrounds their blast doors in place of the glazed sliding panels.
        let shelter = self.along.length() <= 0.30;
        let paint = if shelter {
            0x62664a
        } else {
            [0x737c78, 0x636e71, 0x646d5d, 0x80776a][self.variant % 4]
        };
        let accent = [BRASS, 0xd75c35, BONE][self.variant % 3];
        self.block(land, [-0.994, 0.07, -0.968], [0.994, 0.606, 0.968], paint);
        // Barrel vault runs towards the apron. End caps, expansion seams,
        // skylights and the bay number follow its curved cross section.
        let crown = |x: f32| 0.965 - x * x * 0.368;
        for i in -8..8 {
            let x = i as f32 / 8.;
            let next = x + 0.125;
            let (y, h) = (crown(x), crown(next));
            let hue = if i % 2 == 0 { paint } else { tint(paint, 1.08) };
            let top = |x: f32, z: f32, lift: f32| self.at(x, crown(x) + lift, z);
            let sheet = |batch: &mut Batch, z0: f32, z1: f32, lift: f32, colour: u32| {
                batch.quad(
                    top(x, z0, lift),
                    top(x, z1, lift),
                    top(next, z1, lift),
                    top(next, z0, lift),
                    colour,
                );
            };
            sheet(land, -1., 1., 0., hue);
            for z in [-0.97, -0.49, -0.015, 0.46, 0.94] {
                sheet(land, z, z + 0.032, 0.009, tint(paint, 1.36));
            }
            for sign in [-1., 1.] {
                let z = sign * 0.99;
                let mut pts = [
                    self.at(x, 0.574, z),
                    self.at(next, 0.574, z),
                    self.at(next, h, z),
                    self.at(x, y, z),
                ];
                if sign < 0. {
                    pts.reverse();
                }
                let [a, b, c, d] = pts;
                land.quad(a, b, c, d, 0xaaa99f);
            }
            if !shelter && matches!(i, -5 | -4 | 3 | 4) {
                for z in [-0.84, -0.36, 0.11, 0.58] {
                    sheet(land, z, z + 0.26, 0.011, GLASS);
                }
            }
        }
        self.block(
            land,
            [-0.055, 0.954, -0.985],
            [0.055, 1., 0.985],
            tint(paint, 1.25),
        );
        if shelter {
            for s in [-1., 1.] {
                for x in [-0.815, 0.815] {
                    self.hip(
                        land,
                        [x, 0.],
                        [0.18, 0.07, 1.],
                        [0.122, 0.648, 1.],
                        0x8b897c,
                    );
                }
                self.block(
                    land,
                    [-0.716, 0.577, 0.955 * s],
                    [0.716, 0.652, s],
                    0xaaa899,
                );
                self.block(
                    land,
                    [-0.656, 0.07, 0.96 * s],
                    [0.656, 0.575, 0.982 * s],
                    SHALE,
                );
                for left in [-0.634, 0.012] {
                    self.block(
                        land,
                        [left, 0.082, 0.982 * s],
                        [left + 0.622, 0.561, 0.988 * s],
                        0x535d50,
                    );
                    self.block(
                        land,
                        [left, 0.395, 0.988 * s],
                        [left + 0.622, 0.431, 0.994 * s],
                        accent,
                    );
                }
            }
            return;
        }
        for s in [-1., 1.] {
            self.block(
                land,
                [-0.91, 0.07, 0.963 * s],
                [0.91, 0.552, 0.983 * s],
                SHALE,
            );
            self.block(land, [-0.994, 0.537, 0.965 * s], [0.994, 0.588, s], accent);
            for i in 0..8 {
                let x = -0.903 + i as f32 * 0.226;
                let c = if i % 2 == 0 { STEEL } else { 0x677f8c };
                self.block(land, [x, 0.08, 0.981 * s], [x + 0.215, 0.522, 0.991 * s], c);
            }
        }
        // Stencilled single-digit identifiers on the left shoulder of the vault.
        // Each stroke stays between the seams and follows the roof slope.
        // Each 250 m bay along the apron has a different final digit.
        let bay = ((self.origin.x + 50.) * 0.8) as usize;
        let digit = [0x3f, 0x06, 0x5b, 0x4f, 0x66, 0x6d, 0x7d, 0x07, 0x7f, 0x6f][bay % 10];
        let strokes = [
            [-0.91, -0.86, -0.715, -0.82],
            [-0.755, -0.82, -0.715, -0.707],
            [-0.755, -0.67, -0.715, -0.56],
            [-0.91, -0.56, -0.715, -0.52],
            [-0.91, -0.67, -0.87, -0.56],
            [-0.91, -0.82, -0.87, -0.707],
            [-0.91, -0.707, -0.715, -0.67],
        ];
        for (i, [l, a, r, b]) in strokes.into_iter().enumerate() {
            if digit & (1 << i) != 0 {
                let p = |x, z| self.at(x, crown(x) + 0.012, z);
                land.quad(p(l, a), p(l, b), p(r, b), p(r, a), 0xddd6b5);
            }
        }
        self.windows(geo, 0.997, [-0.906, 0.906], [0.355, 0.412], 16, 0.77);
    }

    fn terminal(&self, geo: &mut Geometry) {
        let land = &mut geo.land;
        // Glazed departure gallery with a projecting roof and snow sheds.
        let paint = if self.board == 3 { 0x984d3e } else { STEEL };
        self.block(land, [-0.96, 0.07, -0.78], [0.96, 0.61, 0.78], paint);
        self.block(land, [-0.99, 0.35, -0.97], [0.99, 0.40, 0.97], BONE);
        self.block(land, [-0.99, 0.59, -0.995], [0.99, 0.625, 0.995], SHALE);
        self.hip(
            land,
            [0., 0.],
            [0.99, 0.625, 0.995],
            [0.91, 0.86, 0.31],
            0x99adb7,
        );
        self.block(land, [-0.70, 0.85, -0.32], [0.70, 0.932, 0.32], GLASS);
        self.block(land, [-0.72, 0.932, -0.38], [0.72, 0.99, 0.38], 0xb1c2c9);
        // A ridge skylight with transverse mullions, flanked by ventilators.
        let bays = if self.variant.is_multiple_of(2) { 6 } else { 4 };
        let pitch = 1.26 / bays as f32;
        for i in 0..bays {
            let x = -0.63 + i as f32 * pitch;
            let p = |x, z| self.at(x, 1., z);
            let right = x + pitch * 0.92;
            land.quad(
                p(x, -0.24),
                p(x, 0.24),
                p(right, 0.24),
                p(right, -0.24),
                GLASS,
            );
        }
        for x in [-0.825, 0.825] {
            self.block(
                land,
                [x - 0.054, 0.854, -0.32],
                [x + 0.054, 0.925, 0.32],
                STEEL,
            );
            for z in [-0.15, 0.15] {
                self.ring(land, [x, z], [0.925, 0.944], [0.105, 0.105], SHALE);
            }
        }
        for x in [-0.85, -0.4, 0.4, 0.85] {
            self.block(
                land,
                [x - 0.022, 0.09, -0.88],
                [x + 0.022, 0.714, 0.88],
                BONE,
            );
            self.block(
                land,
                [x - 0.041, 0.07, -0.92],
                [x + 0.041, 0.26, 0.92],
                STEEL,
            );
        }
        self.windows(geo, 0.79, [-0.92, 0.92], [0.431, 0.565], 20, 0.89);
        self.windows(geo, 0.79, [-0.36, 0.36], [0.09, 0.303], 6, 0.86);
    }

    fn warehouse(&self, geo: &mut Geometry) {
        let land = &mut geo.land;
        let metal = [0x656f75, 0x775a4d, 0x5e7f7f, 0x82786c][self.variant % 4];
        let roof = if self.board == 3 { 0xbcc8cb } else { metal };
        let wall = if self.board == 2 {
            0x885141
        } else {
            tint(metal, 0.73)
        };
        self.block(land, [-0.965, 0.07, -0.92], [0.965, 0.658, 0.92], wall);
        let bays = 1 + self.variant % 3;
        let w = 1. / bays as f32;
        for i in 0..bays {
            let x = -1. + w * (1. + 2. * i as f32);
            self.hip(land, [x, 0.], [w, 0.658, 1.], [0., 1., 0.99], roof);
            for j in [-0.60, 0., 0.60] {
                for sign in [-1., 1.] {
                    let p =
                        |a: f32, z: f32| self.at(x + sign * w * a, 1.011 - 0.342 * a, j + sign * z);
                    land.quad(
                        p(0.26, -0.14),
                        p(0.26, 0.14),
                        p(0.71, 0.14),
                        p(0.71, -0.14),
                        GLASS,
                    );
                }
            }
        }
        for s in [-1., 1.] {
            self.block(land, [-0.945, 0.462, 0.92 * s], [0.945, 0.502, s], BRASS);
            for x in [-0.71, -0.24, 0.24, 0.71] {
                self.block(
                    land,
                    [x - 0.177, 0.07, 0.92 * s],
                    [x + 0.177, 0.443, 0.94 * s],
                    0x434c56,
                );
                self.block(
                    land,
                    [x - 0.154, 0.08, 0.94 * s],
                    [x + 0.154, 0.405, 0.957 * s],
                    metal,
                );
            }
        }
        self.windows(geo, 0.929, [-0.94, 0.94], [0.54, 0.618], 10, 0.65);
    }

    // A steel girder between two nodes of a trestle, with a rectangular
    // section extruded in local Z. The long faces stay normal to the beam.
    fn girder(&self, land: &mut Batch, a: [f32; 2], b: [f32; 2], z: f32, width: f32, colour: u32) {
        let p = self.at(a[0], a[1], z);
        let q = self.at(b[0], b[1], z);
        let depth = self.across * width;
        let rib = (q - p).cross(depth).normalize() * depth.length();
        let ring = [rib + depth, rib - depth, -rib - depth, -rib + depth];
        for i in 0..4 {
            let l = ring[i];
            let r = ring[(i + 1) % 4];
            land.quad(p + l, p + r, q + r, q + l, colour);
        }
    }

    fn headframe(&self, geo: &mut Geometry) {
        let land = &mut geo.land;
        self.block(land, [-0.9, 0.07, -0.84], [0.88, 0.254, 0.84], 0x714a39);
        self.hip(
            land,
            [0., 0.],
            [0.93, 0.254, 0.88],
            [0.67, 0.345, 0.4],
            STEEL,
        );
        // Braced legs support the elevated winding room above the shaft.
        for z in [-0.48, 0.48] {
            for sign in [-1., 1.] {
                self.girder(
                    land,
                    [sign * 0.84, 0.23],
                    [sign * 0.22, 0.834],
                    z,
                    0.073,
                    RUST,
                );
                self.girder(
                    land,
                    [sign * 0.69, 0.372],
                    [-sign * 0.31, 0.75],
                    z,
                    0.028,
                    BRASS,
                );
                self.girder(
                    land,
                    [sign * 0.11, 0.31],
                    [sign * 0.11, 0.85],
                    z,
                    0.046,
                    SHALE,
                );
            }
        }
        self.block(land, [-0.52, 0.76, -0.81], [0.52, 0.816, 0.81], BRASS);
        self.block(land, [-0.38, 0.816, -0.68], [0.38, 0.951, 0.68], RUST);
        self.hip(land, [0., 0.], [0.436, 0.951, 0.73], [0.39, 1., 0.], STEEL);
        self.windows(geo, 0.688, [-0.30, 0.30], [0.873, 0.922], 4, 0.72);
        self.windows(geo, 0.847, [-0.8, 0.8], [0.148, 0.21], 8, 0.69);
    }

    fn crusher(&self, geo: &mut Geometry) {
        let land = &mut geo.land;
        self.block(land, [-0.98, 0.07, -0.87], [0.94, 0.209, 0.87], 0x5e4e46);
        self.block(land, [-0.84, 0.209, -0.58], [-0.24, 0.75, 0.58], 0x804337);
        // Lipped hopper with a dark mouth and the belt down to the ore bins.
        self.hip(
            land,
            [-0.54, 0.],
            [0.264, 0.67, 0.52],
            [0.421, 0.936, 0.91],
            RUST,
        );
        self.block(land, [-0.98, 0.934, -0.96], [-0.1, 0.98, 0.96], BRASS);
        self.block(land, [-0.9, 0.98, -0.82], [-0.18, 0.986, 0.82], SHALE);
        self.block(land, [-0.85, 0.986, -0.77], [-0.23, 1., 0.77], 0x382e2a);
        for z in [-0.456, 0.456] {
            let at = [0.66, z];
            self.ring(land, at, [0.21, 0.34], [0.21, 0.42], SHALE);
            self.ring(land, at, [0.34, 0.54], [0.42, 0.42], 0xab7352);
            self.ring(land, at, [0.54, 0.65], [0.45, 0.048], STEEL);
        }
        self.girder(land, [-0.24, 0.57], [0.72, 0.43], 0., 0.119, SHALE);
        for z in [-0.137, 0.137] {
            self.girder(land, [-0.24, 0.63], [0.72, 0.49], z, 0.033, BRASS);
        }
        self.windows(geo, 0.59, [-0.8, -0.31], [0.447, 0.537], 4, 0.7);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_abbey_has_a_collapsed_nave_roof() {
        for board in [0, 1] {
            let mut geo = Geometry::default();
            draw(&mut geo, Nave, Vec2::ZERO, vec2(0.4, 0.18), 0., 1., board);
            let vaulted = geo.land.points.iter().any(|p| p[0] > 0.28 && p[1] > 0.95);
            assert_eq!(vaulted, board == 1);
        }
    }

    #[test]
    fn maintenance_bays_have_wide_monitor_roofs_above_the_engine_gantries() {
        for x in [-970., 970.] {
            let mut g = Geometry::default();
            let p = vec2(x, 1360.) / water::METRES;
            let half = vec2(71., 54.) / 200.;
            draw(&mut g, Hangar, p, half, 0., 0.16, 1);
            let mut monitor = false;
            for &v in &g.land.points {
                let point = Vec3::from(v);
                let delta = (point.xz() - p).abs() / half;
                assert!(delta.max_element() < 1.001 && point.y <= 0.1601);
                monitor |= point.y >= 0.159 && delta.x > 0.6;
            }
            assert!(monitor);
        }
    }

    #[test]
    fn hardened_shelters_omit_the_cargo_hangars_skylights() {
        let mut shelter = Geometry::default();
        let mut cargo = Geometry::default();
        for (geo, width) in [(&mut shelter, 112.), (&mut cargo, 164.)] {
            draw(
                geo,
                Hangar,
                Vec2::ZERO,
                vec2(width, 80.) / 400.,
                0.,
                0.18,
                1,
            );
        }
        let glass =
            Color::srgb_u8((GLASS >> 16) as u8, (GLASS >> 8) as u8, GLASS as u8).to_linear();
        let skylights = |roof: &Batch| {
            roof.points.iter().zip(&roof.colors).any(|(point, colour)| {
                point[1] > 0.18 * 0.65 && colour[..3] == [glass.red, glass.green, glass.blue]
            })
        };
        assert!(!skylights(&shelter.land));
        assert!(skylights(&cargo.land));
        assert!(shelter.fire.points.is_empty());
        assert!(!cargo.fire.points.is_empty());
    }

    #[test]
    fn landmarks_fit_their_playable_roofs_in_both_orientations() {
        let centre = vec2(12.4, -2.45);
        let base = 0.77;
        let height = 0.22;
        let kinds = [
            Nave,
            BellTower,
            FishHall,
            Keep,
            Bastion,
            Wall,
            SignalTower,
            Spire,
            MarketHall,
            Hangar,
            ControlTower,
            Terminal,
            Warehouse,
            Lighthouse,
            Headframe,
            Crusher,
        ];
        for half in [vec2(0.24, 0.10), vec2(0.10, 0.24)] {
            for kind in kinds {
                let mut geo = Geometry::default();
                draw(&mut geo, kind, centre, half, base, height, 1);
                let mut lo = Vec3::splat(f32::INFINITY);
                let mut hi = Vec3::splat(f32::NEG_INFINITY);
                for &vertex in geo.land.points.iter().chain(&geo.fire.points) {
                    let p = Vec3::from(vertex);
                    assert!(p.is_finite());
                    lo = lo.min(p);
                    hi = hi.max(p);
                }
                assert!(lo.xz().abs_diff_eq(centre - half, 1e-5), "{kind:?}");
                assert!(
                    hi.abs_diff_eq(point(centre + half, base + height), 1e-5),
                    "{kind:?}"
                );
                assert!(lo.y < base, "{kind:?}");
            }
        }
    }
}
