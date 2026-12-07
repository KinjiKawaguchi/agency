//! The maintenance plugin against a fake GitHub: what it counts, what it shows when a half cannot be read, how it pages,
//! where the key goes, and that what it answers is taken by the node's reading of an answer.
use super::*;
use agency_core::plugins::built_in::is_reserved;
use agency_proto::explanation::{CellTone, Part, Tone};
use agency_proto::plugin::{read_answer, ReadAnswer};
use agency_proto::Timestamp;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use serde_json::json;
use std::sync::{Arc, Mutex};

const TOKEN: &str = "ghp_tok3n_value";
const NOW: &str = "2026-12-08T00:00:00Z";

#[derive(Default)]
struct Seen {
    targets: Mutex<Vec<String>>,
    authorizations: Mutex<Vec<Option<String>>>,
}

impl Seen {
    fn targets(&self) -> Vec<String> {
        self.targets.lock().unwrap().clone()
    }
}

/// A host that answers each target (`path?query`) as `reply` says, and notes what it was asked.
async fn host(
    reply: impl Fn(&str) -> Response + Send + Sync + Clone + 'static,
) -> (u16, Arc<Seen>) {
    let seen = Arc::new(Seen::default());
    let app = Router::new()
        .fallback(get(
            move |State(seen): State<Arc<Seen>>, headers: HeaderMap, uri: Uri| {
                let reply = reply.clone();
                async move {
                    let target = uri.path_and_query().unwrap().as_str().to_owned();
                    let authorization = headers
                        .get("authorization")
                        .map(|value| value.to_str().unwrap().to_owned());
                    seen.targets.lock().unwrap().push(target.clone());
                    seen.authorizations.lock().unwrap().push(authorization);
                    reply(&target)
                }
            },
        ))
        .with_state(Arc::clone(&seen));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (port, seen)
}

fn ok(body: serde_json::Value) -> Response {
    (StatusCode::OK, body.to_string()).into_response()
}

fn status(code: u16) -> Response {
    (
        StatusCode::from_u16(code).unwrap(),
        json!({"message": "words of GitHub"}).to_string(),
    )
        .into_response()
}

fn alert(severity: &str) -> serde_json::Value {
    json!({ "number": 1, "security_advisory": { "severity": severity, "summary": "A title of GitHub's" } })
}

fn pull(login: &str, created: &str) -> serde_json::Value {
    json!({ "user": { "login": login }, "created_at": created, "title": "Bump left-pad from 1 to 2" })
}

/// A fake in which `alerts` and `pulls` are what every repository has.
fn with(
    alerts: Vec<serde_json::Value>,
    pulls: Vec<serde_json::Value>,
) -> impl Fn(&str) -> Response + Clone {
    move |target: &str| {
        if target.contains("/dependabot/alerts") {
            ok(json!(alerts))
        } else {
            ok(json!(pulls))
        }
    }
}

fn plugin(port: u16) -> Maintenance {
    Maintenance::reading(Origin::loopback_for_tests(port))
}

fn settings(repos: &[&str]) -> BTreeMap<String, SettingValue> {
    let lines = repos.iter().map(|one| (*one).to_owned()).collect();
    BTreeMap::from([(
        repository::REPOSITORIES.to_owned(),
        SettingValue::Lines(lines),
    )])
}

fn request(settings: BTreeMap<String, SettingValue>) -> ReadRequest {
    ReadRequest::new(
        Id::parse("acme").unwrap(),
        Id::parse("app").unwrap(),
        settings,
        Timestamp::parse(NOW).unwrap(),
    )
}

async fn bytes(plugin: &Maintenance, repos: &[&str]) -> Vec<u8> {
    let key = BuiltInKey::new(TOKEN.to_owned());
    plugin
        .read(&request(settings(repos)), &[key])
        .await
        .unwrap()
}

async fn read(plugin: &Maintenance, repos: &[&str]) -> ReadAnswer {
    serde_json::from_slice(&bytes(plugin, repos).await).unwrap()
}

