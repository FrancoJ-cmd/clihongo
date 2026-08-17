pub fn is_kanji(character: &char) -> bool {
    { '\u{4e00}'..='\u{9fff}' }.contains(character)
}
