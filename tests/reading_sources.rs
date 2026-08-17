mod common;

use clihongo::reading::document::Unit;
use clihongo::reading::{declared, feed, images, scrape};

fn staged(name: &str, body: &str) -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!("clihongo-desc-{}", std::process::id()));
    std::fs::create_dir_all(&root).expect("staging");

    let path = root.join(name);
    std::fs::write(&path, body).expect("write");
    path
}

fn refusal(path: &std::path::Path) -> String {
    match declared::read_descriptor(path) {
        Err(reason) => reason,
        Ok(_) => panic!("{} should have been refused", path.display()),
    }
}

fn text_of(units: &[Unit]) -> Vec<&str> {
    units
        .iter()
        .filter_map(|unit| match unit {
            Unit::Text(body) => Some(body.as_str()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_shift_jis_page_decodes_without_mojibake() {
    let (encoded, _, _) = encoding_rs::SHIFT_JIS.encode("吾輩は猫である。名前はまだ無い。");
    let decoded = scrape::decode(&encoded, None);

    assert_eq!(decoded, "吾輩は猫である。名前はまだ無い。");
    assert!(
        !decoded.contains('\u{fffd}'),
        "a japanese page that is not utf-8 must not come back as replacement characters"
    );
}

#[test]
fn the_charset_is_taken_from_the_document_when_the_header_is_silent() {
    let head =
        br#"<html><head><meta http-equiv="Content-Type" content="text/html; charset=Shift_JIS">"#;

    assert_eq!(scrape::sniff(head).as_deref(), Some("shift_jis"));
    assert_eq!(scrape::sniff(b"<html><head><title>x</title>"), None);

    let (body, _, _) = encoding_rs::EUC_JP.encode("日本語");
    let mut page = head.to_vec();
    page.extend_from_slice(&body);

    assert_eq!(
        scrape::decode(&page, Some("euc-jp")),
        format!("{}日本語", String::from_utf8_lossy(head)),
        "an explicit charset wins over what the document claims"
    );
}

#[test]
fn ruby_markup_becomes_a_separate_reading_track() {
    let page = r#"<html><body><div class="main_text">
        <ruby><rb>吾輩</rb><rp>（</rp><rt>わがはい</rt><rp>）</rp></ruby>は猫である。<br />
        <ruby><rb>見当</rb><rp>（</rp><rt>けんとう</rt><rp>）</rp></ruby>がつかぬ。
    </div></body></html>"#;

    let (units, reading) = scrape::units(page, "div.main_text").expect("units");
    let bodies = text_of(&units);

    assert_eq!(bodies, ["吾輩は猫である。", "見当がつかぬ。"]);

    let track = reading.expect("a reading track");
    let voices: Vec<&str> = track.lines().collect();

    assert_eq!(
        voices,
        ["わがはいは猫である。", "けんとうがつかぬ。"],
        "the reading track replaces the base text with its furigana, line for line"
    );
    assert!(
        !track.contains('（'),
        "the rp fallback parentheses are for browsers without ruby support, not for us"
    );
}

#[test]
fn one_container_is_split_into_paragraphs_but_many_elements_are_kept_apart() {
    let container = "<div id=body>one<br>two<br>three</div>";
    let (split, _) = scrape::units(container, "#body").expect("container");
    assert_eq!(text_of(&split), ["one", "two", "three"]);

    let many = "<div><p>one</p><h2>a heading</h2><p>two</p></div>";
    let (kept, _) = scrape::units(many, "div > *").expect("many");

    assert_eq!(text_of(&kept), ["one", "two"]);
    assert!(
        matches!(&kept[1], Unit::Heading { level: 2, text } if text == "a heading"),
        "an h2 among the matches stays a heading rather than becoming a paragraph"
    );
}

#[test]
fn a_selector_that_matches_nothing_is_empty_rather_than_an_error() {
    let (units, reading) = scrape::units("<p>hi</p>", "div.absent").expect("no match");

    assert!(units.is_empty());
    assert!(reading.is_none());
    assert!(scrape::units("<p>hi</p>", "!!!broken").is_err());
}

#[test]
fn relative_links_resolve_against_the_page_they_came_from() {
    let page = "https://www.aozora.gr.jp/index_pages/person148.html";

    assert_eq!(
        scrape::absolute("../cards/000148/card789.html", page).as_deref(),
        Some("https://www.aozora.gr.jp/cards/000148/card789.html")
    );
    assert_eq!(
        scrape::absolute("/about.html", page).as_deref(),
        Some("https://www.aozora.gr.jp/about.html")
    );
    assert_eq!(
        scrape::absolute("https://example.org/x", page).as_deref(),
        Some("https://example.org/x")
    );
    assert_eq!(
        scrape::absolute("//cdn.example.org/x", page).as_deref(),
        Some("https://cdn.example.org/x")
    );
}

#[test]
fn an_index_page_yields_absolute_references() {
    let page = r#"<ol><li><a href="../cards/1/card1.html">一夜</a></li>
                      <li><a href="../cards/1/card2.html">永日小品</a></li>
                      <li><a>no href</a></li></ol>"#;

    let found = scrape::links(
        page,
        "ol li a",
        "https://www.aozora.gr.jp/index_pages/p.html",
    )
    .expect("links");

    assert_eq!(found.len(), 2, "an anchor without an href is not a listing");
    assert_eq!(found[0].title, "一夜");
    assert_eq!(
        found[0].reference,
        "https://www.aozora.gr.jp/cards/1/card1.html"
    );
}

#[test]
fn an_rss_item_prefers_the_full_text_over_the_summary() {
    let source = r#"<?xml version="1.0"?><rss version="2.0"
        xmlns:content="http://purl.org/rss/1.0/modules/content/"><channel>
        <title>Feed</title>
        <item>
          <title>記事のタイトル</title>
          <link>https://example.jp/1</link>
          <description><![CDATA[<p>みじかい ようやく</p>]]></description>
          <content:encoded><![CDATA[<p>ぜんぶの ほんぶん</p>]]></content:encoded>
        </item>
        <item>
          <title>Summary only</title>
          <link>https://example.jp/2</link>
          <description>just a summary</description>
        </item>
        </channel></rss>"#;

    let entries = feed::parse(source);

    assert_eq!(entries.len(), 2, "the channel title is not an item");
    assert_eq!(entries[0].title, "記事のタイトル");
    assert!(
        entries[0].text().contains("ぜんぶの ほんぶん"),
        "content:encoded wins over description when both are present"
    );
    assert!(
        entries[1].text().contains("just a summary"),
        "an item with only a description still reads"
    );

    let listing = entries[0].listing();
    assert_eq!(listing.reference, "https://example.jp/1");
    assert!(
        !listing.snippet.unwrap_or_default().contains('<'),
        "the snippet is stripped of markup"
    );
}

#[test]
fn an_atom_entry_takes_its_link_from_the_href_attribute() {
    let source = r#"<?xml version="1.0"?><feed xmlns="http://www.w3.org/2005/Atom">
        <entry>
          <title>Atom title</title>
          <link rel="alternate" href="https://example.jp/atom-1"/>
          <summary>the summary</summary>
        </entry></feed>"#;

    let entries = feed::parse(source);

    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].link, "https://example.jp/atom-1");
    assert_eq!(entries[0].title, "Atom title");
}

#[test]
fn chapters_and_pages_only_make_sense_together() {
    let lone_chapters = staged(
        "lone-chapters.toml",
        r#"id = "x"
label = "X"
[search]
url = "https://e.org/s?q={query}"
items = "data"
reference = "slug"
title = "title"
[chapters]
url = "https://e.org/{reference}/c"
items = "data"
reference = "slug"
"#,
    );

    let reason = match declared::read_descriptor(&lone_chapters) {
        Err(reason) => reason,
        Ok(_) => panic!("a [chapters] block with no [pages] should be refused"),
    };
    assert!(
        reason.contains("[pages]"),
        "the message names the missing block: {reason}"
    );

    let neither = staged(
        "neither.toml",
        r#"id = "x"
label = "X"
[search]
url = "https://e.org/s?q={query}"
items = "data"
reference = "slug"
title = "title"
"#,
    );

    assert!(
        refusal(&neither).contains("[fetch]"),
        "a source that can list but not read is refused"
    );
}

#[test]
fn a_feed_descriptor_stands_alone_and_an_index_needs_a_scrape() {
    let mixed = staged(
        "mixed.toml",
        r#"id = "x"
label = "X"
[feed]
url = "https://e.org/rss"
[search]
url = "https://e.org/s?q={query}"
items = "data"
reference = "slug"
title = "title"
"#,
    );

    assert!(refusal(&mixed).contains("[feed]"));

    let bare_index = staged(
        "bare-index.toml",
        r#"id = "x"
label = "X"
[index]
url = "https://e.org/list"
items = "li a"
"#,
    );

    assert!(refusal(&bare_index).contains("[scrape]"));
}

#[test]
fn a_manga_descriptor_parses_and_declares_itself_serial() {
    let path = staged(
        "serial.toml",
        r#"id = "example-manga"
label = "Example"
kind = "manga"
referer = "https://example.org/"
[suggest]
url = "https://api.example.org/api/series"
items = "data"
reference = "slug"
title = "title"
[chapters]
url = "https://api.example.org/api/series/{reference}/chapters"
items = "data"
reference = "slug"
number = "number"
newest_first = true
[pages]
url = "https://api.example.org/api/series/{reference}/chapters/{chapter}"
items = "data.chapter.pages"
image = "url"
"#,
    );

    let descriptor = declared::read_descriptor(&path).expect("valid");

    assert_eq!(descriptor.id, "example-manga");
    assert!(descriptor.chapters.is_some());
    assert!(descriptor.pages.is_some());
    assert_eq!(descriptor.referer.as_deref(), Some("https://example.org/"));
}

#[test]
fn cache_folder_names_survive_references_that_are_not_filenames() {
    assert_eq!(images::slug("chapter-105"), "chapter-105");
    assert_eq!(images::slug("../../etc/passwd"), "etc-passwd");
    assert_eq!(images::slug("第一章"), "unnamed");
    assert_eq!(images::slug(""), "unnamed");
    assert!(
        images::slug(&"a".repeat(200)).len() <= 64,
        "a long reference cannot blow past filesystem name limits"
    );
}

#[test]
fn a_shortcut_is_a_pointer_with_no_units_and_remembers_the_chapter() {
    use clihongo::reading::document::Listing;
    use clihongo::reading::library;
    use clihongo::reading::local::Local;

    let conn = common::database();
    let listing = Listing {
        reference: "some-series".to_string(),
        title: "Some Series".to_string(),
        measure: None,
        snippet: None,
    };

    let id = library::shortcut(&conn, &Local, &listing, "ja").expect("shortcut");
    let row = library::document(&conn, id).expect("row");

    assert!(row.shortcut, "it is a pointer, not a stored document");
    assert_eq!(row.units, 0, "a shortcut holds no text of its own");
    assert_eq!(row.title, "Some Series");

    library::set_chapter(&conn, id, "chapter-12", 11).expect("resume point");
    let again = library::document(&conn, id).expect("row again");

    assert_eq!(again.last_chapter.as_deref(), Some("chapter-12"));
    assert_eq!(again.last_position, Some(11));

    let repeat = library::shortcut(&conn, &Local, &listing, "ja").expect("same series again");
    assert_eq!(
        repeat, id,
        "adding the same series twice does not duplicate it"
    );
}

#[test]
fn an_image_selector_reads_pages_out_of_markup() {
    let markup = r#"
        <html><body>
          <div class="webcomic-page"><img src="/pages/01.jpg" alt="1"></div>
          <div class="webcomic-page"><img data-src="pages/02.jpg" alt="2"></div>
          <div class="webcomic-page"><img srcset="https://cdn.example.org/03.jpg 1x, /big/03.jpg 2x"></div>
          <div class="sidebar"><img src="/advert.gif"></div>
        </body></html>
    "#;

    let found = scrape::images(
        markup,
        "div.webcomic-page img",
        "https://example.org/comic/ep01.html",
    )
    .expect("selector");

    assert_eq!(
        found,
        vec![
            "https://example.org/pages/01.jpg",
            "https://example.org/comic/pages/02.jpg",
            "https://cdn.example.org/03.jpg",
        ],
        "lazy-loading attributes count, srcset takes its first URL, and the sidebar is not a page"
    );
}

#[test]
fn a_comic_can_be_flat_with_no_chapter_layer() {
    let path = staged(
        "flat-comic.toml",
        r#"
id = "flat"
label = "Flat"
kind = "manga"

[index]
url = "https://example.org/episodes.html"
items = "a.episode"

[pages]
url = "{reference}"
images = "div.page img"
"#,
    );

    let descriptor = declared::read_descriptor(&path).expect("an index may pair with pages");

    assert!(
        descriptor.chapters.is_none(),
        "a flat comic has no chapter layer"
    );
    assert!(descriptor.pages.is_some());
}

#[test]
fn pages_must_say_how_to_find_the_images() {
    let path = staged(
        "pages-with-no-route.toml",
        r#"
id = "vague"
label = "Vague"

[suggest]
url = "https://example.org/list"
items = "data"
reference = "id"
title = "title"

[chapters]
url = "https://example.org/{reference}/chapters"
items = "data"
reference = "slug"

[pages]
url = "https://example.org/{chapter}"
"#,
    );

    let reason = refusal(&path);

    assert!(
        reason.contains("images") && reason.contains("items"),
        "the refusal should name both routes, got: {reason}"
    );
}

#[test]
fn chapters_may_be_scraped_from_html_instead_of_json() {
    let path = staged(
        "html-chapters.toml",
        r#"
id = "scraped-serial"
label = "Scraped Serial"
kind = "manga"

[suggest]
url = "https://example.org/api/series"
items = "data"
reference = "slug"
title = "title"

[chapters]
url = "https://example.org/series/{reference}"
links = "ul.chapters a"
newest_first = true

[pages]
url = "{chapter}"
images = "section img"
"#,
    );

    let descriptor = declared::read_descriptor(&path).expect("links is a valid chapter route");
    let chapters = descriptor.chapters.expect("chapters");

    assert_eq!(chapters.links.as_deref(), Some("ul.chapters a"));
    assert!(
        chapters.items.is_none() && chapters.reference.is_none(),
        "the JSON paths are not required once links is given"
    );
}

#[test]
fn an_absolute_reference_is_not_percent_encoded_into_the_url() {
    let whole_url = "https://www.example.org/ja/webcomic/ep01_Potion.html";

    assert_eq!(
        declared::fill("{reference}", &[("reference", whole_url)]),
        whole_url,
        "an index hands back absolute links; encoding one would destroy it"
    );

    assert_eq!(
        declared::fill(
            "https://example.org/{chapter}/",
            &[("chapter", "ep-1-\u{4e00}")]
        ),
        "https://example.org/ep-1-%E4%B8%80/",
        "a plain identifier is still percent-encoded"
    );

    assert_eq!(
        declared::fill(
            "https://example.org/s?q={query}",
            &[("query", "https://evil.example/")]
        ),
        "https://example.org/s?q=https%3A%2F%2Fevil.example%2F",
        "only reference and chapter pass URLs through — a search term never does"
    );
}

#[test]
fn removing_a_shipped_source_is_not_undone_on_the_next_launch() {
    let root = std::env::temp_dir().join(format!("clihongo-deliver-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);

    let shipped = [
        ("alpha.toml", "id = \"alpha\"\n"),
        ("beta.toml", "id = \"beta\"\n"),
    ];

    declared::deliver(&root, &shipped).expect("first launch");

    assert!(root.join("alpha.toml").is_file());
    assert!(root.join("beta.toml").is_file());

    std::fs::remove_file(root.join("beta.toml")).expect("the user removes a source");

    declared::deliver(&root, &shipped).expect("second launch");

    assert!(
        !root.join("beta.toml").exists(),
        "a source the user removed must stay removed"
    );
    assert!(
        root.join("alpha.toml").is_file(),
        "the others are untouched"
    );

    let later = [
        ("alpha.toml", "id = \"alpha\"\n"),
        ("beta.toml", "id = \"beta\"\n"),
        ("gamma.toml", "id = \"gamma\"\n"),
    ];

    declared::deliver(&root, &later).expect("a later release adds one");

    assert!(
        root.join("gamma.toml").is_file(),
        "a source added in a later version still arrives"
    );
    assert!(
        !root.join("beta.toml").exists(),
        "and that does not resurrect the removed one"
    );

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn every_shipped_descriptor_parses() {
    let folder = std::path::Path::new("assets/sources");
    let mut checked = 0;

    for entry in std::fs::read_dir(folder).expect("assets/sources") {
        let path = entry.expect("entry").path();
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();

        if !name.ends_with(".toml") && !name.ends_with(".toml.example") {
            continue;
        }

        declared::read_descriptor(&path)
            .unwrap_or_else(|reason| panic!("{name} does not parse: {reason}"));
        checked += 1;
    }

    assert!(checked >= 9, "expected the shipped set, found {checked}");
}
