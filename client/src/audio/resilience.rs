//! Exercise the real queue, mixer and writer loop without opening a device.
use super::*;

fn flood(output: &mut Output, g: &Game) {
    let cue = |sound| {
        spatial(
            g,
            View::new(g),
            sound,
            g.ground(g.field_rect().center()),
            1,
            false,
        )
        .unwrap()
    };
    for _ in 0..QUEUE_DEPTH {
        output.send(vec![cue(Sound::Cannon)], None);
    }
    output.send(vec![cue(Sound::Cannon), cue(Sound::Reject)], None);
    output.send(vec![cue(Sound::Loss)], None);
    output.worker.as_mut().unwrap().flush(output.generation);
}

#[test]
fn full_queue_preserves_loss_and_rejection_once() {
    let mut output = Output::default();
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.zoom = g.zoom_for_width(800.);
    let (tx, rx) = mpsc::channel();
    output.dispatch(&g, Instant::now(), move |inbox, _, _, _| {
        tx.send(inbox).unwrap()
    });
    let inbox = rx.recv().unwrap();
    let drain = |generation| {
        let mut played = vec![];
        while let Ok(batch) = inbox.try_recv() {
            if batch.fresh(generation) {
                played.extend(batch.cues.into_iter().map(|cue| cue.sound));
            }
        }
        played
    };
    flood(&mut output, &g);
    let played = drain(output.generation);
    println!("saturated queue delivered {played:?}");
    for critical in RESERVED {
        assert_eq!(played.iter().filter(|&&s| s == critical).count(), 1);
    }
    assert_eq!(played.len(), QUEUE_DEPTH + RESERVED.len());

    // Fill both the regular and reserved channels. A mute invalidates all
    // of them, but a fresh loss after unmute must still get through.
    flood(&mut output, &g);
    g.settings.master = 0;
    output.update(&g);
    g.settings.master = 80;
    output.update(&g);
    flood(&mut output, &g);
    assert!(drain(output.generation).is_empty());
    output.worker.as_mut().unwrap().flush(output.generation);
    assert_eq!(drain(output.generation), RESERVED);
}

fn wait_for_exit(output: &Output) {
    let timeout = Instant::now() + Duration::from_secs(10);
    while !output.worker.as_ref().unwrap().thread.is_finished() {
        assert!(Instant::now() < timeout);
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn failed_worker_reopens_even_without_new_cues() {
    let mut output = Output::default();
    let mut g = Game::default();
    let mut now = Instant::now();
    // Model a missing executable by returning before the first write.
    let unavailable = |_, _, _, _| {};
    for ms in [250, 500, 1000, 2000, 4000, 4000] {
        output.dispatch(&g, now, unavailable);
        wait_for_exit(&output);
        output.dispatch(&g, now, unavailable);
        now += Duration::from_millis(ms);
        assert_eq!(output.retry_at, Some(now));
        output.dispatch(&g, now - Duration::from_millis(1), unavailable);
        assert!(output.worker.is_none());
        println!("worker retry delay {ms} ms");
    }
    g.settings.master = 0;
    output.dispatch(&g, now, unavailable);
    assert!(output.worker.is_none());
    g.settings.master = 100;
    g.settings.score = 0;
    // Menu effects and wind are silent even with their sliders up.
    output.dispatch(&g, now, unavailable);
    assert!(output.worker.is_none());
    g.settings.score = 40;
    output.dispatch(&g, now, unavailable);
    assert!(output.worker.is_some());
}

#[test]
fn broken_pipe_restarts_silent_then_plays_only_fresh_cues() {
    struct Sink {
        observed: mpsc::Sender<bool>,
        resume: Receiver<bool>,
    }

    impl Write for Sink {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.observed.send(bytes.iter().any(|&b| b != 0)).unwrap();
            if self.resume.recv().unwrap() {
                Ok(bytes.len())
            } else {
                Err(std::io::ErrorKind::BrokenPipe.into())
            }
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    let mut g = Game::default();
    g.launch(Room::Practice);
    g.zoom = g.zoom_for_width(800.);
    g.settings.score = 0;
    g.settings.ambience = 0;
    let mut output = Output::default();
    let mut now = Instant::now();
    for attempt in 1..=2 {
        let (observed, audio) = mpsc::channel();
        let (resume, ready) = mpsc::channel();
        let writer = Sink {
            observed,
            resume: ready,
        };
        output.dispatch(&g, now, move |inbox, control, scene, tracks| {
            stream(writer, inbox, &control, &scene, &tracks);
        });
        assert!(!audio.recv().unwrap(), "pre-interruption audio leaked");
        if attempt == 1 {
            flood(&mut output, &g);
        } else {
            g.order_feedback.reject(None);
            output.dispatch(&g, now, |_, _, _, _| unreachable!());
            resume.send(true).unwrap();
            assert!(audio.recv().unwrap(), "fresh refusal was lost");
            println!("replacement stream first block silent, new rejection audible next block");
        }
        resume.send(false).unwrap();
        wait_for_exit(&output);
        g.order_feedback.advance(1. / 60.);
        output.dispatch(&g, now, |_, _, _, _| unreachable!());
        now = output.retry_at.unwrap();
    }
}

#[test]
fn spatial_volley_matches_the_closest_single_shot() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    g.zoom = g.zoom_for_width(800.);
    g.focus_point([-8000., 0.]);
    let mut mix = Mix::default();
    mix.follow(View::new(&g));
    let mut render = |ids: &[u32]| {
        mix.clear();
        for &id in ids {
            let pos = [-8000., (3 - id) as f32 * 55.];
            let shot = spatial(&g, View::new(&g), Sound::Cannon, pos, id, false).unwrap();
            assert_eq!(shot.sector, 0);
            mix.start(shot);
        }
        let mut pcm = vec![[0; 2]; RATE / 5];
        mix.render(&mut pcm, [40, 0, 70]);
        let rms =
            (pcm.iter().map(|s| (s[0] as f64).powi(2)).sum::<f64>() / pcm.len() as f64).sqrt();
        println!("spatial {ids:?}, 200 ms RMS {rms:.1}");
        pcm
    };
    let near = render(&[3]);
    assert!(render(&[1, 2, 3]) == near);
    assert!(render(&[3, 2, 1]) == near);
}
