use super::*;
use isle_rules::{DEFAULT_DIFFICULTY, DIFFICULTIES, Reinforcement, Travel};

const SIDES: [&str; 2] = ["player", "enemy"];

fn shift_team(shift: i32) -> Option<&'static str> {
    (shift != 0).then_some(SIDES[usize::from(shift > 0)])
}

fn number(v: &Value) -> Result<u32, &'static str> {
    v.as_u64()
        .or_else(|| v.as_str()?.parse::<u64>().ok())
        .and_then(|id| u32::try_from(id).ok())
        .ok_or("Expected a numeric ID")
}

pub(super) struct Spec {
    pub map: usize,
    pub seed: u32,
    pub decks: [Deck; 2],
    pub level: [usize; 2],
}

impl Spec {
    pub fn new(settings: &Options) -> Result<Self, String> {
        if settings.map >= maps::COUNT {
            return Err("Unknown authored map".into());
        }
        let level = |override_name: &Option<String>| {
            let name = override_name
                .as_ref()
                .or(settings.difficulty.as_ref())
                .map_or(DIFFICULTIES[DEFAULT_DIFFICULTY], String::as_str);
            DIFFICULTIES
                .iter()
                .position(|&d| d == name)
                .ok_or_else(|| format!("Expected one of {}", DIFFICULTIES.join(", ")))
        };
        let selected = |team, choice: &Option<Value>| {
            choice.as_ref().map_or_else(
                || Ok(catalog().starters[catalog().starter_for_seat(team, 0)].clone()),
                deck,
            )
        };
        Ok(Self {
            map: settings.map,
            seed: settings.seed.unwrap_or(settings.map as u32 + 1),
            decks: [
                selected(0, &settings.player_deck)?,
                selected(1, &settings.enemy_deck)?,
            ],
            level: [
                level(&settings.player_difficulty)?,
                level(&settings.enemy_difficulty)?,
            ],
        })
    }

    pub fn begin(&self, seed: u32, mode: &str) -> Result<Session, String> {
        let cpu = match mode {
            "agent-vs-ai" => [false, true],
            "ai-vs-ai" => [true, true],
            "two-agent" => [false, false],
            _ => return Err("Unknown session mode".into()),
        };
        let mut state = State::default();
        if !state.apply(
            0,
            Order::Setup {
                map: self.map,
                difficulty: self.level[0],
            },
        ) {
            return Err("Invalid setup".into());
        }
        state.rng = seed;
        for (seat, deck) in self.decks.iter().enumerate() {
            if !state.apply(seat, Order::Deck(deck.clone())) {
                return Err(format!("Could not select {}", deck.name));
            }
            if cpu[seat] {
                state.difficulty = self.level[seat];
                state.bot(seat);
            } else if !state.apply(seat, Order::Starter) || !state.apply(seat, Order::Ready) {
                return Err(format!("Could not deploy {}", deck.name));
            }
        }
        state.difficulty = self.level[0];
        if state.phase != Phase::Playing {
            return Err("Deployment incomplete".into());
        }
        Ok(Session {
            state,
            seed,
            cpu,
            level: self.level,
        })
    }