fn table(answer: &ReadAnswer) -> (Vec<Vec<String>>, Vec<CellTone>) {
    table_of(&answer.parts)
}

fn table_ja(answer: &ReadAnswer) -> (Vec<Vec<String>>, Vec<CellTone>) {
    table_of(
        &answer
            .translations
            .as_ref()
            .expect("a rendering in Japanese")
            .ja,
    )
}

fn table_of(parts: &[Part]) -> (Vec<Vec<String>>, Vec<CellTone>) {
    match &parts[0] {
        Part::Table { rows, tones, .. } => (rows.clone(), tones.clone().unwrap_or_default()),
        other => panic!("not a table: {other:?}"),
    }
}

fn measure(answer: &ReadAnswer, name: &str) -> Option<(String, Vec<(String, String)>)> {
    let found = answer.measures.iter().find(|one| one.id.as_str() == name)?;
    let items = found
        .items
        .iter()
        .map(|item| (item.name.clone(), item.value.as_str().to_owned()))
        .collect();
    Some((found.value.as_str().to_owned(), items))
}

fn tone(row: u32, column: u32, tone: Tone) -> CellTone {
    CellTone { row, column, tone }
}

#[tokio::test]
async fn it_counts_alerts_by_severity_and_the_updates_of_the_two_accounts() {
    let alerts = ["critical", "high", "high", "medium", "low", "low", "low"]
        .map(alert)
        .to_vec();
    let pulls = vec![
        pull("dependabot[bot]", "2026-12-05T00:00:00Z"),
        pull("renovate[bot]", "2026-12-01T00:00:00Z"),
        pull("alice", "2020-01-01T00:00:00Z"),
    ];
    let (port, _) = host(with(alerts, pulls)).await;
    let answer = read(&plugin(port), &["acme/app"]).await;
    let (rows, tones) = table(&answer);
    assert_eq!(rows, [["acme/app", "1", "2", "1", "3", "2, oldest 7 d"]]);
    assert_eq!(tones, [tone(0, 1, Tone::Warn), tone(0, 2, Tone::Warn)]);
    assert_eq!(
        measure(&answer, "urgent-alerts"),
        Some(("3".into(), vec![("acme/app".into(), "3".into())]))
    );
    let seven_days = (
        "604800".to_owned(),
        vec![("acme/app".to_owned(), "604800".to_owned())],
    );
    assert_eq!(measure(&answer, "oldest-update-seconds"), Some(seven_days));
    assert_eq!(answer.parts.len(), 1, "nothing was unread");
}

#[tokio::test]
async fn a_cell_of_none_open_is_good_and_one_open_is_warn() {
    let (port, _) = host(|target: &str| match target {
        t if t.starts_with("/repos/acme/web/dependabot/alerts") => ok(json!([alert("critical")])),
        t if t.contains("/dependabot/alerts") => ok(json!([alert("low")])),
        _ => ok(json!([])),
    })
    .await;
    let answer = read(&plugin(port), &["acme/app", "acme/web"]).await;
    let (_, tones) = table(&answer);
    let expected = [
        tone(0, 1, Tone::Good),
        tone(0, 2, Tone::Good),
        tone(1, 1, Tone::Warn),
        tone(1, 2, Tone::Good),
    ];
    assert_eq!(tones, expected);
}

#[tokio::test]
async fn the_figures_of_the_repositories_make_the_sum_and_the_largest_age() {
    let (port, _) = host(|target: &str| match target {
        t if t.starts_with("/repos/acme/web/dependabot") => {
            ok(json!([alert("high"), alert("high")]))
        }
        t if t.contains("/dependabot/alerts") => ok(json!([alert("critical")])),
        t if t.starts_with("/repos/acme/web/pulls") => {
            ok(json!([pull("renovate[bot]", "2026-11-28T00:00:00Z")]))
        }
        _ => ok(json!([pull("dependabot[bot]", "2026-12-07T00:00:00Z")])),
    })
    .await;
    let answer = read(&plugin(port), &["acme/app", "acme/web"]).await;
    let urgent = vec![
        ("acme/app".to_owned(), "1".to_owned()),
        ("acme/web".to_owned(), "2".to_owned()),
    ];
    assert_eq!(
        measure(&answer, "urgent-alerts"),
        Some(("3".to_owned(), urgent))
    );
    let ages = vec![
        ("acme/app".to_owned(), "86400".to_owned()),
        ("acme/web".to_owned(), "864000".to_owned()),
    ];
    assert_eq!(
        measure(&answer, "oldest-update-seconds"),
        Some(("864000".to_owned(), ages))
    );
}

