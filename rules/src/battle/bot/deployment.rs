use super::*;

const GAP: f32 = 50.;
// Take a connecting road when it keeps the column at least 1.5 km
// closer to its assigned lane than the best highway.
const FEEDER_PENALTY: f32 = 1500.;

// Keep the lateral assignment from the opening (flag, centre or flank).
// Stage faster vehicles first without reordering the actual purchases.
pub(super) fn stage_columns(s: &State, owner: usize, batch: &mut [(usize, Point)]) {
    let team = s.side(owner);
    let deck = s.account(owner).0;
    let mut occupied: Vec<_> = s
        .units
        .iter()
        .filter(|u| u.team == team && u.present() && !u.can_fly())
        .map(|u| u.pos)
        .collect();
    let mut guns = s.gun_sites(team, None);
    let mut vehicles = Vec::new();
    for (slot, &(i, pos)) in batch.iter().enumerate() {
        let card = deck.cards[i];
        let mover = &catalog().units[card.transport.unwrap_or(card.unit)];
        if travel::road_mobile(mover) {
            vehicles.push((slot, mover.road));
        } else if !mover.can_fly() {
            occupied.push(pos);
            if catalog().units[card.unit].deployment.is_some() {
                guns.push(pos);
            }
        }
    }
    vehicles.sort_by(|a, b| b.1.total_cmp(&a.1));
    for (slot, _) in vehicles {
        let (i, pos) = &mut batch[slot];
        // Keep the legal role position if the map offers no usable road.
        if let Some(p) = road_slot(s, owner, *i, *pos, &occupied, &guns) {
            *pos = p;
        }
        occupied.push(*pos);
        if catalog().units[deck.cards[*i].unit].deployment.is_some() {
            guns.push(*pos);
        }
    }
}

// Leave the road open, with a pull-off inside the base's service area.
pub(super) fn fob_site(s: &State, owner: usize, card: usize, line: Point) -> Option<Point> {
    let team = s.side(owner);
    let occupied: Vec<_> = s
        .units
        .iter()
        .filter(|u| u.team == team && u.present() && !u.can_fly())
        .map(|u| u.pos)
        .collect();
    let road = road_slot(s, owner, card, line, &occupied, &[]);
    road.into_iter()
        .flat_map(|[x, z]| [[x, z + GAP], [x, z - GAP]])
        .chain([line])
        .chain(s.map().entries[team].iter().copied())
        .find(|&p| s.deployable(owner, card, p) && occupied.iter().all(|&q| distance(p, q) >= GAP))
}

fn road_slot(
    s: &State,
    owner: usize,
    card: usize,
    mut line: Point,
    occupied: &[Point],
    guns: &[Point],
) -> Option<Point> {
    let map = s.map();
    let back = sign(s.side(owner));
    let unit = &catalog().units[s.account(owner).0.cards[card].unit];
    // Keep the battery's standoff. Other columns use the legal front,
    // including the card's forward deployment allowance.
    if unit.category != "ART" && unit.id != "support_fob" {
        line[0] = s.deployment_edge(owner, card);
    }
    let highways = map.roads.iter().map(|r| (r, 0.));
    let feeders = map.secondary_roads.iter().map(|r| (r, FEEDER_PENALTY));
    highways
        .chain(feeders)
        .filter_map(|(&[a, b], penalty)| {
            let dx = b[0] - a[0];
            // Avoid cross roads that run along the front.
            if dx == 0. || dx.abs() < 0.5 * distance(a, b) {
                return None;
            }
            let t = (line[0] - a[0]) / dx;
            if !(0.0..=1.0).contains(&t) {
                return None;
            }
            // Search outwards from the crossing. At the front only the
            // rearward slots are legal. A battery near the map boundary
            // can also move up a few places when the road behind is full.
            let steps = (dx.abs() / GAP) as i32;
            let mut offsets = std::iter::once(0).chain((1..=steps).flat_map(|n| [n, -n]));
            offsets.find_map(|n| {
                let x = line[0] + back * n as f32 * GAP;
                let t = (x - a[0]) / dx;
                if !(0.0..=1.0).contains(&t) {
                    return None;
                }
                let p = [x, a[1] + t * (b[1] - a[1])];
                // Units on a neutral flag wait for a commander instead of marching.
                ((unit.commander || !map.zones.iter().any(|z| inside(p, z.pos, z.size)))
                    && s.deployable(owner, card, p)
                    && map.paved(p)
                    && occupied.iter().all(|&q| distance(p, q) >= GAP)
                    && (unit.deployment.is_none()
                        || guns.iter().all(|&q| distance(p, q) >= support::GUN_GAP)))
                .then(|| (distance(p, line) + penalty, p))
            })
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, p)| p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opening_armour_starts_on_pavement_and_gets_up_to_speed() {
        let mut s = State::default();
        s.bot(0);
        let tanks: Vec<_> = s
            .units
            .iter()
            .filter(|u| u.present() && u.data().category == "TNK")
            .map(|u| (u.id, u.pos))
            .collect();
        assert!(!tanks.is_empty());
        for &(id, pos) in &tanks {
            assert!(s.map().paved(pos), "tank {id} starts off-road at {pos:?}");
        }
        s.bot(1);
        for _ in 0..30 * HZ {
            s.bot(0);
            s.bot(1);
            s.step();
        }
        for (id, start) in tanks {
            let tank = &s.units[s.index(id).unwrap()];
            // A start from rest covers half the full-speed distance during the ramp.
            let field = tank.data().field_mps();
            let ramp = field / tank.data().acceleration(tank.veterancy);
            assert!(
                distance(start, tank.pos) > (30. - ramp * 0.5) * field,
                "tank {id} gained no ground from its road start"
            );
            assert!(
                tank.drive_speed >= field,
                "tank {id} reached {} m/s",
                tank.drive_speed
            );
        }
    }

    #[test]
    fn allied_columns_have_clear_legal_departures_on_every_map() {
        let all = catalog();
        for map in 0..maps::COUNT {
            let mut s = State::fresh(1, map, 1, [0, 4].map(|i| all.starters[i].clone()));
            s.rng = 45;
            for (i, deck) in [1, 5, 2, 6, 3, 7, 4, 0].into_iter().enumerate() {
                assert!(s.add_cpu(i % 2, all.starters[deck].clone(), 1));
            }
            s.bot(0);
            s.bot(1);
            for u in s
                .units
                .iter()
                .filter(|u| u.present() && travel::road_mobile(u.data()))
            {
                let card = s.account(u.owner).0.cards[u.card];
                assert!(s.deployable(u.owner, u.card, u.pos));
                assert!(
                    s.map().paved(u.pos),
                    "map {map}, {} off-road at {:?}",
                    u.data().id,
                    u.pos
                );
                if !all.units[card.unit].commander {
                    assert!(
                        !s.map().zones.iter().any(|z| inside(u.pos, z.pos, z.size)),
                        "map {map}, {} waiting on neutral flag at {:?}",
                        u.data().id,
                        u.pos
                    );
                }
                for ally in &s.units {
                    if ally.team == u.team && ally.id != u.id && ally.present() && !ally.can_fly() {
                        assert!(
                            distance(u.pos, ally.pos) >= GAP,
                            "map {map}, units {} and {} overlap",
                            u.id,
                            ally.id
                        );
                    }
                }
            }
        }
    }
}