    pub fn play(&self, seed: u32, ticks: Option<u32>) -> Reply {
        if ticks == Some(0) {
            return Err("ticks must be positive".into());
        }
        let mut game = self.begin(seed, "ai-vs-ai")?;
        let opening = game.state.credits;
        let deployed =
            [0, 1].map(|seat| game.state.units.iter().filter(|u| u.team == seat).count());
        let mounted = [0, 1].map(|seat| {
            game.state
                .units
                .iter()
                .filter(|u| u.team == seat && u.mounted.is_some())
                .count()
        });
        let mut owners = vec![None; game.state.zones.len()];
        let (mut invalid, mut contested, mut captures, mut changes) = (0u32, 0u32, 0u32, 0u32);
        let (mut first, mut last, mut leader, mut early) = (None, None, None, None);
        let bound = game.state.map().size * 0.5;
        while game.state.phase == Phase::Playing && game.state.tick < ticks.unwrap_or(u32::MAX) {
            game.step();
            let s = &game.state;
            if s.units
                .iter()
                .any(|u| u.pos.iter().any(|p| !p.is_finite() || p.abs() > bound))
            {
                invalid += 1;
            }
            if s.zones.iter().any(|z| z.contested) {
                contested += 1;
            }
            for (owner, z) in owners.iter_mut().zip(&s.zones) {
                if z.owner.is_some() && *owner != z.owner {
                    captures += 1;
                    first.get_or_insert(s.tick);
                    last = Some(s.tick);
                }
                *owner = z.owner;
            }
            let [west, east] = s.scores;
            let front = (west != east).then_some(usize::from(west < east));
            if s.tick == 120 * HZ {
                early = front;
            }
            if front.is_some() {
                if leader.is_some() && front != leader {
                    changes += 1;
                }
                leader = front;
            }
        }
        let s = game.state;
        let finished = s.phase == Phase::Finished;
        let outcome = if finished {
            s.winner.map_or("draw", |i| SIDES[i])
        } else {
            "budget"
        };
        let reason = if !finished {
            "tick_limit"
        } else if s.tick >= s.duration() {
            "time"
        } else {
            "target"
        };
        let side = |team: usize| {
            let deck = &s.decks[team];
            let spent = deck
                .cards
                .iter()
                .zip(&s.remaining[team])
                .map(|(c, &n)| (c.quantity - n) * c.cost())
                .sum::<u32>();
            json!({"deck":deck.id,"difficulty":DIFFICULTIES[self.level[team]],
                "openingCost":START_CREDITS-opening[team],"openingCredits":opening[team],
                "deployed":deployed[team],"mounted":mounted[team],"remaining":s.units.iter().filter(|u|u.team==team&&u.hp>0.).count(),
                "kills":s.kills[team],"credits":s.credits[team],"decisions":{"creditsSpent":spent,"plan":s.bot_memory.report(team),
                    "remainingStock":s.remaining[team].iter().sum::<u32>(),
                    "comeback":s.winner==Some(team)&&early==Some(1-team)}})
        };
        Ok(
            json!({"type":"match_completed","seed":seed,"map":self.map,"name":s.map().name,"ticks":s.tick,
            "seconds":s.tick as f64/HZ as f64,"finished":finished,"outcome":outcome,"reason":reason,
            "score":{"player":s.scores[0],"enemy":s.scores[1]},"goal":s.goal(),"overtime":false,
            "captures":captures,"firstCaptureTick":first,"lastCaptureTick":last,"leadChanges":changes,
            "leaderAtTwoMinutes":early.map(|i|SIDES[i]),"contestedTicks":contested,"invalidPositionTicks":invalid,
            "zoneShiftMetres":s.zone_offset_metres(),"zoneShiftTeam":shift_team(s.zone_offset_metres()),"player":side(0),"enemy":side(1)}),
        )
    }
}

pub(super) struct Session {
    pub state: State,
    seed: u32,
    cpu: [bool; 2],
    level: [usize; 2],
}

impl Session {
    pub fn started(&self) -> Value {
        let map = map_info(self.state.map_id);
        json!({"type":"session_started","seed":self.seed,"map":map,"snapshot":self.snapshot(0),
            "playerDeck":self.state.decks[0].id,"enemyDeck":self.state.decks[1].id})
    }

    pub fn step(&mut self) {
        for seat in 0..2 {
            if self.cpu[seat] {
                self.state.difficulty = self.level[seat];
                self.state.bot(seat);
            }
        }
        self.state.difficulty = self.level[0];
        self.state.step();
    }

    fn snapshot(&self, seat: usize) -> Value {
        let state = self.state.for_seat(seat);
        let units = &catalog().units;
        let roster = state
            .units
            .iter()
            .map(|u| {
                let mut data = json!(u);
                data["unitType"] = json!(units[u.kind].id);
                if u.team == seat && u.plane() {
                    data["fuelTicks"] = json!(u.fuel_left(state.tick));
                }
                data["passengerTypes"] = json!(
                    state
                        .units
                        .iter()
                        .filter(|p| p.mounted == Some(u.id))
                        .map(|p| &units[p.kind].id)
                        .collect::<Vec<_>>()
                );
                data
            })
            .collect::<Vec<_>>();
        json!({"type":"snapshot","tick":state.tick,"phase":state.phase,"winner":state.winner.map(|i|SIDES[i]),
            "playerId":SIDES[seat],"credits":state.credits[seat],"remainingByCard":state.remaining[seat],
            "scores":{"player":state.scores[0],"enemy":state.scores[1]},"units":roster,"wrecks":state.wrecks,"zones":state.zones,
            "captureZones":capture_zones(state.map(), |p| state.zone_position(p)),"zoneShiftMetres":state.zone_offset_metres(),"zoneShiftTeam":shift_team(state.zone_offset_metres()),
            "relay":state.relay,"hangar":state.hangar,"deliveries":state.deliveries,"trains":state.trains,"buildings":state.buildings,"overtime":false})
    }

    pub fn handle(&mut self, action: &str, mut input: Value) -> Reply {
        let fields = input.as_object_mut().unwrap();
        let seat = match fields
            .remove("playerId")
            .unwrap_or_else(|| json!("player"))
            .as_str()
        {
            Some("player") => 0,
            Some("enemy") if self.cpu != [false, true] => 1,
            _ => return Err("Invalid or inaccessible playerId".into()),
        };
        let tick = self.state.tick;
        match action {
            "step" if fields.len() == 1 => {
                let budget: u32 = parse(fields.remove("ticks").ok_or("Missing ticks")?)?;
                if budget == 0 {
                    return Err("ticks must be positive".into());
                }
                while self.state.tick - tick < budget && self.state.phase == Phase::Playing {
                    self.step();
                }
                Ok(
                    json!({"type":"step_completed","tick":self.state.tick,"ticks":self.state.tick-tick,"snapshot":self.snapshot(seat)}),
                )
            }
            "snapshot" if fields.is_empty() => Ok(self.snapshot(seat)),
            "command" if fields.len() == 1 && !self.cpu[seat] => {
                let order = if let Some(order) = fields.remove("order") {
                    parse(order)?
                } else {
                    self.command(seat, fields.remove("command").ok_or("Missing command")?)?
                };
                if self.state.phase != Phase::Playing || !self.state.apply(seat, order) {
                    return Err("Command rejected by simulation".into());
                }
                Ok(json!({"type":"command_queued","playerId":SIDES[seat],"tick":tick}))
            }
            _ => Err("Invalid command or session mode".into()),
        }
    }