#[tokio::test]
async fn a_half_that_cannot_be_read_is_said_so_and_never_0_and_its_measure_is_left_out() {
    let (port, _) = host(|target: &str| {
        if target.contains("/dependabot/alerts") {
            status(404)
        } else {
            ok(json!([pull("dependabot[bot]", "2026-12-07T00:00:00Z")]))
        }
    })
    .await;
    let answer = read(&plugin(port), &["acme/app"]).await;
    let (rows, tones) = table(&answer);
    let unread = "cannot be read";
    assert_eq!(
        rows,
        [["acme/app", unread, unread, unread, unread, "1, oldest 1 d"]]
    );
    assert_eq!(tones, [tone(0, 1, Tone::Warn), tone(0, 2, Tone::Warn)]);
    assert_eq!(measure(&answer, "urgent-alerts"), None);
    assert!(measure(&answer, "oldest-update-seconds").is_some());
    let note = "Alerts of 1 and update pull requests of 0 of the 1 repositories could not be read; they are not counted as 0.";
    assert!(
        matches!(&answer.parts[1], Part::Text { text, tone: Some(Tone::Warn), .. } if text == note)
    );
}

#[tokio::test]
async fn a_list_that_is_not_a_200_array_of_known_items_is_not_read() {
    for code in [401, 403, 404, 429, 500, 302] {
        let (port, _) = host(move |_| status(code)).await;
        let answer = read(&plugin(port), &["acme/app"]).await;
        assert!(measure(&answer, "urgent-alerts").is_none(), "{code}");
        assert!(
            measure(&answer, "oldest-update-seconds").is_none(),
            "{code}"
        );
    }
    for code in [401, 403, 404, 429, 500, 204] {
        let (port, _) =
            host(move |_| (StatusCode::from_u16(code).unwrap(), "[]").into_response()).await;
        let answer = read(&plugin(port), &["acme/app"]).await;
        assert!(
            measure(&answer, "urgent-alerts").is_none(),
            "{code} with an empty list"
        );
    }
    let not_lists = [
        json!({"message": "not an array"}),
        json!([{"security_advisory": {"severity": "catastrophic"}}]),
        json!([{"security_advisory": {}}]),
    ];
    for body in not_lists {
        let text = body.to_string();
        let served = text.clone();
        let (port, _) = host(move |_| (StatusCode::OK, served.clone()).into_response()).await;
        let answer = read(&plugin(port), &["acme/app"]).await;
        assert!(measure(&answer, "urgent-alerts").is_none(), "{text}");
    }
}

/// A fake whose every list is `total` critical alerts, in pages of the size asked (at most `cap`), with a `Link` when
/// `has_link`.
fn pages_of(total: usize, has_link: bool, cap: usize) -> impl Fn(&str) -> Response + Clone {
    move |target: &str| {
        if !target.contains("/dependabot/alerts") {
            return ok(json!([]));
        }
        let number = |name: &str| {
            let query = target.split_once('?').unwrap().1;
            let pair = query
                .split('&')
                .find_map(|pair| pair.strip_prefix(&format!("{name}=")));
            pair.unwrap().parse::<usize>().unwrap()
        };
        let (page, per_page) = (number("page"), number("per_page").min(cap));
        let before = (page - 1) * per_page;
        let here = total.saturating_sub(before).min(per_page);
        let body = json!(vec![alert("critical"); here]);
        let is_more = before + here < total;
        let mut response = (StatusCode::OK, body.to_string()).into_response();
        if has_link && is_more {
            let link = format!(
                "<http://127.0.0.1:1/elsewhere?page={}>; rel=\"next\"",
                page + 1
            );
            response.headers_mut().insert("link", link.parse().unwrap());
        }
        response
    }
}

