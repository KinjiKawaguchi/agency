use super::*;

#[test]
fn a_node_on_loopback_that_says_a_loopback_origin_is_reached_from_this_machine_only() {
    for (listen, url) in [
        ("127.0.0.1:4791", "http://127.0.0.1:4791"),
        ("127.0.0.1:4791", "http://localhost:4791"),
        ("localhost:4791", "http://127.0.0.1:4791/"),
        ("[::1]:4791", "http://[::1]:4791"),
        ("127.5.6.7:80", "http://LOCALHOST.:80"),
        ("127.0.0.1:4791", "http://agency.localhost:4791"),
        ("127.0.0.1:4791", "http://user@127.0.0.1:4791"),
    ] {
        assert!(
            is_reached_on_this_machine_only(listen, url),
            "{listen} {url}"
        );
    }
}

#[test]
fn a_node_that_others_can_reach_is_not() {
    for (listen, url, why) in [
        (
            "0.0.0.0:4791",
            "http://127.0.0.1:4791",
            "listens on every address",
        ),
        ("[::]:4791", "http://[::1]:4791", "listens on every address"),
        (
            "192.168.1.5:4791",
            "http://192.168.1.5:4791",
            "a local network address",
        ),
        (
            "127.0.0.1:4791",
            "https://agency.example",
            "a public origin: behind a proxy or a tunnel",
        ),
        (
            "127.0.0.1:4791",
            "http://192.168.1.5:4791",
            "a local network origin",
        ),
        (
            "127.0.0.1:4791",
            "https://user@agency.example/127.0.0.1",
            "loopback only in the path",
        ),
        (
            "127.0.0.1:4791",
            "https://127.0.0.1.example.com",
            "a name that starts like loopback",
        ),
        (
            "example.com:4791",
            "http://127.0.0.1:4791",
            "a name is not loopback",
        ),
        (
            "127.0.0.1:4791",
            "http://127.0.0.1@example.com",
            "loopback only as the user",
        ),
        ("", "", "nothing said"),
    ] {
        assert!(
            !is_reached_on_this_machine_only(listen, url),
            "{why}: {listen} {url}"
        );
    }
}
