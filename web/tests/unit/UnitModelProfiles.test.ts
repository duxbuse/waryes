import { describe, expect, it } from 'vitest';
import { requiresTransport } from '@shared/data/deckRules';
import type { UnitData } from '@shared/data/types';
import { getUnitModelGeometry } from '../../src/game/units/unitModelGeometry';
import { resolveUnitModelProfile } from '../../src/game/units/unitModelProfiles';

const roster = Object.values(import.meta.glob<UnitData>(
  '../../../shared/src/data/units/**/*.json',
  { eager: true, import: 'default' },
));

describe('unit model profiles', () => {
  function model(unitDataId: string) {
    return getUnitModelGeometry(resolveUnitModelProfile({ category: '', unitDataId })).body;
  }

  function bounds(unitDataId: string) {
    return model(unitDataId).boundingBox!;
  }

  it('uses the same strength steps for rendered casualties and the shared roster', () => {
    expect(roster.find(u => u.id === 'sdf_trooper')?.modelCount).toBe(8);
    expect(roster.find(u => u.id === 'vanguard_infantry')?.modelCount).toBe(2);
    expect(roster.find(u => u.id === 'sdf_scout_walker')?.modelCount).toBe(3);
    for (const { id, category, health, modelCount = 1 } of roster) {
      const profile = resolveUnitModelProfile({ category, unitDataId: id });
      expect(health, id).toBeGreaterThanOrEqual(modelCount);
      let previous = 0;
      for (let count = 1; count <= modelCount; count++) {
        const { body, selection, members } = getUnitModelGeometry(profile, count);
        expect(members, id).toHaveLength(count);
        expect(members, id).toEqual(getUnitModelGeometry(profile).members.slice(0, count));
        for (const member of members) {
          expect(member.end, id).toBeGreaterThan(member.start);
          expect(member.end, id).toBeLessThanOrEqual(body.getAttribute('position').count);
          expect(!!member.waist, id).toBe(profile.textureCategory === 'INF');
        }
        expect(body.getAttribute('position').count, id).toBeGreaterThan(previous);
        expect(selection.boundingSphere!.radius, id).toBeGreaterThan(0);
        previous = body.getAttribute('position').count;
      }
      expect(previous, id).toEqual(model(id).getAttribute('position').count);
    }
  });

  it('fields eight regulars or two elites in a standard infantry model', () => {
    for (const [unitDataId, figures] of [['sdf_trooper', 8], ['vanguard_infantry', 2]] as const) {
      const vertices = model(unitDataId).getAttribute('position');
      // Each figure has two rectangular boot soles touching the ground.
      const corners = new Set<string>();
      for (let i = 0; i < vertices.count; i++) {
        if (vertices.getY(i) < 0.001) corners.add(`${vertices.getX(i)},${vertices.getZ(i)}`);
      }
      expect(corners.size, unitDataId).toBe(figures * 2 * 4);
    }
  });

  it('assigns two articulated legs per infantryman, walker and powered suit, including partial formations', () => {
    for (const { id, category, modelCount = 1 } of roster) {
      const profile = resolveUnitModelProfile({ category, unitDataId: id });
      const walks = profile.textureCategory === 'INF' || /^(walker|exo)-/.test(profile.shape);
      for (let alive = 1; alive <= modelCount; alive++) {
        const { body, legs, members } = getUnitModelGeometry(profile, alive);
        expect(legs.length, id).toBe(walks ? alive * 2 : 0);
        if (!walks) continue;
        const joint = body.getAttribute('joint');
        for (const [slot, member] of members.entries()) {
          const ids = new Set(Array.from(joint.array.slice(member.start, member.end)));
          expect(ids, id).toEqual(new Set(Array.from({ length: 7 }, (_, i) => slot * 7 + i + 1)));
        }
        // Crew equipment is separate from the walking members.
        const end = members.at(-1)!.end;
        if (end < joint.count) expect(joint.getX(end), id).toBe(0);
      }
    }
  });

  it('distinguishes a spread SDF squad from the taller Vanguard even without paint', () => {
    const line = bounds('sdf_trooper');
    const pair = bounds('vanguard_infantry');
    expect(line.max.x - line.min.x).toBeGreaterThan(pair.max.x - pair.min.x);
    expect(pair.max.y).toBeGreaterThan(line.max.y * 1.3);
    expect(bounds('vanguard_recon_sniper').max.y).toBeGreaterThan(bounds('sdf_sniper_team').max.y);
    expect(bounds('vanguard_exo_armor_shock').max.y).toBeGreaterThan(pair.max.y);
  });

  it('gives Vanguard vehicles a broad flanking hull distinct from the SDF chassis', () => {
    for (const [sdf, vanguard] of [['sdf_centurion_apc', 'vanguard_apc'], ['sdf_behemoth', 'vanguard_fortress_tank']] as const) {
      const a = bounds(sdf);
      const b = bounds(vanguard);
      expect(b.max.x - b.min.x, vanguard).toBeGreaterThan((a.max.x - a.min.x) * 1.15);
    }
  });

  it('grounds the motorised APCs on four axles and the heavy IFVs on continuous tracks', () => {
    for (const id of ['vanguard_apc_mk1', 'vanguard_apc', 'vanguard_apc_mk3', 'vanguard_storm_transport',
      'vanguard_heavy_ifv_mk1', 'vanguard_heavy_ifv_mk2', 'vanguard_heavy_ifv_mk3']) {
      const p = model(id).getAttribute('position');
      const contacts = new Set<string>();
      for (let i = 0; i < p.count; i++) {
        if (p.getY(i) < 0.001) contacts.add(`${Math.sign(p.getX(i))}/${p.getZ(i).toFixed(2)}`);
      }
      expect(contacts.size, id).toBe(id.includes('heavy') ? 4 : 8);
    }
  });

  it('leaves a clear lane between paired SDF vehicles and keeps independent models centred', () => {
    function gapAtCentre(id: string) {
      const profile = resolveUnitModelProfile({ category: 'TNK', unitDataId: id });
      const p = getUnitModelGeometry(profile).body.getAttribute('position');
      let gap = Infinity;
      for (let i = 0; i < p.count; i += 3) {
        const a = p.getX(i), b = p.getX(i + 1), c = p.getX(i + 2);
        if (Math.min(a, b, c) <= 0 && Math.max(a, b, c) >= 0) return 0;
        gap = Math.min(gap, Math.abs(a), Math.abs(b), Math.abs(c));
      }
      return gap;
    }
    for (const id of ['sdf_centurion_apc', 'sdf_wheeled_apc_mk1', 'sdf_bastion_mbt', 'sdf_scout_carrier',
      'sdf_transport_truck', 'sdf_skysweeper', 'sdf_falcon_gunship_at', 'sdf_nova_fighter_strike']) {
      expect(gapAtCentre(id), id).toBeGreaterThan(0.1);
    }
    for (const id of ['vanguard_apc', 'vanguard_hunter_tank', 'vanguard_talon_strike', 'vanguard_raven_hunter',
      'vanguard_unknown', 'sdf_bastion_commander', 'sdf_behemoth', 'sdf_skyfortress_bomber']) {
      expect(gapAtCentre(id), id).toBe(0);
    }
  });

  it('gives each Vanguard carrier a full-height rear hatch for an armoured soldier', () => {
    const infantry = model('vanguard_infantry');
    const pair = infantry.getAttribute('position');
    let innerEdge = Infinity;
    for (let i = 0; i < pair.count; i++) innerEdge = Math.min(innerEdge, Math.abs(pair.getX(i)));
    const shoulderWidth = infantry.boundingBox!.max.x - innerEdge;
    const height = infantry.boundingBox!.max.y;
    const carriers = ['vanguard_apc', 'vanguard_apc_mk1', 'vanguard_apc_mk3', 'vanguard_heavy_ifv_mk1',
      'vanguard_heavy_ifv_mk2', 'vanguard_heavy_ifv_mk3', 'vanguard_storm_transport', 'vanguard_scout_skimmer',
      'vanguard_supply_transport', 'vanguard_raven_dropship', 'vanguard_titan_dropship'];
    for (const id of carriers) {
      // A full-height rear panel must clear a single soldier, even on the light skimmer.
      const body = model(id);
      const p = body.getAttribute('position');
      const n = body.getAttribute('normal');
      let clears = false;
      for (let i = 0; i < p.count; i += 3) {
        if (n.getZ(i) > -0.99 || p.getZ(i) > -1.9) continue;
        const xs = [p.getX(i), p.getX(i + 1), p.getX(i + 2)];
        const ys = [p.getY(i), p.getY(i + 1), p.getY(i + 2)];
        if (Math.max(...xs) - Math.min(...xs) > shoulderWidth && Math.max(...ys) - Math.min(...ys) > height) {
          clears = true;
          break;
        }
      }
      expect(clears, id).toBe(true);
    }
  });

  it('sweeps the Talon wingtips forward and the Nova wingtips back', () => {
    function wingtip(unitDataId: string) {
      const body = model(unitDataId);
      const p = body.getAttribute('position');
      let front = -Infinity;
      for (let i = 0; i < p.count; i++) {
        if (p.getX(i) >= body.boundingBox!.max.x - 0.01) front = Math.max(front, p.getZ(i));
      }
      return front;
    }
    expect(wingtip('vanguard_talon_strike')).toBeGreaterThan(1);
    expect(wingtip('sdf_nova_fighter_strike')).toBeLessThan(0);
  });

  it('assigns profiles consistently and requires a carrier for every foot team', () => {
    expect(roster.length).toBeGreaterThan(0);

    for (const unit of roster) {
      const { id, category } = unit;
      const profile = resolveUnitModelProfile({ category, unitDataId: id });
      expect(requiresTransport(unit), id).toBe(profile.textureCategory === 'INF');
      expect(resolveUnitModelProfile({ category: 'unknown', unitDataId: id }), id).toEqual(profile);
      expect(resolveUnitModelProfile({ category: 'AA', unitDataId: id }), id).toEqual(profile);
    }
  });

  it('anchors moving mounts to surviving members and matches the hull rotation flag', () => {
    for (const unit of roster) {
      const profile = resolveUnitModelProfile({ category: unit.category, unitDataId: unit.id });
      const { body, mounts } = getUnitModelGeometry(profile);
      for (const [index, slot] of unit.weapons.entries()) {
        const rotating = mounts.filter(m => m.kind === 'turret' && m.slot === index);
        expect(rotating.length, slot.weaponId).toBe(slot.turretMounted ? unit.modelCount ?? 1 : 0);
        if (profile.textureCategory === 'HEL' || profile.textureCategory === 'AIR') {
          const members = new Set(mounts.filter(m => m.slot === index).map(m => m.member));
          expect(members.size, slot.weaponId).toBe(slot.weaponId.includes('bomb') ? 0 : unit.modelCount ?? 1);
        }
      }
      if (profile.textureCategory === 'INF') {
        expect(mounts.filter(m => m.kind === 'hand').length, unit.id).toBe(unit.modelCount ?? 1);
      }
      for (const mount of mounts) {
        expect(mount.end, unit.id).toBeGreaterThan(mount.start);
        expect(mount.end, unit.id).toBeLessThanOrEqual(body.getAttribute('position').count);
        expect(mount.tip.every(Number.isFinite), unit.id).toBe(true);
      }
    }
  });

  it('uses the physical chassis for units grouped by deck slot', () => {
    expect(resolveUnitModelProfile({ category: 'INF', unitDataId: 'sdf_centurion_apc' }))
      .toEqual({ shape: 'apc-tracked-cannon', textureCategory: 'APC', faction: 'sdf' });
    expect(resolveUnitModelProfile({ category: 'LOG', unitDataId: 'sdf_bastion_commander' }))
      .toEqual({ shape: 'tank-command', textureCategory: 'TNK', faction: 'sdf' });
    expect(resolveUnitModelProfile({ category: 'LOG', unitDataId: 'sdf_command_squad' }))
      .toEqual({ shape: 'commandSquad', textureCategory: 'INF', faction: 'sdf' });
    expect(resolveUnitModelProfile({ category: 'TNK', unitDataId: 'vanguard_exo_armor_shock' }))
      .toEqual({ shape: 'exo-shock', textureCategory: 'TNK', faction: 'vanguard' });
  });

  it('distinguishes variants with different visible equipment', () => {
    const variants = [
      { category: 'INF', unitDataId: 'vanguard_swift_skimmer_auto' },
      { category: 'INF', unitDataId: 'vanguard_swift_skimmer_fusion' },
      { category: 'AA', unitDataId: 'vanguard_swift_skimmer_missile' },
    ];
    const shapes = variants.map((unit) => resolveUnitModelProfile(unit).shape);
    expect(new Set(shapes).size).toBe(variants.length);
  });

  it('shares a model for squad copies with the same on-field kit', () => {
    const troop = resolveUnitModelProfile({ category: 'INF', unitDataId: 'sdf_trooper' });
    expect(resolveUnitModelProfile({ category: 'INF', unitDataId: 'sdf_trooper_airborne' })).toEqual(troop);
    expect(resolveUnitModelProfile({ category: 'INF', unitDataId: 'sdf_trooper_mech' })).toEqual(troop);
  });

  it('provides conservative defaults for generic and unknown units', () => {
    expect(resolveUnitModelProfile({ category: 'unknown', unitDataId: 'toString' }))
      .toEqual({ shape: 'rifleSquad', textureCategory: 'INF', faction: 'sdf' });
    expect(resolveUnitModelProfile({ category: 'REC', unitDataId: 'vanguard_unknown' }))
      .toEqual({ shape: 'scoutSquad', textureCategory: 'INF', faction: 'vanguard' });
    expect(resolveUnitModelProfile({ category: 'HEL' }).shape).toBe('helicopter');
  });

  it('builds the roster with team markings and selection bounds at the same origin', () => {
    for (const { id, category } of roster) {
      const { body, selection } = getUnitModelGeometry(resolveUnitModelProfile({ category, unitDataId: id }));
      const positions = body.getAttribute('position');
      const paint = body.getAttribute('unitPaint');
      const uv = body.getAttribute('uv');
      expect(positions.count, id).toBeGreaterThan(36);
      expect(positions.array.every(Number.isFinite), id).toBe(true);
      let marked = 0;
      for (let i = 0; i < paint.count; i++) {
        if (paint.getX(i) !== 1) continue;
        marked++;
        if (!(uv.getX(i) >= 0 && uv.getX(i) <= 1 && uv.getY(i) >= 0 && uv.getY(i) <= 1)) {
          throw new Error(`${id} has a crest outside its panel`);
        }
      }
      expect(marked, id).toBeGreaterThan(0);
      selection.computeBoundingBox();
      expect(body.boundingBox!.min.y, id).toBeGreaterThanOrEqual(-0.001);
      expect(selection.boundingBox!.min.distanceTo(body.boundingBox!.min), id).toBeLessThan(0.001);
      expect(selection.boundingBox!.max.distanceTo(body.boundingBox!.max), id).toBeLessThan(0.001);
    }
  });
});