#[tokio::test]
async fn a_long_list_is_read_page_by_page_with_or_without_a_link() {
    for has_link in [true, false] {
        let (port, seen) = host(pages_of(45, has_link, usize::MAX)).await;
        let answer = read(&plugin(port), &["acme/app"]).await;
        assert_eq!(
            measure(&answer, "urgent-alerts").unwrap().0,
            "45",
            "link {has_link}"
        );
        let alert_pages: Vec<String> = seen
            .targets()
            .into_iter()
            .filter(|one| one.contains("/alerts"))
            .collect();
        assert!(alert_pages.contains(
            &"/repos/acme/app/dependabot/alerts?state=open&per_page=20&page=3".to_owned()
        ));
    }
}

#[tokio::test]
async fn a_list_beyond_the_pages_it_reads_is_not_read_short() {
    let (port, seen) = host(pages_of(20 * 21, true, usize::MAX)).await;
    let answer = read(&plugin(port), &["acme/app"]).await;
    assert!(measure(&answer, "urgent-alerts").is_none());
    let asked = seen
        .targets()
        .into_iter()
        .filter(|one| one.contains("/alerts"))
        .count();
    assert_eq!(asked, 20);
}

#[tokio::test]
async fn a_link_to_another_origin_is_never_followed() {
    let (elsewhere, reached) = host(|_| ok(json!([alert("critical")]))).await;
    let (port, _) = host(move |target: &str| {
        let mut response = ok(json!([alert("low")]));
        if target.contains("/dependabot/alerts") && target.ends_with("page=1") {
            let link = format!("<http://127.0.0.1:{elsewhere}/steal>; rel=\"next\"");
            response.headers_mut().insert("link", link.parse().unwrap());
        }
        if target.ends_with("page=2") {
            return ok(json!([]));
        }
        response
    })
    .await;
    let answer = read(&plugin(port), &["acme/app"]).await;
    assert!(reached.targets().is_empty(), "the other origin was asked");
    assert_eq!(measure(&answer, "urgent-alerts").unwrap().0, "0");
}

#[tokio::test]
async fn the_key_is_in_the_one_header_and_in_no_url() {
    let (port, seen) = host(with(vec![], vec![])).await;
    let _ = bytes(&plugin(port), &["acme/app"]).await;
    let targets = seen.targets();
    assert_eq!(targets.len(), 2);
    assert!(targets
        .contains(&"/repos/acme/app/dependabot/alerts?state=open&per_page=20&page=1".to_owned()));
    assert!(targets.contains(&"/repos/acme/app/pulls?state=open&per_page=10&page=1".to_owned()));
    assert!(targets.iter().all(|one| !one.contains(TOKEN)));
    let expected = Some(format!("Bearer {TOKEN}"));
    assert!(seen
        .authorizations
        .lock()
        .unwrap()
        .iter()
        .all(|one| *one == expected));
}

#[tokio::test]
async fn the_answer_holds_no_word_of_githubs_and_is_taken_by_the_nodes_reading_of_an_answer() {
    let (port, _) = host(with(
        vec![alert("high")],
        vec![pull("dependabot[bot]", "2026-12-07T00:00:00Z")],
    ))
    .await;
    let bytes = bytes(&plugin(port), &["acme/app"]).await;
    let text = String::from_utf8(bytes.clone()).unwrap();
    for word in ["A title of GitHub", "left-pad", "dependabot[bot]"] {
        assert!(!text.contains(word), "{word}");
    }
    let kept = read_answer(&bytes, &[TOKEN]).unwrap();
    assert!(
        kept.translations.is_some(),
        "the node keeps both renderings"
    );
}

