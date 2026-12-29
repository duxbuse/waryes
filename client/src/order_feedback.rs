//! Local presentation only. A network send has no outcome until the host
//! returns a receipt. Keep one response per frame, even for split selections.
use super::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Response {
    Accepted,
    Queued,
    Rejected,
    Unconfirmed,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum OrderVoice {
    Move,
    Attack,
    Copy,
}

impl OrderVoice {
    // Capture the lead recipient before dispatch. Both the selection and
    // a queued passenger's transport can change before the host replies.
    pub fn capture(g: &Game, order: &Order) -> Option<(usize, Self)> {
        if g.state().phase != Phase::Playing {
            return None;
        }
        // A sortie leaves the hangar on acceptance. Freight bookings have
        // no engine on the map until the player dispatches the train.
        let pilot = |id| {
            let plane = g
                .state()
                .hangar
                .iter()
                .find(|a| a.id == id && a.owner == g.team())?;
            Some((g.deck().cards.get(plane.card)?.unit, Self::Move))
        };
        let train = |line| {
            catalog()
                .units
                .iter()
                .position(|u| u.category == "RAIL")
                .map(|kind| (kind, line))
        };
        let (id, use_carrier, line) = match order {
            Order::Relaunch { id, .. } => return pilot(*id),
            Order::LaunchPlanes { ids, .. } => return pilot(*ids.first()?),
            Order::Rail(_) | Order::RailTo { .. } => return train(Self::Copy),
            Order::SendTrain => return train(Self::Move),
            Order::Formation { slots, queue, .. } => (slots.first()?.0, *queue, Self::Move),
            Order::MoveFacing { id, queue, .. } => (*id, *queue, Self::Move),
            Order::Disembark(ids) => (*ids.first()?, false, Self::Copy),
            Order::Command { ids, action, queue } => {
                let line = match action {
                    Command::Move(_) | Command::Fast(_) | Command::Reverse(_) => Self::Move,
                    Command::Attack(_) | Command::AttackBuilding(_) | Command::AttackGround(_) => {
                        Self::Attack
                    }
                    Command::Stop
                    | Command::DigIn
                    | Command::Face(_)
                    | Command::FaceDefense(_)
                    | Command::Garrison(_)
                    | Command::Ungarrison
                    | Command::Mount(_)
                    | Command::Unload
                    | Command::UnloadAt(_)
                    | Command::Resupply(_)
                    | Command::Refill
                    | Command::SmokeShell(_)
                    | Command::SmokeGrenade(_)
                    | Command::HullSmoke
                    | Command::Flares
                    | Command::Evacuate => Self::Copy,
                    _ => return None,
                };
                let use_carrier = *queue
                    && matches!(
                        action,
                        Command::Unload | Command::UnloadAt(_) | Command::AttackGround(_)
                    );
                (*ids.first()?, use_carrier, line)
            }
            _ => return None,
        };
        let unit = g.state().formation_mover(id, use_carrier)?;
        (unit.owner == g.team() && unit.alive()).then_some((unit.kind, line))
    }
}

#[derive(Clone, Copy)]
pub(super) struct Pulse {
    pub pos: Point,
    pub response: Response,
    pub progress: f32,
}

#[derive(Default)]
pub(super) struct OrderFeedback {
    pub pulse: Option<Pulse>,
    pub new: Option<Response>,
    pub voice: Option<(usize, OrderVoice)>,
}

impl OrderFeedback {
    pub fn advance(&mut self, seconds: f32) {
        self.new = None;
        self.voice = None;
        if let Some(mark) = &mut self.pulse {
            mark.progress += seconds / 0.46;
            if mark.progress >= 1. {
                self.pulse = None;
            }
        }
    }

    pub fn reject(&mut self, destination: Option<Point>) {
        self.record(Response::Rejected, destination);
    }

    pub fn record(&mut self, response: Response, destination: Option<Point>) {
        self.record_with_voice(response, destination, None);
    }

    pub fn record_with_voice(
        &mut self,
        response: Response,
        destination: Option<Point>,
        voice: Option<(usize, OrderVoice)>,
    ) {
        if self.new == Some(Response::Rejected)
            || (self.new == Some(Response::Unconfirmed) && response != Response::Rejected)
        {
            return;
        }
        self.new = Some(response);
        self.voice = voice;
        self.pulse = destination
            .filter(|p| p.iter().all(|v| v.is_finite()))
            .map(|pos| Pulse {
                pos,
                response,
                progress: 0.,
            });
    }
}

#[test]
fn split_receipts_favour_failure_and_the_response_expires_before_the_pulse() {
    let mut f = OrderFeedback::default();
    f.record(Response::Accepted, Some([1., 0.]));
    f.reject(Some([2., 0.]));
    f.record(Response::Queued, Some([3., 0.]));
    assert_eq!(f.new, Some(Response::Rejected));
    f.advance(0.016);
    assert_eq!(f.new, None);
    assert_eq!(f.pulse.unwrap().pos, [2., 0.]);
    f.advance(0.46);
    assert!(f.pulse.is_none());
    f.record(Response::Accepted, Some([f32::NAN, 0.]));
    assert!(f.pulse.is_none());
}
