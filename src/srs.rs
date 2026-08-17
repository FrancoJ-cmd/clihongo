pub const SECONDS_PER_DAY: i64 = 86_400;
const MIN_EASE: f64 = 1.3;
const WRONG_EASE_PENALTY: f64 = 0.8;
const FIRST_INTERVAL: f64 = 1.0;
const SECOND_INTERVAL: f64 = 6.0;
pub const MASTERED_INTERVAL: f64 = 21.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rating {
    Correct,
    Wrong,
    Skip,
}

impl Rating {
    pub fn code(self) -> i64 {
        match self {
            Self::Wrong => 0,
            Self::Correct => 1,
            Self::Skip => 2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CardState {
    pub interval: f64,
    pub ease: f64,
    pub reviews: i64,
}

impl Default for CardState {
    fn default() -> Self {
        Self {
            interval: 1.0,
            ease: 2.5,
            reviews: 0,
        }
    }
}

impl CardState {
    pub fn is_mastered(&self) -> bool {
        self.interval >= MASTERED_INTERVAL
    }
}

pub fn schedule(state: CardState, rating: Rating) -> CardState {
    match rating {
        Rating::Correct => {
            let interval = match state.reviews {
                0 => FIRST_INTERVAL,
                1 => SECOND_INTERVAL,
                _ => (state.interval * state.ease).round(),
            };
            CardState {
                interval,
                ease: state.ease,
                reviews: state.reviews + 1,
            }
        }
        Rating::Wrong => CardState {
            interval: 1.0,
            ease: (state.ease - WRONG_EASE_PENALTY).max(MIN_EASE),
            reviews: 0,
        },
        Rating::Skip => CardState {
            interval: 1.0,
            ease: state.ease,
            reviews: 0,
        },
    }
}

pub fn due_at(now: i64, interval: f64) -> i64 {
    now + (interval * SECONDS_PER_DAY as f64).round() as i64
}