#[tokio::test]
async fn thirty_repositories_of_the_longest_names_are_an_answer_the_node_takes() {
    let repos: Vec<String> = (0..30)
        .map(|n| format!("{}/{}{n:02}", "o".repeat(39), "r".repeat(38)))
        .collect();
    let names: Vec<&str> = repos.iter().map(String::as_str).collect();
    assert!(
        names.iter().all(|one| one.len() == 80),
        "{}",
        names[0].len()
    );
    let (port, _) = host(with(
        vec![alert("low")],
        vec![pull("renovate[bot]", "2026-12-07T00:00:00Z")],
    ))
    .await;
    let bytes = bytes(&plugin(port), &names).await;
    assert!(read_answer(&bytes, &[TOKEN]).is_ok());
}

#[tokio::test]
async fn no_repository_asks_nothing_and_has_no_measure() {
    let (port, seen) = host(with(vec![], vec![])).await;
    let answer = read(&plugin(port), &[]).await;
    assert!(answer.measures.is_empty());
    assert!(seen.targets().is_empty());
}

#[tokio::test]
async fn a_read_without_its_key_or_with_settings_it_cannot_take_is_no_answer() {
    let (port, seen) = host(with(vec![], vec![])).await;
    let maintenance = plugin(port);
    let outcome = maintenance
        .read(&request(settings(&["acme/app"])), &[])
        .await;
    assert!(matches!(outcome, Err(PluginFailure::KeyMissing)));
    let key = [BuiltInKey::new(TOKEN.to_owned())];
    let outcome = maintenance
        .read(&request(settings(&["not a repository"])), &key)
        .await;
    assert!(matches!(outcome, Err(PluginFailure::Failed)));
    assert!(seen.targets().is_empty());
}

#[test]
fn the_settings_of_an_entry_are_checked_when_the_node_starts() {
    let check =
        |settings: BTreeMap<String, SettingValue>| plugin_without_host().check_settings(&settings);
    assert_eq!(check(settings(&["acme/app", "acme/web"])), Ok(()));
    assert_eq!(check(BTreeMap::new()), Ok(()));
    assert_eq!(
        check(settings(&["acme/app", "acme"])),
        Err(".repos[1] is not owner/name".to_owned())
    );
    let too_long = format!("{}/{}", "o".repeat(39), "r".repeat(41));
    assert_eq!(
        check(settings(&[too_long.as_str()])),
        Err(".repos[0] is not owner/name".to_owned())
    );
    let many: Vec<String> = (0..31).map(|n| format!("acme/app{n}")).collect();
    let many: Vec<&str> = many.iter().map(String::as_str).collect();
    assert_eq!(
        check(settings(&many)),
        Err(".repos names more than 30 repositories".to_owned())
    );
    let text = BTreeMap::from([(
        "repos".to_owned(),
        SettingValue::Text("acme/app".to_owned()),
    )]);
    assert_eq!(check(text), Err(".repos is not lines".to_owned()));
    let other = BTreeMap::from([("url".to_owned(), SettingValue::Text("https://x".to_owned()))]);
    assert_eq!(
        check(other),
        Err(".url is not a setting of this plugin".to_owned())
    );
}

fn plugin_without_host() -> Maintenance {
    Maintenance::of_github()
}

#[test]
fn it_is_known_by_its_reserved_id_with_one_key_and_offers_two_rules() {
    let maintenance = plugin_without_host();
    assert_eq!(maintenance.id().as_str(), "agency-maintenance");
    assert!(is_reserved(&maintenance.id()));
    assert_eq!(maintenance.key_count(), 1);
    let described = maintenance.describe();
    assert!(described.speaks_protocol());
    assert_eq!(described.settings.len(), 1);
    let limits: Vec<(&str, &str)> = described
        .rules
        .iter()
        .map(|rule| {
            (
                rule.measure.as_str(),
                rule.default.as_ref().unwrap().as_str(),
            )
        })
        .collect();
    assert_eq!(
        limits,
        [("urgent-alerts", "0"), ("oldest-update-seconds", "604800")]
    );
}

