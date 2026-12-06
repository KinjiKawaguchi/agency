//! The links of an author's text, by the rule of agency#2307: the cases of the web's `linkPieces.test.ts` and the
//! property of `shownHost.test.ts`, so that the desktop app makes a link of exactly what the web does.
use desktop_inbox::links::{authority_of, links, openable_url};
use regex::Regex;
use url::Url;

/// The written words of each link in `text`, in order.
fn linked(text: &str) -> Vec<&str> {
    links(text)
        .into_iter()
        .map(|link| &text[link.range])
        .collect()
}

#[test]
fn an_http_or_https_address_is_a_link_and_its_words_are_kept_as_written() {
    let text = "see https://example.com/a now";
    let found = links(text);
    assert_eq!(found.len(), 1);
    assert_eq!(&text[found[0].range.clone()], "https://example.com/a");
    assert_eq!(found[0].target, "https://example.com/a");
    assert_eq!(
        linked("see http://example.com and HTTPS://Example.com/x"),
        ["http://example.com", "HTTPS://Example.com/x"]
    );
    assert_eq!(
        links("HTTPS://Example.com/x")[0].target,
        "https://example.com/x"
    );
    assert_eq!(
        linked("https://example.com/a first"),
        ["https://example.com/a"]
    );
    assert!(links("nothing to open here").is_empty());
    assert!(links("").is_empty());
}

#[test]
fn the_punctuation_that_ends_a_sentence_and_a_closing_bracket_the_address_did_not_open_are_left_out()
 {
    for (text, link) in [
        ("see https://example.com/a.", "https://example.com/a"),
        ("(https://example.com/a)", "https://example.com/a"),
        ("https://example.com/a, then", "https://example.com/a"),
        ("https://example.com/a。次へ", "https://example.com/a"),
        ("https://example.com/w_(x) ok", "https://example.com/w_(x)"),
        ("[go](https://example.com/a)", "https://example.com/a"),
        ("[https://example.com/a]", "https://example.com/a"),
        ("https://example.com/a)b c", "https://example.com/a)b"),
        ("https://example.com/a]b c", "https://example.com/a]b"),
        ("https://example.com/[a] c", "https://example.com/[a]"),
    ] {
        assert_eq!(linked(text), [link], "{text}");
    }
}

#[test]
fn another_scheme_is_no_link() {
    for text in [
        "javascript:alert(1)",
        "mailto:a@example.com",
        "tel:123",
        "file:///x",
        "myapp://x",
        "data:text/html,x",
        "ftp://example.com/x",
    ] {
        assert_eq!(
            linked(&format!("go {text} now")),
            Vec::<&str>::new(),
            "{text}"
        );
        assert_eq!(openable_url(text), None, "{text}");
    }
}

#[test]
fn a_user_name_a_password_an_escape_a_bracket_or_a_backslash_in_the_host_is_no_link() {
    for text in [
        "https://example.com@evil.test/x",
        "https://user:pass@evil.test/",
        "https://@evil.test",
        "https://google.com%2Eevil.test/",
        "https://google.com%40evil.test/",
        "https://evil.test%2F.google.com/",
        "https://evil.test%23.google.com/",
        "https://evil.test%3F.google.com",
        "https://%65vil.test/",
        "https://example.com%/",
        "http://exa%6dple.com/x",
        "https://[::1]/",
        "https://example.com:/x",
        "https://example.com:80a/",
        "https://example.com:123456/",
        "https://exa_mple.com/",
        "https://-.test",
        "https://a..test/",
        "https://.test/",
        "https://-a.test/",
        "https://a-.test/",
        "https:///x",
        "https://a.b-/",
        "https://a.-b.test./",
        "https://./",
        "https://example.com:-1/",
        "https://good.test\\@evil.test/x",
    ] {
        assert_eq!(
            linked(&format!("see {text} now")),
            Vec::<&str>::new(),
            "{text}"
        );
        assert_eq!(openable_url(text), None, "{text}");
    }
}

#[test]
fn a_host_that_is_a_number_in_any_form_but_four_decimal_parts_is_no_link() {
    for text in [
        "https://0x7f.1/",
        "https://2130706433/",
        "https://127.1/",
        "https://017700000001/",
        "https://0x7f000001/",
        "https://0x7f.0.0.1/",
        "https://1.2.3/",
        "https://01.2.3.4/",
        "https://256.1.1.1/",
        "https://1.2.3.4./",
        "https://1.2.3.4.5/",
        "https://8/",
        "https://0x/",
        "https://1.2.3.0x4/",
        "https://example.0x1/",
        "https://example.12/",
    ] {
        assert_eq!(linked(text), Vec::<&str>::new(), "{text}");
    }
}

