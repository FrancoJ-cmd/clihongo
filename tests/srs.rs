use clihongo::srs::{CardState, MASTERED_INTERVAL, Rating, SECONDS_PER_DAY, due_at, schedule};

#[test]
fn a_correct_answer_grows_the_interval() {
    let first = schedule(CardState::default(), Rating::Correct);
    let second = schedule(first, Rating::Correct);
    let third = schedule(second, Rating::Correct);

    assert!(first.interval < second.interval);
    assert!(second.interval < third.interval);
    assert_eq!(third.reviews, 3);
}

#[test]
fn a_wrong_answer_resets_the_interval_and_costs_ease() {
    let grown = schedule(
        schedule(CardState::default(), Rating::Correct),
        Rating::Correct,
    );
    let missed = schedule(grown, Rating::Wrong);

    assert!(missed.interval < grown.interval);
    assert!(missed.ease < grown.ease);
    assert!(!missed.is_mastered());
}

#[test]
fn ease_never_falls_below_the_floor() {
    let mut state = CardState::default();

    for _ in 0..50 {
        state = schedule(state, Rating::Wrong);
    }

    assert!(state.ease >= 1.3, "ease collapsed to {}", state.ease);
    assert!(state.interval > 0.0);
}

#[test]
fn skipping_sends_a_card_back_to_the_start() {
    let grown = schedule(
        schedule(CardState::default(), Rating::Correct),
        Rating::Correct,
    );
    let skipped = schedule(grown, Rating::Skip);

    assert_eq!(skipped.interval, 1.0);
    assert_eq!(skipped.reviews, 0);
    assert_eq!(skipped.ease, grown.ease);
}

#[test]
fn due_dates_follow_the_interval() {
    let now = 1_700_000_000;

    assert_eq!(due_at(now, 1.0), now + SECONDS_PER_DAY);
    assert_eq!(due_at(now, 6.0), now + 6 * SECONDS_PER_DAY);
    assert!(due_at(now, 0.5) > now);
}

#[test]
fn a_diligent_learner_masters_a_card_within_a_month() {
    let mut state = CardState::default();
    let mut day = 0;
    let mut reviews = 0;

    while !state.is_mastered() && day < 400 {
        state = schedule(state, Rating::Correct);
        day += state.interval.ceil() as i64;
        reviews += 1;
    }

    assert!(state.is_mastered(), "never mastered: {state:?}");
    assert!(reviews <= 5, "took {reviews} reviews");
    assert!(day <= 90, "took {day} days");
}

#[test]
fn a_forgetful_learner_never_drifts_into_mastery() {
    let mut state = CardState::default();

    for round in 0..200 {
        state = schedule(state, Rating::Correct);
        if round % 2 == 0 {
            state = schedule(state, Rating::Wrong);
        }
    }

    assert!(
        state.interval < MASTERED_INTERVAL,
        "forgetting still reached mastery: {state:?}"
    );
}
