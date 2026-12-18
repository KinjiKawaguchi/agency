use super::*;
use proptest::prelude::*;

fn taken(text: &str) -> LibraryUrl {
    LibraryUrl::parse(text).unwrap_or_else(|why| panic!("{text}: {why}"))
}

fn refused(text: &str) -> String {
    match LibraryUrl::parse(text) {
        Ok(_) => panic!("{text} was taken"),
        Err(why) => why,
    }
}

#[test]
fn the_three_path_forms_are_taken_with_their_kind_and_segments() {
    let react = taken("https://cdn.jsdelivr.net/npm/react@18.3.1/umd/react.production.min.js");
    assert_eq!(react.host(), LibraryHost::Jsdelivr);
    assert_eq!(react.kind(), LibraryKind::Script);
    assert_eq!(
        react.path_segments(),
        ["npm", "react@18.3.1", "umd", "react.production.min.js"]
    );
    let scoped = taken("https://unpkg.com/@observablehq/plot@0.6.16/dist/plot.umd.min.js");
    assert_eq!(scoped.host(), LibraryHost::Unpkg);
    assert_eq!(
        scoped.path_segments(),
        ["@observablehq", "plot@0.6.16", "dist", "plot.umd.min.js"]
    );
    let style = taken("https://cdnjs.cloudflare.com/ajax/libs/normalize/8.0.1/normalize.min.css");
    assert_eq!(style.kind(), LibraryKind::Style);
    assert_eq!(
        style.path_segments(),
        ["ajax", "libs", "normalize", "8.0.1", "normalize.min.css"]
    );
    let font = taken(
        "https://cdn.jsdelivr.net/npm/@fontsource/inter@5.0.0/files/inter-latin-400-normal.woff2",
    );
    assert_eq!(font.kind(), LibraryKind::Font);
    let module = taken("https://unpkg.com/d3@7.9.0/dist/d3.min.mjs");
    assert_eq!(module.kind(), LibraryKind::Script);
    taken("https://cdn.jsdelivr.net/npm/chart.js@4.4.1-beta.2/dist/chart.umd.js");
}

#[test]
fn a_version_that_is_not_exact_is_refused() {
    for version in [
        "18",
        "18.3",
        "^18.3.1",
        "~18.3.1",
        "latest",
        "v18.3.1",
        "18.3.x",
        "018.3.1",
        "18.03.1",
        "18.3.1+build",
        "18.3.1-",
        "18.3.1-beta..1",
        "18.3.1-01",
        "",
    ] {
        let why = refused(&format!("https://unpkg.com/react@{version}/umd/react.js"));
        assert!(why.contains("version"), "{version}: {why}");
    }
    refused("https://unpkg.com/react/umd/react.js");
    refused("https://cdnjs.cloudflare.com/ajax/libs/normalize/latest/normalize.css");
}

#[test]
fn the_forms_that_build_code_or_read_the_authors_source_are_refused() {
    for text in [
        "https://cdn.jsdelivr.net/gh/acme/app@1.0.0/app.js",
        "https://cdn.jsdelivr.net/combine/npm/react@18.3.1/umd/react.js",
        "https://cdn.jsdelivr.net/wp/plugins/app/tags/1.0.0/app.js",
        "https://cdn.jsdelivr.net/npm/react@18.3.1/+esm",
        "https://unpkg.com/react@18.3.1/umd/react.js?module",
        "https://unpkg.com/react@18.3.1/umd/react.js?meta",
        "https://unpkg.com/react@18.3.1/umd/react.js#x",
        "https://esm.sh/react@18.3.1/umd/react.js",
        "https://cdn.tailwindcss.com/3.4.1/tailwind.js",
        "http://unpkg.com/react@18.3.1/umd/react.js",
        "https://UNPKG.com/react@18.3.1/umd/react.js",
        "https://unpkg.com:443/react@18.3.1/umd/react.js",
        "https://alice@unpkg.com/react@18.3.1/umd/react.js",
        "https://unpkg.com.acme.example/react@18.3.1/umd/react.js",
        "https://unpkg.com/react@18.3.1/umd/%2e%2e/react.js",
        "https://unpkg.com/react@18.3.1/umd/../react.js",
        "https://unpkg.com/react@18.3.1/umd//react.js",
        "https://unpkg.com/react@18.3.1/.hidden.js",
        "https://unpkg.com/react@18.3.1/umd\\react.js",
        "https://unpkg.com/react@18.3.1/",
        "https://unpkg.com/react@18.3.1",
        "https://unpkg.com/react@18.3.1/umd/react.json",
        "https://unpkg.com/react@18.3.1/umd/react.html",
        "https://unpkg.com/react@18.3.1/umd/react.JS",
        "https://unpkg.com/React@18.3.1/umd/react.js",
        "https://unpkg.com/.bin@1.0.0/x.js",
        "https://unpkg.com/@scope@1.0.0/x.js",
        "https://unpkg.com/a@b@1.0.0/x.js",
        "https://unpkg.com/react@18.3.1/umd/re act.js",
        "https://unpkg.com/react@18.3.1/umd/réact.js",
        "https://cdnjs.cloudflare.com/ajax/libs/-x/1.0.0/x.js",
        "https://cdnjs.cloudflare.com/ajax/libs/normalize/8.0.1",
        " https://unpkg.com/react@18.3.1/umd/react.js",
        "https://unpkg.com/react@18.3.1/umd/react.js ",
    ] {
        refused(text);
    }
}