    fn reinforcement(&self, seat: usize, c: &Value) -> Result<Order, String> {
        let team = self.state.team(seat);
        let deck = &self.state.decks[team];
        let unit = c
            .get("unitType")
            .map(|v| v.as_str().ok_or("Expected unitType"))
            .transpose()?;
        let card = if let Some(index) = c.get("cardIndex") {
            let i = number(index)? as usize;
            let card = deck.cards.get(i).ok_or("Unknown card")?;
            if unit.is_some_and(|id| catalog().units[card.unit].id != id) {
                return Err("Card and unitType disagree".into());
            }
            i
        } else {
            let id = unit.ok_or("Provide cardIndex or unitType")?;
            deck.cards
                .iter()
                .zip(&self.state.remaining[team])
                .position(|(card, &stock)| stock > 0 && catalog().units[card.unit].id == id)
                .ok_or("No available card for unitType")?
        };
        // Legacy command logs store the entry ID as their only unitIds item.
        let gate = match (c.get("gate"), c.get("unitIds")) {
            (Some(v), None) => Some(number(v)? as usize),
            (None, Some(Value::Array(ids))) if ids.len() == 1 => Some(number(&ids[0])? as usize),
            (None, None) => None,
            _ => return Err("Use gate or a single entry index in unitIds".into()),
        };
        let movement = match c.get("moveType").map(Value::as_str) {
            None | Some(Some("normal" | "attack")) => Travel::Normal,
            Some(Some("fast")) => Travel::Fast,
            Some(Some("reverse")) => Travel::Reverse,
            _ => return Err("Expected normal, fast or reverse".into()),
        };
        let pos = if c.get("targetX").is_none() && c.get("targetZ").is_none() {
            *gate
                .and_then(|i| self.state.map().entries[team].get(i))
                .ok_or("Provide a gate or destination")?
        } else {
            parse(json!([c["targetX"], c["targetZ"]]))?
        };
        let batch = vec![Reinforcement {
            card,
            pos,
            gate,
            movement,
        }];
        Ok(if c["rail"] == true {
            Order::Rail(batch)
        } else {
            Order::Reinforce(batch)
        })
    }

    fn command(&self, seat: usize, c: Value) -> Result<Order, String> {
        if c.get("playerId").is_some_and(|p| p != SIDES[seat])
            || c.get("tick").is_some_and(|t| t != self.state.tick)
        {
            return Err("Conflicting player or tick".into());
        }
        let point = || parse(json!([c["targetX"], c["targetZ"]]));
        let action = match c["type"].as_u64().ok_or("Missing command type")? {
            1 | 5 => Action::Move(point()?),
            2 => Action::Fast(point()?),
            3 => Action::Reverse(point()?),
            4 if c.get("buildingId").is_some() => {
                Action::AttackBuilding(number(&c["buildingId"])? as usize)
            }
            4 => Action::Attack(number(&c["targetUnitId"])?),
            6 => Action::Stop,
            7 => Action::Garrison(number(&c["buildingId"])? as usize),
            8 => Action::Ungarrison,
            10 => Action::Mount(number(&c["targetUnitId"])?),
            11 => Action::Unload,
            12 => Action::DigIn,
            13 => Action::ReturnFire(c["value"].as_bool().ok_or("Expected true or false")?),
            14 => return self.reinforcement(seat, &c),
            15 => Action::Sell,
            16 => Action::Evacuate,
            18 => return Ok(Order::SendTrain),
            19 => return Ok(Order::RefundTrain),
            20 => Action::CounterBattery(c["value"].as_bool().ok_or("Expected true or false")?),
            21 => Action::AttackGround(point()?),
            22 => Action::Resupply(number(&c["targetUnitId"])?),
            17 => {
                return Ok(Order::Relaunch {
                    id: number(&c["aircraftId"])?,
                    pos: point()?,
                    gate: c.get("gate").map(number).transpose()?.map(|v| v as usize),
                    movement: Travel::Normal,
                });
            }
            _ => return Err("Unsupported command type".into()),
        };
        let ids = c["unitIds"]
            .as_array()
            .ok_or("Missing unitIds")?
            .iter()
            .map(number)
            .collect::<Result<Vec<_>, _>>()?;
        let queue = match c.get("queue") {
            Some(v) => v.as_bool().ok_or("Expected queue flag")?,
            None => false,
        };
        Ok(Order::Command { ids, action, queue })
    }
}
