use rusqlite::{Connection, params};

pub fn import(conn: &Connection) -> Result<(), Box<dyn std::error::Error>> {
    let mut stmt = conn.prepare(
        "INSERT OR IGNORE INTO kanas (character, romaji, type, row, is_combo) VALUES (?1, ?2, ?3, ?4, ?5)",
    )?;

    let kanas: &[(&str, &str, &str, &str, bool)] = &[
        // Hiragana - vowel
        ("あ", "a", "hiragana", "vowel", false),
        ("い", "i", "hiragana", "vowel", false),
        ("う", "u", "hiragana", "vowel", false),
        ("え", "e", "hiragana", "vowel", false),
        ("お", "o", "hiragana", "vowel", false),
        // Hiragana - k
        ("か", "ka", "hiragana", "k", false),
        ("き", "ki", "hiragana", "k", false),
        ("く", "ku", "hiragana", "k", false),
        ("け", "ke", "hiragana", "k", false),
        ("こ", "ko", "hiragana", "k", false),
        // Hiragana - s
        ("さ", "sa", "hiragana", "s", false),
        ("し", "shi", "hiragana", "s", false),
        ("す", "su", "hiragana", "s", false),
        ("せ", "se", "hiragana", "s", false),
        ("そ", "so", "hiragana", "s", false),
        // Hiragana - t
        ("た", "ta", "hiragana", "t", false),
        ("ち", "chi", "hiragana", "t", false),
        ("つ", "tsu", "hiragana", "t", false),
        ("て", "te", "hiragana", "t", false),
        ("と", "to", "hiragana", "t", false),
        // Hiragana - n
        ("な", "na", "hiragana", "n", false),
        ("に", "ni", "hiragana", "n", false),
        ("ぬ", "nu", "hiragana", "n", false),
        ("ね", "ne", "hiragana", "n", false),
        ("の", "no", "hiragana", "n", false),
        // Hiragana - h
        ("は", "ha", "hiragana", "h", false),
        ("ひ", "hi", "hiragana", "h", false),
        ("ふ", "fu", "hiragana", "h", false),
        ("へ", "he", "hiragana", "h", false),
        ("ほ", "ho", "hiragana", "h", false),
        // Hiragana - m
        ("ま", "ma", "hiragana", "m", false),
        ("み", "mi", "hiragana", "m", false),
        ("む", "mu", "hiragana", "m", false),
        ("め", "me", "hiragana", "m", false),
        ("も", "mo", "hiragana", "m", false),
        // Hiragana - y
        ("や", "ya", "hiragana", "y", false),
        ("ゆ", "yu", "hiragana", "y", false),
        ("よ", "yo", "hiragana", "y", false),
        // Hiragana - r
        ("ら", "ra", "hiragana", "r", false),
        ("り", "ri", "hiragana", "r", false),
        ("る", "ru", "hiragana", "r", false),
        ("れ", "re", "hiragana", "r", false),
        ("ろ", "ro", "hiragana", "r", false),
        // Hiragana - w
        ("わ", "wa", "hiragana", "w", false),
        ("を", "wo", "hiragana", "w", false),
        // Hiragana - n standalone
        ("ん", "n", "hiragana", "n_standalone", false),
        // Hiragana - g (dakuten)
        ("が", "ga", "hiragana", "g", false),
        ("ぎ", "gi", "hiragana", "g", false),
        ("ぐ", "gu", "hiragana", "g", false),
        ("げ", "ge", "hiragana", "g", false),
        ("ご", "go", "hiragana", "g", false),
        // Hiragana - z
        ("ざ", "za", "hiragana", "z", false),
        ("じ", "ji", "hiragana", "z", false),
        ("ず", "zu", "hiragana", "z", false),
        ("ぜ", "ze", "hiragana", "z", false),
        ("ぞ", "zo", "hiragana", "z", false),
        // Hiragana - d
        ("だ", "da", "hiragana", "d", false),
        ("ぢ", "ji", "hiragana", "d", false),
        ("づ", "zu", "hiragana", "d", false),
        ("で", "de", "hiragana", "d", false),
        ("ど", "do", "hiragana", "d", false),
        // Hiragana - b
        ("ば", "ba", "hiragana", "b", false),
        ("び", "bi", "hiragana", "b", false),
        ("ぶ", "bu", "hiragana", "b", false),
        ("べ", "be", "hiragana", "b", false),
        ("ぼ", "bo", "hiragana", "b", false),
        // Hiragana - p (handakuten)
        ("ぱ", "pa", "hiragana", "p", false),
        ("ぴ", "pi", "hiragana", "p", false),
        ("ぷ", "pu", "hiragana", "p", false),
        ("ぺ", "pe", "hiragana", "p", false),
        ("ぽ", "po", "hiragana", "p", false),
        // Hiragana combos - k
        ("きゃ", "kya", "hiragana", "k", true),
        ("きゅ", "kyu", "hiragana", "k", true),
        ("きょ", "kyo", "hiragana", "k", true),
        // Hiragana combos - s
        ("しゃ", "sha", "hiragana", "s", true),
        ("しゅ", "shu", "hiragana", "s", true),
        ("しょ", "sho", "hiragana", "s", true),
        // Hiragana combos - t
        ("ちゃ", "cha", "hiragana", "t", true),
        ("ちゅ", "chu", "hiragana", "t", true),
        ("ちょ", "cho", "hiragana", "t", true),
        // Hiragana combos - n
        ("にゃ", "nya", "hiragana", "n", true),
        ("にゅ", "nyu", "hiragana", "n", true),
        ("にょ", "nyo", "hiragana", "n", true),
        // Hiragana combos - h
        ("ひゃ", "hya", "hiragana", "h", true),
        ("ひゅ", "hyu", "hiragana", "h", true),
        ("ひょ", "hyo", "hiragana", "h", true),
        // Hiragana combos - m
        ("みゃ", "mya", "hiragana", "m", true),
        ("みゅ", "myu", "hiragana", "m", true),
        ("みょ", "myo", "hiragana", "m", true),
        // Hiragana combos - r
        ("りゃ", "rya", "hiragana", "r", true),
        ("りゅ", "ryu", "hiragana", "r", true),
        ("りょ", "ryo", "hiragana", "r", true),
        // Hiragana combos - g
        ("ぎゃ", "gya", "hiragana", "g", true),
        ("ぎゅ", "gyu", "hiragana", "g", true),
        ("ぎょ", "gyo", "hiragana", "g", true),
        // Hiragana combos - z
        ("じゃ", "ja", "hiragana", "z", true),
        ("じゅ", "ju", "hiragana", "z", true),
        ("じょ", "jo", "hiragana", "z", true),
        // Hiragana combos - b
        ("びゃ", "bya", "hiragana", "b", true),
        ("びゅ", "byu", "hiragana", "b", true),
        ("びょ", "byo", "hiragana", "b", true),
        // Hiragana combos - p
        ("ぴゃ", "pya", "hiragana", "p", true),
        ("ぴゅ", "pyu", "hiragana", "p", true),
        ("ぴょ", "pyo", "hiragana", "p", true),
        // Katakana - vowel
        ("ア", "a", "katakana", "vowel", false),
        ("イ", "i", "katakana", "vowel", false),
        ("ウ", "u", "katakana", "vowel", false),
        ("エ", "e", "katakana", "vowel", false),
        ("オ", "o", "katakana", "vowel", false),
        // Katakana - k
        ("カ", "ka", "katakana", "k", false),
        ("キ", "ki", "katakana", "k", false),
        ("ク", "ku", "katakana", "k", false),
        ("ケ", "ke", "katakana", "k", false),
        ("コ", "ko", "katakana", "k", false),
        // Katakana - s
        ("サ", "sa", "katakana", "s", false),
        ("シ", "shi", "katakana", "s", false),
        ("ス", "su", "katakana", "s", false),
        ("セ", "se", "katakana", "s", false),
        ("ソ", "so", "katakana", "s", false),
        // Katakana - t
        ("タ", "ta", "katakana", "t", false),
        ("チ", "chi", "katakana", "t", false),
        ("ツ", "tsu", "katakana", "t", false),
        ("テ", "te", "katakana", "t", false),
        ("ト", "to", "katakana", "t", false),
        // Katakana - n
        ("ナ", "na", "katakana", "n", false),
        ("ニ", "ni", "katakana", "n", false),
        ("ヌ", "nu", "katakana", "n", false),
        ("ネ", "ne", "katakana", "n", false),
        ("ノ", "no", "katakana", "n", false),
        // Katakana - h
        ("ハ", "ha", "katakana", "h", false),
        ("ヒ", "hi", "katakana", "h", false),
        ("フ", "fu", "katakana", "h", false),
        ("ヘ", "he", "katakana", "h", false),
        ("ホ", "ho", "katakana", "h", false),
        // Katakana - m
        ("マ", "ma", "katakana", "m", false),
        ("ミ", "mi", "katakana", "m", false),
        ("ム", "mu", "katakana", "m", false),
        ("メ", "me", "katakana", "m", false),
        ("モ", "mo", "katakana", "m", false),
        // Katakana - y
        ("ヤ", "ya", "katakana", "y", false),
        ("ユ", "yu", "katakana", "y", false),
        ("ヨ", "yo", "katakana", "y", false),
        // Katakana - r
        ("ラ", "ra", "katakana", "r", false),
        ("リ", "ri", "katakana", "r", false),
        ("ル", "ru", "katakana", "r", false),
        ("レ", "re", "katakana", "r", false),
        ("ロ", "ro", "katakana", "r", false),
        // Katakana - w
        ("ワ", "wa", "katakana", "w", false),
        ("ヲ", "wo", "katakana", "w", false),
        // Katakana - n standalone
        ("ン", "n", "katakana", "n_standalone", false),
        // Katakana - g
        ("ガ", "ga", "katakana", "g", false),
        ("ギ", "gi", "katakana", "g", false),
        ("グ", "gu", "katakana", "g", false),
        ("ゲ", "ge", "katakana", "g", false),
        ("ゴ", "go", "katakana", "g", false),
        // Katakana - z
        ("ザ", "za", "katakana", "z", false),
        ("ジ", "ji", "katakana", "z", false),
        ("ズ", "zu", "katakana", "z", false),
        ("ゼ", "ze", "katakana", "z", false),
        ("ゾ", "zo", "katakana", "z", false),
        // Katakana - d
        ("ダ", "da", "katakana", "d", false),
        ("ヂ", "ji", "katakana", "d", false),
        ("ヅ", "zu", "katakana", "d", false),
        ("デ", "de", "katakana", "d", false),
        ("ド", "do", "katakana", "d", false),
        // Katakana - b
        ("バ", "ba", "katakana", "b", false),
        ("ビ", "bi", "katakana", "b", false),
        ("ブ", "bu", "katakana", "b", false),
        ("ベ", "be", "katakana", "b", false),
        ("ボ", "bo", "katakana", "b", false),
        // Katakana - p
        ("パ", "pa", "katakana", "p", false),
        ("ピ", "pi", "katakana", "p", false),
        ("プ", "pu", "katakana", "p", false),
        ("ペ", "pe", "katakana", "p", false),
        ("ポ", "po", "katakana", "p", false),
        // Katakana combos - k
        ("キャ", "kya", "katakana", "k", true),
        ("キュ", "kyu", "katakana", "k", true),
        ("キョ", "kyo", "katakana", "k", true),
        // Katakana combos - s
        ("シャ", "sha", "katakana", "s", true),
        ("シュ", "shu", "katakana", "s", true),
        ("ショ", "sho", "katakana", "s", true),
        // Katakana combos - t
        ("チャ", "cha", "katakana", "t", true),
        ("チュ", "chu", "katakana", "t", true),
        ("チョ", "cho", "katakana", "t", true),
        // Katakana combos - n
        ("ニャ", "nya", "katakana", "n", true),
        ("ニュ", "nyu", "katakana", "n", true),
        ("ニョ", "nyo", "katakana", "n", true),
        // Katakana combos - h
        ("ヒャ", "hya", "katakana", "h", true),
        ("ヒュ", "hyu", "katakana", "h", true),
        ("ヒョ", "hyo", "katakana", "h", true),
        // Katakana combos - m
        ("ミャ", "mya", "katakana", "m", true),
        ("ミュ", "myu", "katakana", "m", true),
        ("ミョ", "myo", "katakana", "m", true),
        // Katakana combos - r
        ("リャ", "rya", "katakana", "r", true),
        ("リュ", "ryu", "katakana", "r", true),
        ("リョ", "ryo", "katakana", "r", true),
        // Katakana combos - g
        ("ギャ", "gya", "katakana", "g", true),
        ("ギュ", "gyu", "katakana", "g", true),
        ("ギョ", "gyo", "katakana", "g", true),
        // Katakana combos - z
        ("ジャ", "ja", "katakana", "z", true),
        ("ジュ", "ju", "katakana", "z", true),
        ("ジョ", "jo", "katakana", "z", true),
        // Katakana combos - b
        ("ビャ", "bya", "katakana", "b", true),
        ("ビュ", "byu", "katakana", "b", true),
        ("ビョ", "byo", "katakana", "b", true),
        // Katakana combos - p
        ("ピャ", "pya", "katakana", "p", true),
        ("ピュ", "pyu", "katakana", "p", true),
        ("ピョ", "pyo", "katakana", "p", true),
        ("ファ", "fa", "katakana", "f", true),
        ("フィ", "fi", "katakana", "f", true),
        ("フェ", "fe", "katakana", "f", true),
        ("フォ", "fo", "katakana", "f", true),
        ("ヴ", "vu", "katakana", "v", false),
        ("ヴァ", "va", "katakana", "v", true),
        ("ヴィ", "vi", "katakana", "v", true),
        ("ヴェ", "ve", "katakana", "v", true),
        ("ヴォ", "vo", "katakana", "v", true),
        ("ティ", "ti", "katakana", "extended", true),
        ("ディ", "di", "katakana", "extended", true),
        ("トゥ", "tu", "katakana", "extended", true),
        ("ドゥ", "du", "katakana", "extended", true),
        ("ウィ", "wi", "katakana", "extended", true),
        ("ウェ", "we", "katakana", "extended", true),
        ("ウォ", "wo", "katakana", "extended", true),
        ("チェ", "che", "katakana", "extended", true),
        ("ジェ", "je", "katakana", "extended", true),
        ("シェ", "she", "katakana", "extended", true),
    ];

    conn.execute_batch("BEGIN")?;
    for (character, romaji, kana_type, row, is_combo) in kanas {
        stmt.execute(params![character, romaji, kana_type, row, is_combo])?;
    }
    conn.execute_batch("COMMIT")?;

    Ok(())
}
