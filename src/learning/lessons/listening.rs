use crate::i18n::t;
use crate::learning::slides::Slide;

pub fn slide() -> Slide {
    Slide::new(t("lesson.listening.heading"), t("lesson.listening.body"))
}
