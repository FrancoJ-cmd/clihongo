use rusqlite::Connection;
use rusqlite_migration::{M, Migrations};

pub fn run(conn: &mut Connection) -> Result<(), Box<dyn std::error::Error>> {
    let migrations = Migrations::new(vec![M::up(
        "
    CREATE TABLE words (
        id          INTEGER PRIMARY KEY,
        jmdict_id   INTEGER NOT NULL UNIQUE,
        freq_rank   INTEGER
    );

    CREATE TABLE word_kanji (
        id          INTEGER PRIMARY KEY,
        word_id     INTEGER NOT NULL REFERENCES words(id),
        kanji       TEXT NOT NULL,
        priority    INTEGER
    );

    CREATE TABLE word_readings (
        id          INTEGER PRIMARY KEY,
        word_id     INTEGER NOT NULL REFERENCES words(id),
        reading     TEXT NOT NULL,
        priority    INTEGER,
        is_common   BOOLEAN
    );

    CREATE TABLE word_senses (
        id          INTEGER PRIMARY KEY,
        word_id     INTEGER NOT NULL REFERENCES words(id),
        position    INTEGER NOT NULL
    );

    CREATE TABLE sense_glosses (
        id          INTEGER PRIMARY KEY,
        sense_id    INTEGER NOT NULL REFERENCES word_senses(id),
        lang        TEXT NOT NULL,
        gloss       TEXT NOT NULL
    );

    CREATE TABLE entity_codes (
        id          INTEGER PRIMARY KEY,
        kind        TEXT NOT NULL CHECK (kind IN ('pos', 'field', 'misc')),
        code        TEXT NOT NULL,
        description TEXT,
        UNIQUE (kind, code)
    );

    CREATE TABLE sense_codes (
        sense_id    INTEGER NOT NULL REFERENCES word_senses(id),
        code_id     INTEGER NOT NULL REFERENCES entity_codes(id),
        PRIMARY KEY (sense_id, code_id)
    );

    CREATE TABLE sentences (
        id              INTEGER PRIMARY KEY,
        tatoeba_id      INTEGER NOT NULL UNIQUE,
        japanese        TEXT NOT NULL,
        english         TEXT NOT NULL,
        has_audio       BOOLEAN NOT NULL
    );

    CREATE TABLE sentence_words (
        sentence_id     INTEGER NOT NULL REFERENCES sentences(id),
        word_id         INTEGER NOT NULL REFERENCES words(id),
        PRIMARY KEY (sentence_id, word_id)
    );

    CREATE TABLE documents (
        id     INTEGER PRIMARY KEY,
        source          TEXT NOT NULL,
        source_ref      TEXT NOT NULL,
        kind            TEXT NOT NULL CHECK (kind IN ('article', 'book', 'manga')),
        title           TEXT NOT NULL,
        author          TEXT,
        reading         TEXT,
        url             TEXT,
        lang            TEXT NOT NULL,
        license         TEXT,
        revision        TEXT,
        fetched_at      INTEGER NOT NULL,
        last_opened_at  INTEGER,
        last_position   INTEGER,
        shortcut        INTEGER NOT NULL DEFAULT 0 CHECK (shortcut IN (0, 1)),
        last_chapter    TEXT,
        UNIQUE(source, source_ref)
    );

    CREATE TABLE document_units (
        id     INTEGER PRIMARY KEY,
        document_id     INTEGER NOT NULL REFERENCES documents(id),
        position        INTEGER NOT NULL,
        kind            TEXT NOT NULL CHECK (kind IN ('heading', 'text', 'image')),
        text            TEXT,
        image_path      TEXT,
        level           INTEGER,
        UNIQUE(document_id, position),
        CHECK(
        (kind IN ('heading', 'text') AND text IS NOT NULL AND image_path IS NULL) OR
        (kind = 'image' AND image_path IS NOT NULL AND text IS NULL)
        )
    );

    CREATE TABLE document_notes (
        id              INTEGER PRIMARY KEY,
        document_id     INTEGER NOT NULL REFERENCES documents(id),
        unit_id         INTEGER NOT NULL REFERENCES document_units(id),
        char_start      INTEGER,
        char_end        INTEGER,
        selected_text   TEXT,
        label           TEXT,
        note            TEXT,
        created_at      INTEGER NOT NULL,
        updated_at      INTEGER NOT NULL,
        CHECK((char_start IS NULL) = (char_end IS NULL))
    );

    CREATE TABLE audio_files (
        id              INTEGER PRIMARY KEY,
        sentence_id     INTEGER NOT NULL REFERENCES sentences(id),
        audio_id        INTEGER NOT NULL UNIQUE,
        username        TEXT,
        license         TEXT,
        attribution     TEXT,
        filename        TEXT
    );

    CREATE TABLE kanas (
        id              INTEGER PRIMARY KEY,
        character       TEXT NOT NULL UNIQUE,
        romaji          TEXT NOT NULL,
        type            TEXT NOT NULL CHECK (type IN ('hiragana', 'katakana')),
        row             TEXT NOT NULL CHECK (row IN ('vowel','k','s','t','n','h','m','y','r','w','n_standalone','g','z','d','b','p','f','v','extended')),
        is_combo        BOOLEAN NOT NULL
    );

    CREATE TABLE kanjis (
        id              INTEGER PRIMARY KEY,
        character       TEXT NOT NULL UNIQUE,
        stroke_count    INTEGER,
        grade           INTEGER,
        jlpt_level      INTEGER
    );

    CREATE TABLE kanji_readings (
        id              INTEGER PRIMARY KEY,
        kanji_id        INTEGER NOT NULL REFERENCES kanjis(id),
        reading         TEXT NOT NULL,
        type            TEXT NOT NULL CHECK (type IN ('on', 'kun'))
    );

    CREATE TABLE kanji_meanings (
        id              INTEGER PRIMARY KEY,
        kanji_id        INTEGER NOT NULL REFERENCES kanjis(id),
        lang            TEXT NOT NULL,
        meaning         TEXT NOT NULL
    );

    CREATE TABLE cards (
        id              INTEGER PRIMARY KEY,
        card_type       TEXT NOT NULL CHECK (card_type IN ('word', 'hiragana', 'katakana', 'kanji', 'sentence_translate', 'sentence_listen')),
        word_id         INTEGER REFERENCES words(id),
        kana_id         INTEGER REFERENCES kanas(id),
        kanji_id        INTEGER REFERENCES kanjis(id),
        sentence_id     INTEGER REFERENCES sentences(id),
        prompt_side     TEXT NOT NULL CHECK (prompt_side IN ('character', 'romaji', 'meaning', 'reading', 'sentence', 'audio')),
        answer_side     TEXT NOT NULL CHECK (answer_side IN ('character', 'romaji', 'meaning', 'reading', 'translation', 'sentence')),
        sense_cursor    INTEGER NOT NULL DEFAULT 0,
        due_at          INTEGER NOT NULL,
        interval        REAL NOT NULL DEFAULT 1.0,
        ease            REAL NOT NULL DEFAULT 2.5,
        reviews         INTEGER NOT NULL DEFAULT 0,
        created_at      INTEGER NOT NULL,
        CHECK (
      (word_id IS NOT NULL AND kana_id IS NULL AND kanji_id IS NULL AND sentence_id IS NULL) OR
      (word_id IS NULL AND kana_id IS NOT NULL AND kanji_id IS NULL AND sentence_id IS NULL) OR
      (word_id IS NULL AND kana_id IS NULL AND kanji_id IS NOT NULL AND sentence_id IS NULL) OR
      (word_id IS NULL AND kana_id IS NULL AND kanji_id IS NULL AND sentence_id IS NOT NULL)
  )
    );

    CREATE TABLE sessions (
        id                  INTEGER PRIMARY KEY,
        mode                TEXT NOT NULL CHECK (mode IN ('flashcard', 'reading', 'listening', 'exam')),
        started_at          INTEGER NOT NULL,
        ended_at            INTEGER
    );

    CREATE TABLE review_log (
        id                  INTEGER PRIMARY KEY,
        card_id             INTEGER NOT NULL REFERENCES cards(id),
        session_id          INTEGER REFERENCES sessions(id),
        reviewed_at         INTEGER NOT NULL,
        rating              INTEGER NOT NULL,
        interval_before     REAL,
        interval_after      REAL,
        ease_before         REAL,
        ease_after          REAL
    );

    CREATE TABLE exam_attempts (
        id          INTEGER PRIMARY KEY,
        exam_id     TEXT NOT NULL,
        exam_title  TEXT NOT NULL,
        mode        TEXT NOT NULL CHECK (mode IN ('exam', 'study')),
        started_at  INTEGER NOT NULL,
        finished_at INTEGER
    );

    CREATE TABLE exam_answers (
        id          INTEGER PRIMARY KEY,
        attempt_id  INTEGER NOT NULL REFERENCES exam_attempts(id) ON DELETE CASCADE,
        paper       TEXT NOT NULL,
        part        INTEGER NOT NULL,
        question    INTEGER NOT NULL,
        chosen      INTEGER,
        correct     INTEGER,
        written     TEXT,
        UNIQUE (attempt_id, paper, part, question)
    );

    CREATE TABLE sentence_translations (
        id                  INTEGER PRIMARY KEY,
        sentence_id         INTEGER NOT NULL REFERENCES sentences(id),
        lang                TEXT NOT NULL,
        text                TEXT NOT NULL
    );

    CREATE TABLE intros (
        key                 TEXT PRIMARY KEY,
        completed_at        INTEGER NOT NULL
    );

    CREATE TABLE settings (
        key                 TEXT PRIMARY KEY,
        value               TEXT NOT NULL
    );

    CREATE INDEX idx_word_kanji_kanji            ON word_kanji(kanji);
    CREATE INDEX idx_word_kanji_word             ON word_kanji(word_id);
    CREATE INDEX idx_word_readings_reading       ON word_readings(reading);
    CREATE INDEX idx_word_readings_word          ON word_readings(word_id);
    CREATE INDEX idx_word_senses_word            ON word_senses(word_id);
    CREATE INDEX idx_word_freq                   ON words(freq_rank);
    CREATE INDEX idx_sense_glosses_sense         ON sense_glosses(sense_id);
    CREATE INDEX idx_sense_codes_code            ON sense_codes(code_id);

    CREATE INDEX idx_sentence_words_word         ON sentence_words(word_id);
    CREATE INDEX idx_audio_files_sentence        ON audio_files(sentence_id);
    CREATE INDEX idx_sentence_translations_sent  ON sentence_translations(sentence_id);
    CREATE INDEX idx_document_notes_docid        ON document_notes(document_id);
    CREATE INDEX idx_document_notes_unitid       ON document_notes(unit_id);
    CREATE INDEX idx_document_notes_label        ON document_notes(label);
    CREATE INDEX idx_documents_last_opened       ON documents(last_opened_at);

    CREATE INDEX idx_kanji_readings_kanji        ON kanji_readings(kanji_id);
    CREATE INDEX idx_kanji_meanings_kanji        ON kanji_meanings(kanji_id);
    CREATE INDEX idx_kanjis_grade                ON kanjis(grade);

    CREATE INDEX idx_cards_due                   ON cards(due_at);
    CREATE INDEX idx_cards_word                  ON cards(word_id);
    CREATE INDEX idx_cards_kana                  ON cards(kana_id);
    CREATE INDEX idx_cards_kanji                 ON cards(kanji_id);
    CREATE INDEX idx_cards_sentence              ON cards(sentence_id);
    CREATE INDEX idx_review_log_card             ON review_log(card_id);
    CREATE INDEX idx_review_log_session          ON review_log(session_id);

    CREATE INDEX idx_exam_attempts_exam          ON exam_attempts(exam_id);
    CREATE INDEX idx_exam_answers_attempt        ON exam_answers(attempt_id);
    ",
    )]);

    migrations.to_latest(conn)?;

    Ok(())
}
