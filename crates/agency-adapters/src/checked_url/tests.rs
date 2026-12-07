//! The check with a stand-in resolver that counts its calls and answers each in turn, and one connection against a
//! local listener that records what it was sent.
use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

/// A resolver answering `answers` in turn (the last one again after the end), and how many times it was asked.
fn answering(answers: Vec<Vec<&str>>) -> (Lookup, Arc<AtomicUsize>) {
    let asked = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&asked);
    let answers: Vec<Vec<IpAddr>> = answers
        .into_iter()
        .map(|one| {
            one.into_iter()
                .map(|address| address.parse().unwrap())
                .collect()
        })
        .collect();
    let lookup: Lookup = Arc::new(move |_host, port| {
        let at = counter
            .fetch_add(1, Ordering::SeqCst)
            .min(answers.len() - 1);
        let found: Vec<SocketAddr> = answers[at]
            .iter()
            .map(|address| SocketAddr::new(*address, port))
            .collect();
        Box::pin(async move { Ok(found) })
    });
    (lookup, asked)
}

async fn refused(url: &str, answer: Vec<&str>) -> (Result<CheckedUrl, UrlRefused>, usize) {
    let (lookup, asked) = answering(vec![answer]);
    let outcome = check(url, &lookup).await;
    (outcome, asked.load(Ordering::SeqCst))
}

#[tokio::test]
async fn a_name_that_resolves_to_this_machine_is_refused() {
    let (outcome, asked) = refused("https://plugin.example/status", vec!["127.0.0.1"]).await;
    assert_eq!(outcome.unwrap_err(), UrlRefused::NotPublic);
    assert_eq!(asked, 1);
}

#[tokio::test]
async fn a_name_is_refused_when_any_address_it_got_is_not_public_first_or_last() {
    for answer in [
        vec!["8.8.8.8", "10.0.0.1"],
        vec!["10.0.0.1", "8.8.8.8"],
        vec!["2606:4700::1", "::1"],
    ] {
        let (outcome, _) = refused("https://plugin.example/", answer.clone()).await;
        assert_eq!(outcome.unwrap_err(), UrlRefused::NotPublic, "{answer:?}");
    }
}

#[tokio::test]
async fn the_mapped_loopback_the_unspecified_shared_and_multicast_addresses_are_refused() {
    for address in [
        "::ffff:127.0.0.1",
        "64:ff9b::7f00:1",
        "0.0.0.0",
        "::",
        "100.64.0.1",
        "224.0.0.1",
        "ff02::1",
    ] {
        let (outcome, _) = refused("https://plugin.example/", vec![address]).await;
        assert_eq!(outcome.unwrap_err(), UrlRefused::NotPublic, "{address}");
    }
}

#[tokio::test]
async fn an_address_the_url_names_is_checked_without_a_lookup() {
    // Every form a url may write an address in: dotted, one decimal number, short, hex, octal, and IPv6 in brackets.
    for url in [
        "https://127.0.0.1/",
        "https://2130706433/",
        "https://127.1/",
        "https://0x7f.1/",
        "https://0x7f000001/",
        "https://0177.0.0.1/",
        "https://10.0x1.1/",
        "https://[::ffff:7f00:1]/",
        "https://[::ffff:127.0.0.1]/",
        "https://[::1]:8443/",
        "https://[0:0:0:0:0:0:0:1]/",
        "https://[64:ff9b::7f00:1]/",
        "https://[2001:0:4136:e378:8000:63bf:80ff:fffe]/",
    ] {
        let (outcome, asked) = refused(url, vec!["8.8.8.8"]).await;
        assert_eq!(outcome.unwrap_err(), UrlRefused::NotPublic, "{url}");
        assert_eq!(asked, 0, "{url}");
    }
    let (outcome, asked) = refused("https://8.8.8.8/", vec!["127.0.0.1"]).await;
    assert_eq!(
        outcome.unwrap().addresses,
        vec!["8.8.8.8:443".parse::<SocketAddr>().unwrap()]
    );
    assert_eq!(asked, 0);
}

#[tokio::test]
async fn only_https_with_no_user_information_is_taken() {
    for url in [
        "http://plugin.example/",
        "https://user@plugin.example/",
        "https://user:secret@plugin.example/",
        "not a url",
    ] {
        let (outcome, asked) = refused(url, vec!["8.8.8.8"]).await;
        assert_eq!(outcome.unwrap_err(), UrlRefused::NotHttps, "{url}");
        assert_eq!(asked, 0, "{url}");
    }
}

