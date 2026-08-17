use clihongo::ui::widgets::{wrap, wrap_indexed};
use unicode_width::UnicodeWidthChar;

const CLINGING: [char; 10] = ['。', '、', '」', '』', '）', '？', '！', '・', '，', '．'];

fn old_wrap(text: &str, width: u16) -> Vec<String> {
    let limit = (width.max(1) as usize).max(2);
    let mut lines = Vec::new();
    let mut line = String::new();
    let mut filled = 0;
    let mut breakpoint: Option<usize> = None;

    for character in text.chars() {
        let step = UnicodeWidthChar::width(character).unwrap_or(0);

        if character == ' ' {
            if line.is_empty() {
                continue;
            }
            breakpoint = Some(line.len());
        }

        if filled + step > limit && !line.is_empty() && !CLINGING.contains(&character) {
            match breakpoint.filter(|_| character.is_ascii_alphanumeric()) {
                Some(at) => {
                    let carried = line[at + 1..].to_string();
                    line.truncate(at);
                    lines.push(std::mem::take(&mut line));
                    filled = carried
                        .chars()
                        .map(|c| UnicodeWidthChar::width(c).unwrap_or(0))
                        .sum();
                    line = carried;
                }
                None => {
                    lines.push(std::mem::take(&mut line));
                    filled = 0;
                }
            }

            breakpoint = None;
        }

        line.push(character);
        filled += step;
    }

    if !line.trim().is_empty() {
        lines.push(line.trim_end().to_string());
    }

    lines
}

#[test]
fn wrap_matches_the_old_implementation_and_offsets_are_exact() {
    let samples = [
        "昨日は本を読んでいた。とても面白い話だったので、最後まで一気に読み終えてしまった。",
        "The quick brown fox jumps over the lazy dog and keeps running for a very long time indeed",
        "混ざった text with 日本語 and English words interleaved 何度も何度も繰り返して",
        "短い",
        "",
        "「これは会話だ」と彼は言った。そして、静かに立ち去った。",
        "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
    ];

    for width in [10u16, 20, 40, 74] {
        for sample in samples {
            let trimmed: Vec<String> = old_wrap(sample, width)
                .into_iter()
                .map(|line| line.trim_end().to_string())
                .collect();

            assert_eq!(
                wrap(sample, width),
                trimmed,
                "wrap changed beyond trailing spaces for {sample:?} at width {width}"
            );

            let chars: Vec<char> = sample.chars().collect();

            for (start, line) in wrap_indexed(sample, width) {
                let from_source: String =
                    chars[start..start + line.chars().count()].iter().collect();

                assert_eq!(
                    from_source, line,
                    "offset {start} does not point at {line:?} in {sample:?} (width {width})"
                );
            }
        }
    }
}