#[test]
fn a_refusal_names_the_bound_it_passed() {
    let long = format!(
        "https://unpkg.com/react@18.3.1/{}.js",
        "a".repeat(LIBRARY_URL)
    );
    assert!(refused(&long).contains(&LIBRARY_URL.to_string()));
    let deep = format!(
        "https://unpkg.com/react@18.3.1/{}x.js",
        "a/".repeat(FILE_SEGMENTS)
    );
    assert!(refused(&deep).contains(&FILE_SEGMENTS.to_string()));
    let scope = "a".repeat(NAME);
    let named = format!("https://unpkg.com/@{scope}/b@1.0.0/x.js");
    assert!(refused(&named).contains(&NAME.to_string()));
}

#[test]
fn an_address_of_the_longest_length_is_taken_and_one_byte_more_is_not() {
    let prefix = "https://unpkg.com/react@18.3.1/";
    let segment = "a".repeat(SEGMENT);
    let last = LIBRARY_URL - prefix.len() - 2 * (SEGMENT + 1) - ".js".len();
    let at = format!("{prefix}{segment}/{segment}/{}.js", "a".repeat(last));
    assert_eq!(at.len(), LIBRARY_URL);
    taken(&at);
    let over = format!("{prefix}{segment}/{segment}/{}.js", "a".repeat(last + 1));
    assert_eq!(
        refused(&over),
        format!("a library's address is longer than {LIBRARY_URL} bytes")
    );
}

#[test]
fn a_scoped_name_at_its_bound_is_taken_and_one_byte_more_is_not() {
    // `@` + scope + `/` + name: 1 + 100 + 1 + 112 = 214.
    let (scope, name) = ("s".repeat(100), "n".repeat(112));
    taken(&format!("https://unpkg.com/@{scope}/{name}@1.0.0/x.js"));
    let longer = "n".repeat(113);
    let why = refused(&format!("https://unpkg.com/@{scope}/{longer}@1.0.0/x.js"));
    assert_eq!(
        why,
        format!("a library's package name is longer than {NAME} bytes")
    );
}

#[test]
fn a_version_at_its_bound_is_taken_and_one_byte_more_is_not() {
    let at = format!("1.0.0-{}", "a".repeat(SEGMENT - "1.0.0-".len()));
    assert_eq!(at.len(), SEGMENT);
    taken(&format!("https://unpkg.com/react@{at}/x.js"));
    let why = refused(&format!("https://unpkg.com/react@{at}a/x.js"));
    assert!(why.contains("version"), "{why}");
}

#[test]
fn ten_file_segments_are_taken_and_a_name_at_its_bound_is_taken() {
    taken(&format!(
        "https://unpkg.com/react@18.3.1/{}x.js",
        "a/".repeat(FILE_SEGMENTS - 1)
    ));
    taken(&format!(
        "https://unpkg.com/{}@1.0.0/x.js",
        "a".repeat(NAME)
    ));
}

/// The grammar written once more as a pattern of its own, apart from the code: every text it generates is taken.
fn the_pattern() -> String {
    let npm_name = r"[a-z0-9][a-z0-9._-]{0,8}";
    let identifier = r"(0|[1-9][0-9]{0,3}|[0-9A-Za-z-]{0,3}[A-Za-z-][0-9A-Za-z-]{0,3})";
    let number = r"(0|[1-9][0-9]{0,3})";
    let version = format!(r"{number}\.{number}\.{number}(-{identifier}(\.{identifier}){{0,2}})?");
    let segment = r"[A-Za-z0-9_-][A-Za-z0-9._-]{0,8}";
    let file = format!(r"({segment}/){{0,9}}{segment}\.(js|mjs|css|woff2)");
    let npm = format!(r"(@{npm_name}/)?{npm_name}@{version}/{file}");
    format!(
        r"(https://cdn\.jsdelivr\.net/npm/{npm}|https://unpkg\.com/{npm}|https://cdnjs\.cloudflare\.com/ajax/libs/[A-Za-z0-9][A-Za-z0-9._-]{{0,8}}/{version}/{file})"
    )
}

fn by_the_pattern() -> impl Strategy<Value = String> {
    proptest::string::string_regex(&the_pattern()).expect("the pattern compiles")
}

