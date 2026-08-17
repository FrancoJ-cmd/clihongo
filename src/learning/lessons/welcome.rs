use crate::i18n::t;
use crate::learning::slides::Slide;

pub fn slide() -> Slide {
    Slide::new(t("lesson.welcome.heading"), t("lesson.welcome.body"))
}