#[tokio::test]
async fn a_host_that_gives_pages_shorter_than_asked_is_read_to_the_end_by_its_link() {
    let (port, _) = host(pages_of(12, true, 5)).await;
    let answer = read(&plugin(port), &["acme/app"]).await;
    assert_eq!(measure(&answer, "urgent-alerts").unwrap().0, "12");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_rows_and_items_keep_the_order_of_the_entry_whichever_repository_answers_first() {
    let (port, _) = host(|target: &str| {
        if target.starts_with("/repos/acme/app/") {
            std::thread::sleep(Duration::from_millis(300));
        }
        ok(json!([]))
    })
    .await;
    let answer = read(&plugin(port), &["acme/app", "acme/web"]).await;
    let (rows, _) = table(&answer);
    assert_eq!(
        rows.iter().map(|row| row[0].as_str()).collect::<Vec<_>>(),
        ["acme/app", "acme/web"]
    );
    let (_, items) = measure(&answer, "urgent-alerts").unwrap();
    assert_eq!(
        items.iter().map(|item| item.0.as_str()).collect::<Vec<_>>(),
        ["acme/app", "acme/web"]
    );
}

#[test]
fn the_release_reads_the_api_of_github_and_no_other_host() {
    assert_eq!(GITHUB_HOST, "api.github.com");
}

#[tokio::test]
async fn an_update_whose_time_cannot_be_read_leaves_the_updates_not_read() {
    for opened in [json!("yesterday"), json!(null), json!(7)] {
        let pulls = vec![json!({ "user": { "login": "renovate[bot]" }, "created_at": opened })];
        let (port, _) = host(with(vec![], pulls)).await;
        let answer = read(&plugin(port), &["acme/app"]).await;
        let (rows, _) = table(&answer);
        assert_eq!(rows[0][5], "cannot be read", "{opened}");
        assert!(
            measure(&answer, "oldest-update-seconds").is_none(),
            "{opened}"
        );
    }
}

#[tokio::test]
async fn the_japanese_rendering_has_the_same_figures_and_tones_in_the_viewers_words() {
    let alerts = ["critical", "high", "high", "medium", "low", "low", "low"]
        .map(alert)
        .to_vec();
    let pulls = vec![
        pull("dependabot[bot]", "2026-12-05T00:00:00Z"),
        pull("renovate[bot]", "2026-12-01T00:00:00Z"),
    ];
    let (port, _) = host(with(alerts, pulls)).await;
    let answer = read(&plugin(port), &["acme/app"]).await;
    let (rows, tones) = table_ja(&answer);
    assert_eq!(
        rows,
        [["acme/app", "1", "2", "1", "3", "2 件、最古は 7 日前"]]
    );
    assert_eq!(
        tones,
        table(&answer).1,
        "the tones do not depend on the language"
    );
    let Some(translations) = &answer.translations else {
        panic!("none")
    };
    let Part::Table { title, columns, .. } = &translations.ja[0] else {
        panic!("no table")
    };
    assert_eq!(title.as_deref(), Some("保守の状態"));
    assert_eq!(columns, &["リポジトリ", "緊急", "高", "中", "低", "更新"]);
    assert_eq!(answer.measures.len(), 2, "the measures are given once");
}

#[tokio::test]
async fn a_half_that_cannot_be_read_is_said_so_in_japanese_too_and_never_0() {
    let (port, _) = host(|target: &str| {
        if target.contains("/dependabot/alerts") {
            status(403)
        } else {
            ok(json!([]))
        }
    })
    .await;
    let answer = read(&plugin(port), &["acme/app"]).await;
    let (rows, _) = table_ja(&answer);
    let unread = "読めません";
    assert_eq!(rows, [["acme/app", unread, unread, unread, unread, "0"]]);
    let note = "1 件のリポジトリのうち、アラートを読めなかったのは 1 件、更新のプルリクエストを読めなかったのは 0 件です。0 とは数えていません。";
    let ja = &answer.translations.as_ref().unwrap().ja;
    assert!(matches!(&ja[1], Part::Text { text, tone: Some(Tone::Warn), .. } if text == note));
}
