import { expect, it } from 'vitest';
import { Gait } from '../../src/game/rendering/Gait';
import { getUnitModelGeometry } from '../../src/game/units/unitModelGeometry';
import { resolveUnitModelProfile } from '../../src/game/units/unitModelProfiles';

it('plants the supporting foot during travel and stops uploading settled poses', () => {
  const { legs } = getUnitModelGeometry(resolveUnitModelProfile({ category: 'INF', unitDataId: 'sdf_trooper' }));
  const gait = new Gait(legs, 1, false);
  const footZ = (phase: number, run: number) => {
    gait.pose(0, phase, 1, run);
    return legs[0]!.ankle[1] + gait.data[7]! + phase * gait.stride(run);
  };
  for (const run of [0, 1]) expect(footZ(0, run)).toBeCloseTo(footZ(0.23, run));
  gait.pose(0, 0, 0, 0);
  gait.commit();
  const version = gait.texture.version;
  gait.pose(0, 0, 0, 0);
  gait.commit();
  expect(gait.texture.version).toBe(version);
  gait.dispose();
});

it.each(['sdf_trooper', 'vanguard_infantry', 'sdf_scout_walker', 'vanguard_iron_walker_assault', 'vanguard_exo_armor_shock'])(
  'keeps the feet and leg joints connected through every stride of %s', unitDataId => {
    const profile = resolveUnitModelProfile({ category: '', unitDataId });
    const { legs } = getUnitModelGeometry(profile);
    const gait = new Gait(legs, 2, profile.shape.startsWith('walker-'));
    const transform = (joint: number, [y, z]: readonly number[]) => {
      const i = 4 * joint;
      const [c,s,dy,dz] = gait.data.slice(i, i + 4);
      return [c*y - s*z + dy, s*y + c*z + dz];
    };
    const check = (a: number[], b: number[]) => a.forEach((v, i) => expect(v).toBeCloseTo(b[i], 4));
    gait.pose(0, 0, 0, 0);
    for (let i = 0; i < gait.width; i++) check(transform(i, [1, 1]), [1, 1]);
    for (const run of [0, 1]) {
      const lifts = [0, 0];
      for (let frame = 0; frame < 24; frame++) {
        gait.pose(0, frame / 24, 1, run);
        for (const [i, leg] of legs.entries()) {
          const body = 7 * (1 + Math.floor(i / 2));
          const foot = body - 6 + 3 * (i % 2);
          const ankle = transform(foot, leg.ankle);
          check(ankle, transform(foot + 1, leg.ankle));
          check(transform(foot + 1, leg.knee), transform(foot + 2, leg.knee));
          check(transform(foot + 2, leg.hip), transform(body, leg.hip));
          expect(ankle[0]).toBeGreaterThanOrEqual(leg.ankle[0] - 0.00001);
          if (i < 2) lifts[i] = Math.max(lifts[i], ankle[0] - leg.ankle[0]);
        }
      }
      for (const lift of lifts) expect(lift).toBeGreaterThan(run ? 0.22 : 0.09);
    }
    gait.dispose();
  },
);
