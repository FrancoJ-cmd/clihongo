use clihongo::import::download;
use clihongo::reading::document::Measure;
use clihongo::reading::source::{self, Source};
use clihongo::reading::wikipedia::Wikipedia;

fn sources() -> Vec<Box<dyn Source>> {
    source::remote(download::client().expect("http client"))
}

#[test]
fn every_built_in_source_suggests_something() {
    for source in sources() {
        let listings = source
            .suggest(5)
            .unwrap_or_else(|error| panic!("{} suggest: {error}", source.id()));

        assert!(!listings.is_empty(), "{} suggested nothing", source.id());
        assert!(
            listings.iter().all(|listing| !listing.reference.is_empty()),
            "{} returned a listing with no reference",
            source.id()
        );
    }
}

#[test]
fn every_built_in_source_searches_and_fetches() {
    for source in sources() {
        let hits = source
            .search("日本", 3)
            .unwrap_or_else(|error| panic!("{} search: {error}", source.id()));

        assert!(!hits.is_empty(), "{} found nothing", source.id());

        let fetched = source
            .fetch(&hits[0].reference)
            .unwrap_or_else(|error| panic!("{} fetch: {error}", source.id()));

        assert!(!fetched.title.is_empty());
        assert!(
            fetched.units.len() > 1,
            "{} fetched {} units",
            source.id(),
            fetched.units.len()
        );
        assert_eq!(fetched.lang, "ja");
    }
}

#[test]
fn wikipedia_reports_a_revision_and_a_canonical_url() {
    let wikipedia = Wikipedia::new(download::client().unwrap());
    let fetched = wikipedia.fetch("東京").unwrap();

    assert_eq!(fetched.title, "東京");
    assert!(
        fetched
            .revision
            .is_some_and(|revision| revision.parse::<i64>().is_ok())
    );
    assert!(
        fetched
            .url
            .is_some_and(|url| url.starts_with("https://ja.wikipedia.org/wiki/"))
    );
    assert_eq!(fetched.reading.as_deref(), Some("とうきょう"));
}

#[test]
fn wikipedia_suggestions_are_ranked_and_free_of_chrome() {
    let wikipedia = Wikipedia::new(download::client().unwrap());
    let listings = wikipedia.suggest(25).unwrap();

    let views: Vec<i64> = listings
        .iter()
        .filter_map(|listing| match listing.measure {
            Some(Measure::Views(views)) => Some(views),
            _ => None,
        })
        .collect();

    assert_eq!(views.len(), listings.len());
    assert!(
        views.windows(2).all(|pair| pair[0] >= pair[1]),
        "not ranked"
    );
    assert!(
        !listings
            .iter()
            .any(|listing| listing.title == "メインページ")
    );
}

#[test]
fn a_missing_article_is_an_error_not_an_empty_document() {
    let wikipedia = Wikipedia::new(download::client().unwrap());

    assert!(
        wikipedia
            .fetch("Clihongo_ページが存在しない_12345")
            .is_err()
    );
}
