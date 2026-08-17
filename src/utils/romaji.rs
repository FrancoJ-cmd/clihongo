pub fn to_romaji(kana: &str) -> String {
    let chars: Vec<char> = kana.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    let mut geminate = false;

    while i < chars.len() {
        let raw = chars[i];

        if raw == 'ー' {
            if let Some(vowel) = last_vowel(&out) {
                out.push(vowel);
            }
            i += 1;
            continue;
        }

        let h = to_hiragana(raw);

        if h == 'っ' {
            geminate = true;
            i += 1;
            continue;
        }

        if h == 'ん' {
            out.push_str(nasal(chars.get(i + 1).map(|&n| to_hiragana(n))));
            i += 1;
            continue;
        }

        let next = chars.get(i + 1).map(|&n| to_hiragana(n));
        let (unit, advance) = match next {
            Some(n) if is_small_y(n) => match yoon(h, n) {
                Some(s) => (s, 2),
                None => (base_unit(h, raw), 1),
            },
            Some(n) if is_small_vowel(n) => match small_combo(h, n) {
                Some(s) => (s, 2),
                None => (base_unit(h, raw), 1),
            },
            _ => (base_unit(h, raw), 1),
        };

        i += advance;
        out.push_str(&apply_geminate(geminate, unit));
        geminate = false;
    }

    out
}

fn to_hiragana(c: char) -> char {
    let code = c as u32;
    if (0x30A1..=0x30F6).contains(&code) {
        char::from_u32(code - 0x60).unwrap_or(c)
    } else {
        c
    }
}

fn base_unit(h: char, raw: char) -> String {
    base(h)
        .map(|s| s.to_string())
        .unwrap_or_else(|| raw.to_string())
}

fn last_vowel(s: &str) -> Option<char> {
    s.chars().rev().find(|c| "aeiou".contains(*c))
}

fn is_small_y(c: char) -> bool {
    matches!(c, 'ゃ' | 'ゅ' | 'ょ')
}

fn is_small_vowel(c: char) -> bool {
    matches!(c, 'ぁ' | 'ぃ' | 'ぅ' | 'ぇ' | 'ぉ')
}

fn is_vowel_kana(c: char) -> bool {
    matches!(c, 'あ' | 'い' | 'う' | 'え' | 'お')
}

fn nasal(next: Option<char>) -> &'static str {
    match next {
        Some(n) if is_vowel_kana(n) || is_small_vowel(n) || matches!(n, 'や' | 'ゆ' | 'よ') => {
            "n'"
        }
        _ => "n",
    }
}

fn yoon(h: char, small: char) -> Option<String> {
    let b = base(h)?;
    let stem = if let Some(p) = b.strip_suffix("shi") {
        format!("{p}sh")
    } else if let Some(p) = b.strip_suffix("chi") {
        format!("{p}ch")
    } else if let Some(p) = b.strip_suffix("ji") {
        format!("{p}j")
    } else {
        format!("{}y", b.strip_suffix('i')?)
    };
    let vowel = match small {
        'ゃ' => 'a',
        'ゅ' => 'u',
        'ょ' => 'o',
        _ => return None,
    };
    Some(format!("{stem}{vowel}"))
}

fn small_combo(h: char, small: char) -> Option<String> {
    let vowel = match small {
        'ぁ' => 'a',
        'ぃ' => 'i',
        'ぅ' => 'u',
        'ぇ' => 'e',
        'ぉ' => 'o',
        _ => return None,
    };
    let combo = match h {
        'ふ' => format!("f{vowel}"),
        'ゔ' => format!("v{vowel}"),
        'う' => format!("w{vowel}"),
        'つ' => format!("ts{vowel}"),
        'て' | 'と' => format!("t{vowel}"),
        'で' | 'ど' => format!("d{vowel}"),
        'し' => format!("sh{vowel}"),
        'ち' => format!("ch{vowel}"),
        'じ' => format!("j{vowel}"),
        _ => return None,
    };
    Some(combo)
}

fn apply_geminate(geminate: bool, unit: String) -> String {
    if !geminate {
        return unit;
    }
    if unit.starts_with("ch") {
        return format!("t{unit}");
    }
    match unit.chars().next() {
        Some(c) if !"aeiou'".contains(c) => format!("{c}{unit}"),
        _ => unit,
    }
}

