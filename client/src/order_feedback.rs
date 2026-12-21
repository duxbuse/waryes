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
}

impl OrderFeedback {
    pub fn advance(&mut self, seconds: f32) {
        self.new = None;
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
        if self.new == Some(Response::Rejected)
            || (self.new == Some(Response::Unconfirmed) && response != Response::Rejected)
        {
            return;
        }
        self.new = Some(response);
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