#[test]
fn this_machine_a_private_link_local_shared_or_reserved_network_or_a_name_that_is_not_the_internets_is_no_link()
 {
    for text in [
        "http://127.0.0.1/",
        "http://127.255.255.254:8080/x",
        "http://10.0.0.5/x",
        "http://10.255.255.255/",
        "http://172.16.0.1/",
        "http://172.31.255.255/",
        "http://192.168.1.1/",
        "http://169.254.169.254/",
        "http://0.0.0.0/",
        "http://0.1.2.3/",
        "http://localhost/",
        "http://LOCALHOST:8080/",
        "http://a.localhost/",
        "http://localhost./",
        "http://x.y.LocalHost/",
        "http://100.64.0.0/",
        "http://100.100.100.100/",
        "http://100.127.255.255/",
        "http://198.18.0.1/",
        "http://198.19.255.255/",
        "http://224.0.0.1/",
        "http://239.255.255.250/",
        "http://240.0.0.1/",
        "http://255.255.255.255/",
        "http://250.1.2.3:8080/x",
        "http://buildbox/",
        "http://buildbox./",
        "http://BUILDBOX:8080/x",
        "http://printer.local/",
        "http://a.b.LOCAL/",
        "http://local/",
        "http://home.arpa/",
        "http://router.home.arpa/",
        "http://app.internal/",
        "http://internal/",
        "http://nas.lan/",
        "http://lan/",
    ] {
        assert_eq!(linked(text), Vec::<&str>::new(), "{text}");
    }
}

#[test]
fn a_public_host_next_to_each_of_those_ranges_and_names_is_a_link() {
    for text in [
        "http://100.63.255.255/",
        "http://100.128.0.0/",
        "http://198.17.255.255/",
        "http://198.20.0.0/",
        "http://223.255.255.255/",
        "https://example.com/",
        "https://local.example.com/",
        "https://notlocal.test/",
        "https://lan.example.org/",
        "https://internal.example.org/",
        "https://x.myhome.arpa/",
        "https://a.b/",
        "https://8.8.8.8/",
        "http://172.15.255.255/",
        "http://172.32.0.1/",
        "https://192.169.0.1/",
        "https://169.255.0.1/",
        "https://1.2.3.4:8080/x",
        "https://localhost.example.com/",
        "https://notlocalhost.test/",
        "https://0.example.com/",
        "https://example.com:8080/x",
        "https://example.com:8/x",
        "http://Example.COM./x",
        "https://a-b.example.com/p%20q?x=%2F#f%23",
        "https://8.18.0.1/",
        "https://8.19.0.1/",
        "https://10.0.0.1.example.com/",
    ] {
        assert_eq!(linked(text), [text], "{text}");
    }
}

/// Unicode's White_Space characters as PropList.txt lists them, written out so that the test does not ask the code's
/// own class what white space is.
fn is_listed_white_space(code: u32) -> bool {
    matches!(code, 0x09..=0x0d | 0x20 | 0x85 | 0xa0 | 0x1680 | 0x2000..=0x200a | 0x2028 | 0x2029 | 0x202f | 0x205f | 0x3000)
}

#[test]
fn an_address_that_ends_in_its_host_is_a_link_only_when_white_space_the_end_sentence_punctuation_or_a_closing_bracket_follows()
 {
    let address_char = Regex::new(r"^[A-Za-z0-9\-._~:/?#\[\]@!$&'()*+,;=%]$").unwrap();
    let mut wrong = Vec::new();
    for code in 0x09..=0xffffu32 {
        let Some(char) = char::from_u32(code) else {
            continue;
        };
        if address_char.is_match(&char.to_string()) {
            continue;
        }
        let expected = if code < 0x80 {
            " \t\n\u{b}\u{c}\r\"}".contains(char)
        } else {
            is_listed_white_space(code)
        };
        for text in [
            format!("https://example.com{char}evil.test"),
            format!("https://example.com.{char}evil"),
        ] {
            let is_link = !links(&text).is_empty();
            if is_link != expected {
                wrong.push(format!(
                    "U+{code:04X} {}",
                    if is_link { "linked" } else { "not linked" }
                ));
            }
        }
    }
    // Every character that is decided wrongly is named, not only the first.
    assert_eq!(wrong, Vec::<String>::new());
    for char in ['\t', '\n', ' '] {
        assert_eq!(
            linked(&format!("https://example.com{char}x")),
            ["https://example.com"],
            "{char:?}"
        );
    }
    assert_eq!(linked("go to https://example.com"), ["https://example.com"]);
    assert!(linked("https://example.com:8080é").is_empty());
    assert_eq!(linked("https://example.com/é"), ["https://example.com/"]);
}

#[test]
fn a_host_that_a_letter_or_digit_outside_ascii_cuts_is_no_link() {
    for text in [
        "https://exаmple.com/x",
        "https://日本語.jp/",
        "https://a.bаd.com/",
        "https://a.b.аd/",
        "https://example.com٣/",
    ] {
        assert_eq!(linked(text), Vec::<&str>::new(), "{text}");
    }
    assert_eq!(
        linked("https://example.com/aを見て"),
        ["https://example.com/a"]
    );
}

/// A small deterministic generator (mulberry32, as the web's test has it), so that the same texts are tried on every
/// run.
struct Seeded(u32);