/// A text of the pattern with one byte put in, replaced or taken out, from the bytes that matter to an address.
fn near_the_pattern() -> impl Strategy<Value = String> {
    let bytes = prop::sample::select(b"/.@%?#+\\:-_ aZ09~!$&'()*,;=[]^`{|}\"<>\x00\x7f".to_vec());
    (
        by_the_pattern(),
        any::<prop::sample::Index>(),
        bytes,
        0..3u8,
    )
        .prop_map(|(text, at, byte, how)| {
            let mut bytes = text.into_bytes();
            let at = at.index(bytes.len() + 1);
            match how {
                0 => bytes.insert(at, byte),
                1 if at < bytes.len() => bytes[at] = byte,
                _ if at < bytes.len() => {
                    bytes.remove(at);
                }
                _ => bytes.push(byte),
            }
            String::from_utf8(bytes).unwrap_or_default()
        })
}

/// What every address taken keeps, whatever the text was: it is the host's prefix and its segments joined by `/`,
/// byte for byte, so that the address the node builds from the segments is the text that was checked; and it holds
/// none of the bytes that make a CDN read a query, a fragment, an escape or another path.
fn holds_what_is_taken(text: &str, url: &LibraryUrl) -> Result<(), TestCaseError> {
    let built = format!(
        "https://{}/{}",
        url.host().name(),
        url.path_segments().join("/")
    );
    prop_assert_eq!(&built, text);
    prop_assert_eq!(url.as_str(), text);
    let path = &text["https://".len()..];
    prop_assert!(!path.contains(['?', '#', '%', '+', '\\', ':', ' ']));
    prop_assert!(!path.contains("//") && !path.contains("/."));
    prop_assert!(LibraryHost::ALL
        .iter()
        .any(|host| text.starts_with(host.prefix())));
    let file = text.rsplit('/').next().unwrap_or_default();
    prop_assert_eq!(LibraryKind::of(file), Some(url.kind()));
    prop_assert!(text.len() <= LIBRARY_URL);
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2_000))]

    /// Property: every text of the grammar is taken, and kept as it was given.
    #[test]
    fn every_text_of_the_grammar_is_taken(text in by_the_pattern()) {
        let url = LibraryUrl::parse(&text);
        prop_assert!(url.is_ok(), "{text}: {:?}", url.err());
        holds_what_is_taken(&text, &url.expect("taken"))?;
    }

    /// Property: a text near the grammar (one byte changed) is either refused or still an address of the grammar.
    #[test]
    fn a_text_near_the_grammar_is_taken_only_as_an_address(text in near_the_pattern()) {
        if let Ok(url) = LibraryUrl::parse(&text) {
            holds_what_is_taken(&text, &url)?;
        }
    }

    /// Property: no text at all makes the parser panic, and what it takes holds the same.
    #[test]
    fn any_text_is_refused_or_holds(text in "\\PC{0,80}") {
        if let Ok(url) = LibraryUrl::parse(&text) {
            holds_what_is_taken(&text, &url)?;
        }
    }
}

const REACT: &str = "https://cdn.jsdelivr.net/npm/react@18.3.1/umd/react.production.min.js";

#[test]
fn a_page_names_a_library_by_its_whole_address_and_never_by_the_start_of_another() {
    let react = taken(REACT);
    for named in [
        format!("<script src=\"{REACT}\"></script>"),
        format!("<script src='{REACT}'>"),
        format!("x {REACT}"),
        REACT.to_owned(),
        format!("{REACT} and {REACT}.css"),
    ] {
        assert!(react.is_named_in(&named), "{named}");
    }
    for not_named in [
        String::new(),
        "<script src=\"https://cdn.jsdelivr.net/npm/react@18.3.1/umd/\">".to_owned(),
        format!("{REACT}.css"),
        format!("{REACT}.map"),
        format!("{REACT}-x"),
        format!("{REACT}_x"),
        format!("{REACT}/x.js"),
        format!("{REACT}%2e"),
        format!("{REACT}+esm"),
        REACT.replace("18.3.1", "18.3.2"),
    ] {
        assert!(!react.is_named_in(&not_named), "{not_named}");
    }
}

proptest! {
    /// Whatever stands around an address, a page names it exactly when the byte after it does not go on a name.
    #[test]
    fn an_address_in_a_page_is_named_unless_the_text_goes_on_in_a_names_bytes(
        before in "[ -~]{0,40}",
        after in "[ -~]{0,40}",
    ) {
        let react = taken(REACT);
        let html = format!("{before}{REACT}{after}");
        let goes_on = after.bytes().next().is_some_and(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-' | b'/' | b'%' | b'+'));
        // The text before the address can hold the address again, so only a text that does not is judged by the byte after.
        prop_assume!(!before.contains(REACT) && !after.contains(REACT));
        prop_assert_eq!(react.is_named_in(&html), !goes_on);
    }

    /// A page that does not hold the address's text names nothing.
    #[test]
    fn a_page_without_the_text_of_an_address_names_nothing(html in "[ -~]{0,200}") {
        prop_assume!(!html.contains(REACT));
        prop_assert!(!taken(REACT).is_named_in(&html));
    }
}
