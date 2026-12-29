//! The UI and the audio worker share only the selected track. The decoder,
//! packet buffer, transitions and gain envelope live on the audio worker.
use super::{Arc, Ordering, RATE};
use lewton::inside_ogg::OggStreamReader;
use std::{io::Cursor, sync::atomic::AtomicUsize};

const SONGS: [(&str, &[u8]); 10] = [
    (
        "Cold Abbey",
        include_bytes!("../../music/01-cold-abbey.ogg"),
    ),
    (
        "Iron Procession",
        include_bytes!("../../music/02-iron-procession.ogg"),
    ),
    (
        "Scorched Earth",
        include_bytes!("../../music/03-scorched-earth.ogg"),
    ),
    (
        "Blackwater Vigil",
        include_bytes!("../../music/04-blackwater-vigil.ogg"),
    ),
    (
        "No Sun Tomorrow",
        include_bytes!("../../music/05-no-sun-tomorrow.ogg"),
    ),
    (
        "The Hollow City",
        include_bytes!("../../music/06-the-hollow-city.ogg"),
    ),
    (
        "The Last Convoy",
        include_bytes!("../../music/07-the-last-convoy.ogg"),
    ),
    ("Red Wake", include_bytes!("../../music/08-red-wake.ogg")),
    ("Ashfall", include_bytes!("../../music/09-ashfall.ogg")),
    (
        "Names in Stone",
        include_bytes!("../../music/10-names-in-stone.ogg"),
    ),
];

#[derive(Default, Clone)]
pub(crate) struct Playlist(Arc<AtomicUsize>);

impl Playlist {
    fn index(&self) -> usize {
        self.0.load(Ordering::Relaxed)
    }

    pub fn label(&self) -> String {
        let i = self.index();
        format!("{:02}   /   {}", i + 1, SONGS[i].0)
    }

    pub fn skip(&self, delta: i32) {
        let _ = self
            .0
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |i| {
                Some((i as i32 + delta).rem_euclid(SONGS.len() as i32) as usize)
            });
    }

    fn ended(&self, i: usize) {
        // A click arriving during the final packet wins over auto-advance.
        let _ = self.0.compare_exchange(
            i,
            (i + 1) % SONGS.len(),
            Ordering::Relaxed,
            Ordering::Relaxed,
        );
    }
}

#[derive(Default)]
pub(super) struct Player {
    decoder: Option<OggStreamReader<Cursor<&'static [u8]>>>,
    pcm: std::vec::IntoIter<i16>,
    active: usize,
    requested: usize,
    fade: f32,
    duck: f32,
}

impl Player {
    pub(super) fn select(&mut self, tracks: &Playlist) {
        self.requested = tracks.index();
    }

    fn next_frame(&mut self) -> Option<[i16; 2]> {
        if self.decoder.is_none() {
            let decoder = OggStreamReader::new(Cursor::new(SONGS[self.active].1)).ok()?;
            let header = &decoder.ident_hdr;
            if header.audio_channels != 2 || header.audio_sample_rate != RATE as u32 {
                return None;
            }
            self.decoder = Some(decoder);
        }
        while self.pcm.len() < 2 {
            self.pcm = self
                .decoder
                .as_mut()?
                .read_dec_packet_itl()
                .ok()??
                .into_iter();
        }
        Some([self.pcm.next()?, self.pcm.next()?])
    }

    pub(super) fn sample(&mut self, tracks: &Playlist, background: f32) -> [f32; 2] {
        const STEP: f32 = 1. / (RATE as f32 * 0.15);
        if self.requested != self.active {
            self.fade = (self.fade - STEP).max(0.);
            if self.fade == 0. {
                self.decoder = None;
                self.pcm = Default::default();
                self.active = self.requested;
            }
        } else {
            self.fade = (self.fade + STEP).min(1.);
        }
        let Some(frame) = self.next_frame() else {
            tracks.ended(self.active);
            self.decoder = None;
            self.fade = 0.;
            self.select(tracks);
            return [0.; 2];
        };
        let seconds = if background < self.duck { 0.01 } else { 0.28 };
        self.duck += (background - self.duck) / (seconds * RATE as f32);
        frame.map(|x| x as f32 * (self.fade * self.duck / 32768.))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_controls_wrap_and_a_skip_wins_over_the_last_packet() {
        let list = Playlist::default();
        let last = SONGS.len() - 1;
        list.skip(-1);
        // A late packet from track zero would advance to track one, undoing the skip.
        list.ended(0);
        assert_eq!(list.index(), last);
        list.ended(last);
        assert_eq!(list.index(), 0);
        list.skip(1);
        assert_eq!(list.index(), 1);
    }

    #[test]
    fn every_song_decodes_at_the_mixer_rate_and_advances_automatically() {
        let tracks = Playlist::default();
        let mut deck = Player::default();
        for i in 0..SONGS.len() {
            let mut energy = 0.;
            let mut width = 0.;
            let mut frames = 0;
            while tracks.index() == i {
                deck.select(&tracks);
                let [l, r] = deck.sample(&tracks, 1.);
                energy += l.abs() + r.abs();
                width += (l - r).abs();
                frames += 1;
                assert!(frames < RATE * 150);
            }
            assert!(frames > RATE * 120 && energy > 0.05 * frames as f32);
            assert!(width > 0.005 * frames as f32);
        }
        assert_eq!(tracks.index(), 0);
    }

    #[test]
    fn alerts_duck_quickly_and_manual_skips_fade_then_start_the_selected_song() {
        let tracks = Playlist::default();
        let mut deck = Player::default();
        deck.select(&tracks);
        for _ in 0..RATE {
            deck.sample(&tracks, 1.);
        }
        assert!(deck.duck > 0.95);
        for _ in 0..RATE / 30 {
            deck.sample(&tracks, 0.21);
        }
        assert!(deck.duck < 0.3);
        for _ in 0..RATE / 10 {
            deck.sample(&tracks, 1.);
        }
        assert!(deck.duck < 0.6);
        tracks.skip(2);
        deck.select(&tracks);
        deck.sample(&tracks, 1.);
        assert_eq!(deck.active, 0);
        for _ in 0..RATE / 4 {
            deck.sample(&tracks, 1.);
        }
        assert_eq!(deck.active, 2);
    }
}
