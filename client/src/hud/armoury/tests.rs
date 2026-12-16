use super::*;

fn empty() -> Armoury {
    Armoury::with_library(Library::load(None))
}

#[test]
fn editing_variants_and_removing_cards_keeps_groups_and_starters_consistent() {
    let mut a = empty();
    a.change(Edit::Clone).unwrap();
    let original = a.draft.cards[0];
    a.change(Edit::Rank(1)).unwrap();
    assert_eq!(a.choice.veterancy, 1);
    a.change(Edit::Replace).unwrap();
    assert_ne!(a.draft.cards[0], original);
    assert_eq!(a.decks()[0].cards[0], original);
    assert_eq!(a.draft.groups[0].cards[1], 1);
    a.change(Edit::Remove).unwrap();
    assert_eq!(a.draft.groups[0].cards[0], 0);
    assert_eq!(
        a.draft.groups[0].cards.len(),
        a.decks()[0].groups[0].cards.len() - 1
    );
    assert!(a.draft.validate().is_ok());
}

#[test]
fn share_round_trip_preserves_transport_card_and_group_indices() {
    let a = empty();
    let mut shared = storage::import(&storage::share(&a.draft).unwrap()).unwrap();
    assert_ne!(a.draft.id, shared.id);
    shared.id = a.draft.id.clone();
    assert_eq!(a.draft, shared);
    assert!(storage::import("BI2.fake").is_err());
}

#[test]
fn saves_and_records_reopen_without_changing_the_builtin_deck() {
    let folder = std::env::temp_dir().join(storage::unique_id());
    let path = Some(folder.join("armoury.json"));
    let mut a = Armoury::with_library(Library::load(path.clone()));
    a.change(Edit::Clone).unwrap();
    let copy = a.draft.clone();
    a.change(Edit::Save).unwrap();
    a.record(&copy, Some(true));
    let reloaded = Library::load(path);
    assert_eq!(reloaded.decks.last(), Some(&copy));
    assert_eq!(reloaded.results[&copy.id].wins, 1);
    assert_eq!(&reloaded.decks[0], &catalog().starters[0]);
    std::fs::remove_file(folder.join("armoury.json")).unwrap();
    std::fs::remove_dir(folder).unwrap();
}

#[test]
fn a_bad_local_file_is_never_overwritten_by_an_automatic_record() {
    let path = std::env::temp_dir().join(storage::unique_id());
    std::fs::write(&path, b"unreadable").unwrap();
    let mut a = Armoury::with_library(Library::load(Some(path.clone())));
    a.record(&catalog().starters[0], None);
    assert_eq!(std::fs::read(&path).unwrap(), b"unreadable");
    std::fs::remove_file(path).unwrap();
}

#[test]
fn selecting_the_active_tab_is_idempotent() {
    let mut a = empty();
    a.change(Edit::Tab(true)).unwrap();
    a.change(Edit::Tab(true)).unwrap();
    assert!(a.groups);
}

#[test]
fn every_starter_and_category_renders_non_overlapping_controls() {
    let mut game = Game {
        size: vec2(1280., 720.),
        ..Default::default()
    };
    game.armoury = empty();
    for i in 0..catalog().starters.len() {
        game.armoury.load(i);
        for change in (0..CATEGORIES.len()).map(Edit::Category).chain([
            Edit::Inspect,
            Edit::Pin,
            Edit::Carrier,
            Edit::Analysis(true),
            Edit::Analysis(false),
            Edit::Inspect,
            Edit::Tab(true),
            Edit::Rename,
        ]) {
            game.armoury.change(change).unwrap();
            let mut layout = Layout::default();
            draw(&mut layout, &game);
            let mut occupied = Vec::<Rect>::new();
            for item in &layout.0 {
                assert!(
                    item.rect.min.cmpge(Vec2::ZERO).all() && item.rect.max.cmple(game.size).all()
                );
                if item.action.is_some() {
                    assert!(
                        occupied
                            .iter()
                            .all(|other| item.rect.intersect(*other).area() == 0.),
                        "{}",
                        item.content
                    );
                    occupied.push(item.rect);
                }
            }
        }
        game.armoury.change(Edit::Cancel).unwrap();
    }
}

#[test]
fn mirrored_trial_reports_two_results_without_counting_played_matches() {
    let mut a = empty();
    a.change(Edit::Trial).unwrap();
    let start = std::time::Instant::now();
    while a.trial.running() {
        assert!(start.elapsed().as_secs() < 90, "{}", a.trial.status());
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let result = a.trial.status();
    assert!(
        result.contains("West") && result.contains("East"),
        "{result}"
    );
    assert!(a.library.results.is_empty());
}

#[test]
fn analysis_counts_dismounts_once_and_compare_can_pin_the_carrier() {
    let mut editor = empty();
    let card = editor.choice;
    let units = &catalog().units;
    let carrier = card.transport.unwrap();
    let force = inspect::Strength::new(&[card]);
    assert_eq!(force.squads, card.quantity);
    assert_eq!(
        force.personnel,
        card.quantity * units[card.unit].model_count
    );
    assert_eq!(force.armed, card.quantity);
    editor.change(Edit::Inspect).unwrap();
    editor.change(Edit::Carrier).unwrap();
    editor.change(Edit::Pin).unwrap();
    editor.change(Edit::Card(1)).unwrap();
    assert_eq!(editor.pinned, Some(carrier));
    assert_eq!(editor.focus(), editor.choice.unit);
    editor.change(Edit::Pin).unwrap();
    assert_eq!(editor.pinned, None);
}
