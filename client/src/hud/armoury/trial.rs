//! Run two mirrored local games without blocking the renderer or changing played records.
use isle_rules::{Order, Phase, State, catalog::Deck};
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
};

#[derive(Default)]
pub(super) struct Trial {
    status: Arc<Mutex<String>>,
    cancel: Arc<AtomicBool>,
    running: Arc<AtomicBool>,
}

impl Trial {
    pub fn running(&self) -> bool {
        self.running.load(Ordering::Relaxed)
    }
    pub fn status(&self) -> String {
        self.status.lock().expect("trial status").clone()
    }

    pub fn run(&mut self, ours: Deck, theirs: Deck) -> Result<(), String> {
        if self.running() {
            self.cancel.store(true, Ordering::Relaxed);
            return Ok(());
        }
        ours.validate()?;
        *self = Self::default();
        let status = self.status.clone();
        let running = self.running.clone();
        let cancel = self.cancel.clone();
        running.store(true, Ordering::Relaxed);
        thread::spawn(move || {
            let mut scores = Vec::new();
            let sides = [0, 1];
            for side in sides {
                let mut state = State::default();
                for seat in sides {
                    let deck = if seat == side { &ours } else { &theirs };
                    state.apply(seat, Order::Deck(deck.clone()));
                    state.bot(seat);
                }
                while state.phase == Phase::Playing {
                    if state.tick.is_multiple_of(2 * isle_rules::HZ) {
                        if cancel.load(Ordering::Relaxed) {
                            *status.lock().unwrap() = "Cancelled".into();
                            running.store(false, Ordering::Relaxed);
                            return;
                        }
                        *status.lock().unwrap() = format!(
                            "Game {} / {}     {}%     {} – {}",
                            side + 1,
                            sides.len(),
                            state.tick * 100 / state.duration(),
                            state.scores[side],
                            state.scores[1 - side]
                        );
                    }
                    state.bot(0);
                    state.bot(1);
                    state.step();
                }
                scores.push(format!(
                    "{} – {}",
                    state.scores[side],
                    state.scores[1 - side]
                ));
            }
            *status.lock().unwrap() = format!("West    {}      East    {}", scores[0], scores[1]);
            running.store(false, Ordering::Relaxed);
        });
        Ok(())
    }
}

impl Drop for Trial {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}
