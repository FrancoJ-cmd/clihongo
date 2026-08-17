use crate::i18n::t;
use crate::learning::slides::Slide;

const SLIDE_COUNT: usize = 13;

pub fn deck() -> Vec<Slide> {
    (1..=SLIDE_COUNT)
        .map(|position| {
            Slide::new(
                t(&format!("lesson.numbers.s{position}_heading")),
                t(&format!("lesson.numbers.s{position}_body")),
            )
        })
        .collect()
}