#[tokio::test]
async fn a_name_with_no_address_or_whose_lookup_fails_is_not_resolved() {
    let (outcome, _) = refused("https://plugin.example/", vec![]).await;
    assert_eq!(outcome.unwrap_err(), UrlRefused::NotResolved);
    let failing: Lookup =
        Arc::new(|_, _| Box::pin(async { Err(std::io::Error::other("no such name")) }));
    assert_eq!(
        check("https://plugin.example/", &failing)
            .await
            .unwrap_err(),
        UrlRefused::NotResolved
    );
}

#[tokio::test]
async fn a_name_that_answers_differently_the_second_time_keeps_the_first_checked_answer_and_each_connection_checks_again(
) {
    let (lookup, asked) = answering(vec![vec!["8.8.8.8"], vec!["127.0.0.1"]]);
    let checked = check("https://plugin.example:8443/status", &lookup)
        .await
        .unwrap();
    assert_eq!(asked.load(Ordering::SeqCst), 1);
    assert_eq!(
        checked.addresses,
        vec!["8.8.8.8:8443".parse::<SocketAddr>().unwrap()]
    );
    assert_eq!(
        check("https://plugin.example:8443/status", &lookup)
            .await
            .unwrap_err(),
        UrlRefused::NotPublic
    );
    assert_eq!(asked.load(Ordering::SeqCst), 2);
}

#[test]
fn the_words_of_a_refusal_name_no_address_and_no_part_of_the_url() {
    for refusal in [
        UrlRefused::NotHttps,
        UrlRefused::NotResolved,
        UrlRefused::NotPublic,
    ] {
        let words = refusal.words();
        assert!(
            !words.contains("plugin.example") && !words.contains("127.") && !words.contains("://"),
            "{words}"
        );
    }
}

/// A listener that answers each connection with `answer` and then holds it open, and records what each sent.
async fn listener(answer: &'static str) -> (SocketAddr, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let heard = Arc::new(Mutex::new(Vec::new()));
    let record = Arc::clone(&heard);
    tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            let record = Arc::clone(&record);
            tokio::spawn(async move {
                let mut bytes = vec![0; 8192];
                let read = stream.read(&mut bytes).await.unwrap_or(0);
                record
                    .lock()
                    .unwrap()
                    .push(String::from_utf8_lossy(&bytes[..read]).into_owned());
                let _ = stream.write_all(answer.as_bytes()).await;
                tokio::time::sleep(Duration::from_secs(30)).await;
            });
        }
    });
    (address, heard)
}

#[tokio::test]
async fn a_connection_goes_to_a_checked_address_through_no_proxy_sends_no_body_follows_no_redirect_and_reads_no_body(
) {
    let (elsewhere, heard_elsewhere) =
        listener("HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n").await;
    let (proxy, heard_by_proxy) = listener("HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n").await;
    let redirect: &'static str = Box::leak(
        format!("HTTP/1.1 302 Found\r\nLocation: http://{elsewhere}/\r\nContent-Length: 1000000\r\n\r\nsome of a body")
            .into_boxed_str(),
    );
    let (address, heard) = listener(redirect).await;
    // `plugin.example` resolves nowhere: the connection reaches the listener only through the checked address.
    let checked = CheckedUrl::pinned(
        &format!("http://plugin.example:{}/status", address.port()),
        vec![address],
    );
    // A builder that names a proxy, as the environment of the node's process may: the connection does not use it.
    let builder =
        reqwest::Client::builder().proxy(reqwest::Proxy::all(format!("http://{proxy}")).unwrap());

    let started = Instant::now();
    let reached = checked
        .reach_with(builder, Duration::from_secs(5))
        .await
        .unwrap();

    assert_eq!(reached.status, 302);
    assert!(
        started.elapsed() < Duration::from_secs(4),
        "the body of a million bytes was not waited for"
    );
    let sent = heard.lock().unwrap().clone();
    assert_eq!(sent.len(), 1);
    let (request, body) = sent[0].split_once("\r\n\r\n").unwrap();
    assert!(request.starts_with("GET /status HTTP/1.1\r\n"), "{request}");
    assert_eq!(body, "");
    let names: Vec<String> = request
        .lines()
        .skip(1)
        .map(|line| line.split(':').next().unwrap().to_ascii_lowercase())
        .collect();
    assert!(
        names.iter().all(|name| name == "host" || name == "accept"),
        "{names:?}"
    );
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(
        heard_elsewhere.lock().unwrap().is_empty(),
        "the redirect was followed"
    );
    assert!(
        heard_by_proxy.lock().unwrap().is_empty(),
        "the proxy was used"
    );
}