fn base(h: char) -> Option<&'static str> {
    Some(match h {
        'あ' => "a",
        'い' => "i",
        'う' => "u",
        'え' => "e",
        'お' => "o",
        'か' => "ka",
        'き' => "ki",
        'く' => "ku",
        'け' => "ke",
        'こ' => "ko",
        'が' => "ga",
        'ぎ' => "gi",
        'ぐ' => "gu",
        'げ' => "ge",
        'ご' => "go",
        'さ' => "sa",
        'し' => "shi",
        'す' => "su",
        'せ' => "se",
        'そ' => "so",
        'ざ' => "za",
        'じ' => "ji",
        'ず' => "zu",
        'ぜ' => "ze",
        'ぞ' => "zo",
        'た' => "ta",
        'ち' => "chi",
        'つ' => "tsu",
        'て' => "te",
        'と' => "to",
        'だ' => "da",
        'ぢ' => "ji",
        'づ' => "zu",
        'で' => "de",
        'ど' => "do",
        'な' => "na",
        'に' => "ni",
        'ぬ' => "nu",
        'ね' => "ne",
        'の' => "no",
        'は' => "ha",
        'ひ' => "hi",
        'ふ' => "fu",
        'へ' => "he",
        'ほ' => "ho",
        'ば' => "ba",
        'び' => "bi",
        'ぶ' => "bu",
        'べ' => "be",
        'ぼ' => "bo",
        'ぱ' => "pa",
        'ぴ' => "pi",
        'ぷ' => "pu",
        'ぺ' => "pe",
        'ぽ' => "po",
        'ま' => "ma",
        'み' => "mi",
        'む' => "mu",
        'め' => "me",
        'も' => "mo",
        'や' => "ya",
        'ゆ' => "yu",
        'よ' => "yo",
        'ら' => "ra",
        'り' => "ri",
        'る' => "ru",
        'れ' => "re",
        'ろ' => "ro",
        'わ' => "wa",
        'ゐ' => "wi",
        'ゑ' => "we",
        'を' => "wo",
        'ゔ' => "vu",
        'ぁ' => "a",
        'ぃ' => "i",
        'ぅ' => "u",
        'ぇ' => "e",
        'ぉ' => "o",
        'ゃ' => "ya",
        'ゅ' => "yu",
        'ょ' => "yo",
        'ん' => "n",
        _ => return None,
    })
}

pub fn to_kana(romaji: &str) -> String {
    let chars: Vec<char> = romaji.to_lowercase().chars().collect();
    let mut out = String::new();
    let mut i = 0;

    while i < chars.len() {
        let c = chars[i];

        if c == '\'' || c == ' ' || c == '-' || c == '_' {
            i += 1;
            continue;
        }

        if c == 'n' {
            let next = chars.get(i + 1).copied();
            if next == Some('n') {
                out.push('ん');
                i += 2;
                continue;
            }
            match next {
                Some(v) if "aiueoy".contains(v) => {}
                _ => {
                    out.push('ん');
                    i += 1;
                    continue;
                }
            }
        }

        if is_consonant(c) && c != 'n' {
            if chars.get(i + 1).copied() == Some(c) {
                out.push('っ');
                i += 1;
                continue;
            }
            if c == 't'
                && chars.get(i + 1).copied() == Some('c')
                && chars.get(i + 2).copied() == Some('h')
            {
                out.push('っ');
                i += 1;
                continue;
            }
        }

        match syllable(&chars, i) {
            Some((kana, len)) => {
                out.push_str(kana);
                i += len;
            }
            None => {
                out.push(c);
                i += 1;
            }
        }
    }

    out
}

pub fn reading_matches(target_reading: &str, typed: &str) -> bool {
    fold(&to_kana(typed)) == fold(&to_kana(target_reading))
}

fn is_consonant(c: char) -> bool {
    c.is_ascii_alphabetic() && !"aiueo".contains(c)
}

fn long_vowel(previous: Option<char>) -> Option<char> {
    let romaji = to_romaji(&previous?.to_string());
    match last_vowel(&romaji)? {
        'a' => Some('あ'),
        'i' => Some('い'),
        'u' => Some('う'),
        'e' => Some('え'),
        'o' => Some('お'),
        _ => None,
    }
}

pub fn fold(s: &str) -> String {
    let mut out = String::new();

    for c in s.chars() {
        let h = to_hiragana(c);

        let folded = if h == 'ー' {
            long_vowel(out.chars().next_back())
        } else {
            Some(match h {
                'づ' => 'ず',
                'ぢ' => 'じ',
                'を' => 'お',
                'ゐ' => 'い',
                'ゑ' => 'え',
                other => other,
            })
        };

        if let Some(folded) = folded {
            out.push(folded);
        }
    }
    out
}

