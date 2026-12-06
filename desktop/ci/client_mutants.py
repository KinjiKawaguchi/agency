"""Prove the desktop read boundary's deciding lines in hosted native CI."""
import os
import pathlib
import subprocess
import sys

assert os.environ.get("CI") == "true", "Desktop tests run in GitHub CI only"
root = pathlib.Path(__file__).resolve().parents[1]
source = root / "crates" / "desktop-client" / "src"
output = root / "artifacts"
output.mkdir(exist_ok=True)
cases = [
    ("startup", "lib.rs", "about.check(&self.identity).require_compatible()?;", "let _ = about;",
     "below_the_app_floor_stops_before_me_and_team_reads"),
    ("app-api", "about.rs", "if CLIENT_API < oldest {", "if false && CLIENT_API < oldest {",
     "an_api_floor_alone_requires_the_app_update"),
    ("node-api", "about.rs", "if CLIENT_API > current {", "if false && CLIENT_API > current {",
     "api_range_is_checked_before_platform_floor_and_stops_inbox_reads"),
    ("platform-floor", "about.rs", "self.oldest_app.get(platform.name())", 'self.oldest_app.get("ios")',
     "both_desktop_floors_are_numeric_and_only_the_matching_platform_counts"),
    ("identity-header", "transport.rs", '.header("x-agency-client", identity.header())', "",
     "development_http_reads_shared_fixtures_with_both_headers_on_every_request"),
    ("api-header", "transport.rs", '.header("x-agency-client-api", CLIENT_API.to_string())', "",
     "development_http_reads_shared_fixtures_with_both_headers_on_every_request"),
    ("redirect", "transport.rs", ".redirect(Policy::none())", ".redirect(Policy::limited(10))",
     "redirects_never_reach_a_second_origin"),
    ("deadline", "transport.rs", ".timeout(deadline)", "",
     "a_trickling_body_cannot_extend_the_whole_response_deadline"),
    ("token-redirect", "signed_in.rs", ".redirect(Policy::none())", ".redirect(Policy::limited(10))",
     "no_redirect_is_followed_so_no_second_origin_sees_the_token"),
    ("token-header", "signed_in.rs", ".header(TOKEN_HEADER, self.token.0.clone())", "",
     "every_read_carries_the_token_and_both_identity_headers"),
    ("token-shown", "signed_in.rs", 'out.write_str("Token(…)")', "out.write_str(self.0.to_str().unwrap_or_default())",
     "a_token_is_never_shown_and_is_sent_only_in_its_header"),
    ("token-sensitive", "signed_in.rs", "value.set_sensitive(true);", "", "the_token_header_is_marked_sensitive"),
    ("token-length", "signed_in.rs", "(1..=MAX_TOKEN_BYTES).contains(&text.len())", "!text.is_empty()",
     "a_token_is_visible_ascii_without_space_and_bounded"),
    ("origin-username", "origin.rs", "|| !url.username().is_empty()", "|| false",
     "node_origins_are_https_or_a_local_http_node_and_nothing_else"),
    ("origin-scheme", "origin.rs", 'url.scheme() == "http" && is_loopback', 'url.scheme() == "http"',
     "node_origins_are_https_or_a_local_http_node_and_nothing_else"),
    ("origin-path", "origin.rs", '|| url.path() != "/"', "",
     "node_origins_are_https_or_a_local_http_node_and_nothing_else"),
    ("http-bound", "transport.rs", "if body.len() > MAX_RESPONSE_BYTES {", "if false {",
     "response_limit_is_inclusive_and_an_excess_byte_is_refused"),
    ("transport-bound", "lib.rs", "if response.body.len() > MAX_RESPONSE_BYTES {", "if false {",
     "oversized_transport_answers_are_refused_before_json_decoding"),
    ("development-port", "transport.rs", "(4700..=4799).contains(&port)", "port > 0",
     "development_addresses_are_literal_loopback_and_only_the_test_ports"),
    ("team-identity", "lib.rs", "team.check(route)?;", "let _ = route;",
     "swapped_team_answers_are_refused_even_when_the_combined_membership_matches"),
    ("failed-team", "lib.rs", ".filter_map(|(org, team, read)| read.err().map(|error| FailedTeam { org, team, error }))",
     ".filter_map(|(_, _, _)| None::<FailedTeam>)", "the_teams_read_are_kept_when_another_teams_read_fails"),
    ("mine", "inbox/mod.rs", "team.mine.contains(&request.id) && ", "",
     "requests_rely_on_mine_and_waiting_without_guessing_unknown_permissions"),
    ("mine", "inbox/mod.rs", "team.mine.contains(&request.id) && ", "",
     "a_request_relayed_to_the_owner_is_listed_only_through_mine"),
    ("printable-me", "inbox/mod.rs", "made_printable(serde_json::from_slice(bytes)",
     "std::convert::identity(serde_json::from_slice(bytes)", "the_nodes_names_titles_and_texts_are_read_printable_from_both_answers"),
    ("printable-team", "lib.rs", "serde_json::from_value(made_printable(", "serde_json::from_value(std::convert::identity(",
     "the_nodes_names_titles_and_texts_are_read_printable_from_both_answers"),
    ("printable-document", "printable.rs", '\n    "document",\n', '\n    "document-",\n',
     "each_key_of_the_lists_is_made_printable_by_its_own_kind"),
    ("printable-detail", "printable.rs", '\n    "detail",\n', '\n    "detail-",\n',
     "each_key_of_the_lists_is_made_printable_by_its_own_kind"),
    ('printable-default', "printable.rs", 'Value::String(text) => Value::String(printable(&text)),', 'Value::String(text) => Value::String(text),',
     'only_identifiers_are_left_as_given_and_an_unnamed_key_is_printable'),
    ('printable-identifier-shape', "printable.rs", ' && is_identifier(&inside)', '',
     'only_identifiers_are_left_as_given_and_an_unnamed_key_is_printable'),
    ('printable-identifier-list', 'printable.rs', 'items.iter().all(Value::is_string)', 'items.iter().any(Value::is_string)',
     'only_identifiers_are_left_as_given_and_an_unnamed_key_is_printable'),
    ('printable-option-text', "printable.rs", '&& !(is_option && key == "text")', '&& true',
     'an_options_text_is_one_line_and_other_texts_keep_their_lines'),
    ('printable-options', "printable.rs", 'walk(other, key == OPTIONS)', 'walk(other, false)',
     'an_options_text_is_one_line_and_other_texts_keep_their_lines'),
    ('printable-identifier-id', "printable.rs", '\n    "id",\n', '\n    "id-",\n',
     'only_identifiers_are_left_as_given_and_an_unnamed_key_is_printable'),
    ('printable-identifier-org', "printable.rs", '\n    "org",\n', '\n    "org-",\n',
     'only_identifiers_are_left_as_given_and_an_unnamed_key_is_printable'),
    ('printable-identifier-team', "printable.rs", '\n    "team",\n', '\n    "team-",\n',
     'only_identifiers_are_left_as_given_and_an_unnamed_key_is_printable'),
    ('printable-identifier-viewer', "printable.rs", '\n    "viewer",\n', '\n    "viewer-",\n',
     'only_identifiers_are_left_as_given_and_an_unnamed_key_is_printable'),
    ('printable-identifier-by', "printable.rs", '\n    "by",\n', '\n    "by-",\n',
     'only_identifiers_are_left_as_given_and_an_unnamed_key_is_printable'),
    ('printable-identifier-key', "printable.rs", '\n    "key",\n', '\n    "key-",\n',
     'only_identifiers_are_left_as_given_and_an_unnamed_key_is_printable'),
    ('printable-identifier-mine', "printable.rs", '\n    "mine",\n', '\n    "mine-",\n',
     'only_identifiers_are_left_as_given_and_an_unnamed_key_is_printable'),
    ('printable-identifier-waitingonviewer', "printable.rs", '\n    "waitingOnViewer",\n', '\n    "waitingOnViewer-",\n',
     'only_identifiers_are_left_as_given_and_an_unnamed_key_is_printable'),
    ('printable-identifier-blocks', "printable.rs", '\n    "blocks",\n', '\n    "blocks-",\n',
     'only_identifiers_are_left_as_given_and_an_unnamed_key_is_printable'),
    ('printable-text-about', "printable.rs", '\n    "about",\n', '\n    "about-",\n',
     'each_key_of_the_lists_is_made_printable_by_its_own_kind'),
    ('printable-text-whynow', "printable.rs", '\n    "whyNow",\n', '\n    "whyNow-",\n',
     'each_key_of_the_lists_is_made_printable_by_its_own_kind'),
    ('printable-text-ifnobodydecides', "printable.rs", '\n    "ifNobodyDecides",\n', '\n    "ifNobodyDecides-",\n',
     'each_key_of_the_lists_is_made_printable_by_its_own_kind'),
    ('printable-text-meaning', "printable.rs", '\n    "meaning",\n', '\n    "meaning-",\n',
     'each_key_of_the_lists_is_made_printable_by_its_own_kind'),
    ('printable-text-fallback', "printable.rs", '\n    "fallback",\n', '\n    "fallback-",\n',
     'each_key_of_the_lists_is_made_printable_by_its_own_kind'),
    ("rich-requests", "lib.rs", ".is_some_and(|about| about.has_capability(RICH_REQUESTS));", ".is_some();",
     "an_explanation_is_kept_only_from_a_node_that_lists_rich_requests"),
    ("rich-dropped", "lib.rs", "Ok(if is_rich {", "Ok(if true {",
     "an_explanation_is_kept_only_from_a_node_that_lists_rich_requests"),
    ("printable-lines", "printable.rs", "marked(text, &SET.text_keeps)", "marked(text, &[])",
     "every_case_of_the_shared_file_is_drawn_as_it_says"),
    ("printable-flags", "printable.rs", ".find(|kept| rest.starts_with(kept))", ".find(|_| false)",
     "every_case_of_the_shared_file_is_drawn_as_it_says"),
    ("waiting", "inbox/mod.rs", " && request.waits_for_owner()", "",
     "requests_rely_on_mine_and_waiting_without_guessing_unknown_permissions"),
    ("guest", "inbox/mod.rs", 'object.contains_key("guest")', "false",
     "every_guest_field_shape_removes_owner_only_changes_before_decoding"),
    ("required-mine", "inbox/mod.rs", "    pub mine: Vec<String>,", "    #[serde(default)]\n    pub mine: Vec<String>,",
     "missing_arrays_missing_source_and_bad_replicas_are_not_empty_success"),
    ("replica-error", "inbox/wire.rs", "    pub error: Option<String>,", "    #[serde(skip)]\n    pub error: Option<String>,",
     "replica_error_keeps_its_view_kind_and_both_timestamps"),
    ("replica-time", "inbox/mod.rs", "self.source.tried_at.is_none()", "false",
     "missing_arrays_missing_source_and_bad_replicas_are_not_empty_success"),
    ("unknown-source", "inbox/wire.rs", "_ => SourceKind::Unknown,", "_ => SourceKind::Local,",
     "replica_error_keeps_its_view_kind_and_both_timestamps"),
    ("signin-bind", "signin/loopback.rs", "TcpListener::bind((Ipv4Addr::LOCALHOST, 0))",
     "TcpListener::bind((Ipv4Addr::UNSPECIFIED, 0))", "the_listener_is_bound_to_127_0_0_1_only"),
    ("signin-state", "signin/loopback.rs", " && state_matches)", " && (state_matches || true))",
     "only_this_sign_ins_callback_ends_the_wait_and_the_port_closes_after_it"),
    ("signin-path", "signin/loopback.rs", 'target.strip_prefix("/callback?")?', "target.split_once('?')?.1",
     "only_this_sign_ins_callback_ends_the_wait_and_the_port_closes_after_it"),
    ("signin-method", "signin/loopback.rs", 'method != "GET" || ', "",
     "only_this_sign_ins_callback_ends_the_wait_and_the_port_closes_after_it"),
    ("signin-code-shape", "signin/loopback.rs", "(is_secret_text(code) && ", "(true && ",
     "only_this_sign_ins_callback_ends_the_wait_and_the_port_closes_after_it"),
    ("signin-wait", "signin/loopback.rs", "if Instant::now() >= end {", "if Instant::now() >= end + Duration::from_secs(5) {",
     "with_no_callback_the_wait_ends_in_time_and_the_port_closes"),
    ("signin-code-shown", "signin/loopback.rs", 'out.write_str("Code(…)")', 'out.debug_tuple("Code").field(&self.0).finish()',
     "only_this_sign_ins_callback_ends_the_wait_and_the_port_closes_after_it"),
    ("signin-secret-shown", "signin/secret.rs", 'out.write_str("Secret(…)")', 'out.debug_tuple("Secret").field(&self.0).finish()',
     "the_handoff_asks_exactly_the_protocols_four_parameters_and_never_the_verifier"),
    ("signin-random", "signin/secret.rs", "getrandom::fill(&mut bytes).map_err(|_| SignInError::Random)?;", "",
     "the_handoff_asks_exactly_the_protocols_four_parameters_and_never_the_verifier"),
    ("signin-challenge", "signin/mod.rs", "            self.challenge()\n", "            self.verifier.text()\n",
     "the_handoff_asks_exactly_the_protocols_four_parameters_and_never_the_verifier"),
    ("signin-sha256", "signin/secret.rs", "Sha256::digest(verifier.as_bytes())", "verifier.as_bytes()",
     "the_challenge_is_the_unpadded_base64url_sha_256_of_the_verifier"),
]


def run_case(case, base=source):
    name, file, deciding, replacement, test = case
    path = base / file
    original = path.read_text()
    assert original.count(deciding) == 1, (name, "deciding line changed")
    try:
        path.write_text(original.replace(deciding, replacement))
        result = subprocess.run(
            ["cargo", "test", "--locked", "-p", "desktop-client", test], cwd=root,
            text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
        )
        (output / f"client-mutant-{name}.txt").write_text(result.stdout)
        assert result.returncode != 0 and f"{test} ... FAILED" in result.stdout, (name, result.stdout)
        print(f"KILLED client {name}: {test}", flush=True)
    finally:
        path.write_text(original)


for case in cases:
    run_case(case)

if sys.platform == "win32":
    # Only Windows hands an accepted socket the listener's non-blocking mode.
    run_case(("blocking-accept", "server.rs", "stream.set_nonblocking(false).unwrap();", "",
              "the_test_server_reads_a_request_that_arrives_after_the_connection"),
             source.parent / "tests" / "support")
    run_case(("signin-blocking-accept", "signin/loopback.rs", "stream.set_nonblocking(false).ok()?;", "",
              "a_callback_sent_a_moment_after_the_connection_is_still_read"))