impl Seeded {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6d2b_79f5);
        let state = self.0;
        let mut mixed = (state ^ (state >> 15)).wrapping_mul(1 | state);
        mixed = mixed.wrapping_add((mixed ^ (mixed >> 7)).wrapping_mul(61 | mixed)) ^ mixed;
        f64::from(mixed ^ (mixed >> 14)) / 4_294_967_296.0
    }

    fn pick<'a>(&mut self, from: &[&'a str]) -> &'a str {
        from[(self.next() * from.len() as f64) as usize]
    }

    fn some<'a>(&mut self, from: &[&'a str], most: usize) -> Vec<&'a str> {
        let count = (self.next() * (most + 1) as f64) as usize;
        (0..count).map(|_| self.pick(from)).collect()
    }
}

const LABELS: [&str; 19] = [
    "example", "evil", "test", "com", "org", "a", "b", "x-y", "0x7f", "127", "1", "8", "256",
    "010", "а", "е", "日本", "é", "",
];
const TAILS: [&str; 29] = [
    ".",
    "-",
    "@",
    ":",
    "%2E",
    "%40",
    "\\",
    "/",
    "/a",
    "?q=1",
    "#f",
    "[",
    "]",
    "(",
    ")",
    "а",
    "ı",
    "٣",
    "é",
    " ",
    ". ",
    ", ",
    "_",
    "~",
    "!",
    "&",
    ":8080",
    "evil.test",
    "@evil.test",
];

/// A scheme, a host of one to four labels, a port or not, and a tail of the characters that could make it read as
/// another host, the first of them half the time one that is drawn small, joined to what is next to it, or not drawn.
fn texts(count: usize) -> Vec<String> {
    let unseen_or_joining = Regex::new(r"^[\p{Cf}\p{Cc}\p{Z}\p{Pd}\p{Po}\p{Mn}\p{Mc}]$").unwrap();
    let unseen: Vec<String> = (0..0x10000u32)
        .filter_map(char::from_u32)
        .map(String::from)
        .filter(|char| unseen_or_joining.is_match(char))
        .collect();
    let unseen: Vec<&str> = unseen.iter().map(String::as_str).collect();
    let mut next = Seeded(2307);
    (0..count)
        .map(|_| {
            let mut host = vec![next.pick(&LABELS)];
            host.extend(next.some(&LABELS, 3));
            let port = if next.next() < 0.2 {
                format!(":{}", (next.next() * 70_000.0) as u32)
            } else {
                String::new()
            };
            let first = if next.next() < 0.5 {
                next.pick(&unseen)
            } else {
                ""
            };
            let scheme = next.pick(&["https://", "http://", "HTTPS://"]);
            format!(
                "{scheme}{}{port}{first}{}",
                host.join("."),
                next.some(&TAILS, 3).concat()
            )
        })
        .collect()
}

/// The host and port a reader takes a link to name: what is written after `://` up to Unicode White_Space, the start of
/// a path, a query or a fragment, or a sign that ends a phrase, with a trailing dot or colon taken off, in small letters.
fn read_host(host_run: &Regex, text: &str) -> String {
    let rest = &text[text.find("://").unwrap() + 3..];
    let run = host_run.find(rest).map_or("", |found| found.as_str());
    run.trim_end_matches(['.', ':']).to_lowercase()
}

#[test]
fn a_link_names_the_host_it_opens_and_its_words_are_its_whole_target_for_every_text_the_generator_makes()
 {
    let host_run = Regex::new(r#"^[^\p{White_Space}/?#,;!'")\]}]*"#).unwrap();
    let port = Regex::new(r":[0-9]+$").unwrap();
    let mut count = 0;
    for text in texts(20_000) {
        for link in links(&text) {
            count += 1;
            let words = &text[link.range.clone()];
            let written = authority_of(words).trim_end_matches('.').to_lowercase();
            assert_eq!(
                read_host(&host_run, &text[link.range.start..]),
                written,
                "{text}"
            );
            let opened = Url::parse(&link.target).unwrap();
            let host = opened.host_str().unwrap().trim_end_matches('.').to_owned();
            let written_host = port.replace(&written, "").trim_end_matches('.').to_owned();
            assert_eq!(host, written_host, "{text}");
            assert_eq!(opened, Url::parse(words).unwrap(), "{text}");
        }
    }
    // The generator makes links too, or the property would hold of nothing.
    assert!(count > 500, "{count} links");
}

/// agency#2307's fixture: in one text, an `https` address is a link, a `javascript:` and a `file:` address are none,
/// and a Markdown link whose words differ from its target keeps its words as written, with the address a link of its
/// own, so the host it opens is what the reader sees.
#[test]
fn the_fixture_of_the_issue() {
    let text = "Plans: https://example.com/plans, javascript:alert(1), file:///etc/passwd and [the plans](https://docs.example.com/guide).";
    let found = links(text);
    assert_eq!(
        linked(text),
        [
            "https://example.com/plans",
            "https://docs.example.com/guide"
        ]
    );
    let markdown = Url::parse(&found[1].target).unwrap();
    assert_eq!(markdown.host_str(), Some("docs.example.com"));
    assert!(
        text[found[1].range.clone()].contains("docs.example.com"),
        "the link's words show its host"
    );
}
