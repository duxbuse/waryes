use super::*;

impl Site {
    pub(super) fn receiving_office(
        &self,
        g: &mut Geometry,
        x: f32,
        half: f32,
        front: f32,
        detail: bool,
    ) {
        let w = half * 0.88;
        let d = self.d * 0.91;
        let h = self.h * 0.83;
        let cap = mix(self.roof, COPPER, 0.38);
        if !detail {
            self.block(&mut g.land, [x - w, self.base, front], [x + w, h, d], STONE);
            self.block(
                &mut g.land,
                [x - w - 0.5, h, front],
                [x + w + 0.5, h + 0.9, d + 0.5],
                cap,
            );
            return;
        }
        for i in [-1., 0., 1.] {
            let centre = self.at(x + w * 0.60 * i, h - 2.4, d + 0.12);
            self.pane(&mut g.land, centre, w * 0.51, 2.8, GLASS);
        }
        self.pane(&mut g.land, self.at(x, 2., d + 0.12), 3.1, 4., IRON);
        let plant = self.at(x - w * 0.43, h + 1.6, (d + front) * 0.5);
        g.land
            .block(plant, Vec3::new(3., 1.5, 3.) * self.metre, IRON);
        g.land.taper(
            plant + Vec3::Y * (0.75 * self.metre),
            1.4 * self.metre,
            1.2 * self.metre,
            self.metre,
            8,
            STONE,
        );
    }

    // Glazed monitors run across the span in pairs on the packing hall,
    // along the ridge in a single high strip on the taller machine shop.
    pub(super) fn monitor_roof(&self, land: &mut Batch, front: f32) {
        let (w, d, h) = (self.w, self.d, self.h);
        let steel = mix(self.roof, 0x747981, 0.27);
        self.block(land, [-w, h, -d], [w, h + 0.8, front], tint(steel, 0.72));
        let centre = (front - d) * 0.5;
        let mut lantern = |x: f32, z: f32, a: f32, b: f32, high: f32| {
            self.block(
                land,
                [x - a, h + 0.8, z - b],
                [x + a, h + high, z + b],
                GLASS,
            );
            self.block(
                land,
                [x - a - 0.7, h + high, z - b - 0.7],
                [x + a + 0.7, h + high + 0.85, z + b + 0.7],
                tint(steel, 1.31),
            );
        };
        if self.variant % 8 == 5 {
            for sign in [-1., 1.] {
                lantern(sign * w * 0.44, centre, w * 0.24, d * 0.53, 5.);
            }
        } else {
            lantern(0., centre - d * 0.15, w * 0.81, d * 0.27, 7.);
        }
    }
}