fn syllable(chars: &[char], i: usize) -> Option<(&'static str, usize)> {
    for len in (1..=3).rev() {
        if i + len <= chars.len() {
            let candidate: String = chars[i..i + len].iter().collect();
            if let Some(kana) = kana_for(&candidate) {
                return Some((kana, len));
            }
        }
    }
    None
}

fn kana_for(s: &str) -> Option<&'static str> {
    Some(match s {
        "kya" => "きゃ",
        "kyu" => "きゅ",
        "kyo" => "きょ",
        "gya" => "ぎゃ",
        "gyu" => "ぎゅ",
        "gyo" => "ぎょ",
        "sha" | "sya" => "しゃ",
        "shu" | "syu" => "しゅ",
        "sho" | "syo" => "しょ",
        "shi" => "し",
        "she" => "しぇ",
        "cha" | "tya" => "ちゃ",
        "chu" | "tyu" => "ちゅ",
        "cho" | "tyo" => "ちょ",
        "chi" => "ち",
        "che" => "ちぇ",
        "tsu" => "つ",
        "tsa" => "つぁ",
        "tsi" => "つぃ",
        "tse" => "つぇ",
        "tso" => "つぉ",
        "nya" => "にゃ",
        "nyu" => "にゅ",
        "nyo" => "にょ",
        "hya" => "ひゃ",
        "hyu" => "ひゅ",
        "hyo" => "ひょ",
        "mya" => "みゃ",
        "myu" => "みゅ",
        "myo" => "みょ",
        "rya" => "りゃ",
        "ryu" => "りゅ",
        "ryo" => "りょ",
        "bya" => "びゃ",
        "byu" => "びゅ",
        "byo" => "びょ",
        "pya" => "ぴゃ",
        "pyu" => "ぴゅ",
        "pyo" => "ぴょ",
        "jya" | "zya" => "じゃ",
        "jyu" | "zyu" => "じゅ",
        "jyo" | "zyo" => "じょ",
        "ka" => "か",
        "ki" => "き",
        "ku" => "く",
        "ke" => "け",
        "ko" => "こ",
        "ga" => "が",
        "gi" => "ぎ",
        "gu" => "ぐ",
        "ge" => "げ",
        "go" => "ご",
        "sa" => "さ",
        "si" => "し",
        "su" => "す",
        "se" => "せ",
        "so" => "そ",
        "za" => "ざ",
        "zi" | "ji" => "じ",
        "zu" => "ず",
        "ze" => "ぜ",
        "zo" => "ぞ",
        "ja" => "じゃ",
        "ju" => "じゅ",
        "jo" => "じょ",
        "je" => "じぇ",
        "ta" => "た",
        "ti" => "ち",
        "tu" => "つ",
        "te" => "て",
        "to" => "と",
        "da" => "だ",
        "di" => "ぢ",
        "du" => "づ",
        "de" => "で",
        "do" => "ど",
        "na" => "な",
        "ni" => "に",
        "nu" => "ぬ",
        "ne" => "ね",
        "no" => "の",
        "ha" => "は",
        "hi" => "ひ",
        "hu" | "fu" => "ふ",
        "he" => "へ",
        "ho" => "ほ",
        "ba" => "ば",
        "bi" => "び",
        "bu" => "ぶ",
        "be" => "べ",
        "bo" => "ぼ",
        "pa" => "ぱ",
        "pi" => "ぴ",
        "pu" => "ぷ",
        "pe" => "ぺ",
        "po" => "ぽ",
        "ma" => "ま",
        "mi" => "み",
        "mu" => "む",
        "me" => "め",
        "mo" => "も",
        "ya" => "や",
        "yu" => "ゆ",
        "yo" => "よ",
        "ra" => "ら",
        "ri" => "り",
        "ru" => "る",
        "re" => "れ",
        "ro" => "ろ",
        "wa" => "わ",
        "wi" => "うぃ",
        "we" => "うぇ",
        "wo" => "を",
        "fa" => "ふぁ",
        "fi" => "ふぃ",
        "fe" => "ふぇ",
        "fo" => "ふぉ",
        "va" => "ゔぁ",
        "vi" => "ゔぃ",
        "vu" => "ゔ",
        "ve" => "ゔぇ",
        "vo" => "ゔぉ",
        "a" => "あ",
        "i" => "い",
        "u" => "う",
        "e" => "え",
        "o" => "お",
        "n" => "ん",
        _ => return None,
    })
}
