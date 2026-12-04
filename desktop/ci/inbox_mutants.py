"""Require assertion failures for the production inbox's state boundaries."""
import os
import pathlib
import subprocess

assert os.environ.get("CI") == "true", "Desktop tests run in GitHub CI only"
root = pathlib.Path(__file__).resolve().parents[1]
source = root / "crates" / "desktop-inbox" / "src"
output = root / "artifacts"
output.mkdir(exist_ok=True)
cases = [
    ("account-id", "identity.rs", "if !valid_account_id(id) {", "if false {",
     "account_identity_is_canonical_and_never_comes_from_labels"),
    ("origin-username", "identity.rs", "|| !url.username().is_empty()", "|| false",
     "account_identity_is_canonical_and_never_comes_from_labels"),
    ("refresh-fence", "state.rs", "Arc::ptr_eq(&pending.0, &refresh.0)", "true",
     "only_the_current_refresh_may_complete_once"),
    ("refresh-once", "state.rs", "status: ReadStatus::Ready,\n                pending: None,",
     "status: ReadStatus::Ready,\n                pending: Some(refresh.clone()),",
     "only_the_current_refresh_may_complete_once"),
    ("failure-retention", "state.rs", "Err(error) => Self {", "Err(error) => Self { data: None,",
     "failed_refresh_keeps_the_last_answer_and_selection"),
    ("account-switch", "state.rs", "Self::new(account)", "Self { account, ..self.clone() }",
     "switching_away_and_back_clears_state_and_rejects_old_completions"),
    ("account-answer", "adapter.rs", "snapshot.me().account.id != account.id()", "false",
     "another_accounts_answer_is_a_failure_not_a_replacement"),
    ("root-identity", "adapter.rs", "!= rows.len()", "> rows.len()",
     "root_changes_validate_org_and_unique_identity_before_replacing_data"),
    ("root-title", "adapter.rs", "title: root_title(change),\n        key:", "title: change.what.clone(),\n        key:",
     "supplied_root_titles_are_used_for_display_and_search"),
    ("root-reword", "state.rs", "data.with_root_titles(root_title)", "data.clone()",
     "language_changes_reword_retained_data_and_reconcile_selection"),
    ("author-team", "adapter.rs", "&& source.view.team == item.key.team", "&& true",
     "author_labels_come_from_the_matching_team"),
    ("author-fallback", "adapter.rs", "item.request.from.as_str(), |person|", '"", |person|',
     "missing_author_labels_fall_back_to_the_runtime_name"),
    ("reply-revision", "state.rs", "Some(unread_replies(&replies, seen))",
     "Some(if seen.is_empty() { replies.len() } else { 0 })",
     "later_or_replaced_replies_need_a_new_acknowledgement"),
    ("reply-content", "adapter.rs", "text: post.text.clone(),", "text: String::new(),",
     "later_or_replaced_replies_need_a_new_acknowledgement"),
    ("reply-author", "adapter.rs", "from: post.from.clone(),", "from: String::new(),",
     "a_changed_reply_author_is_unread"),
    ("reply-time", "adapter.rs", "at: post.at.clone(),", "at: String::new(),",
     "a_changed_reply_time_is_unread"),
    ("reply-account", "adapter.rs", "by: post.by.clone(),", "by: None,",
     "a_changed_reply_account_is_unread"),
    ("reply-choice", "adapter.rs", "choice: post.choice.clone(),", "choice: None,",
     "a_changed_reply_choice_is_unread"),
    ("own-post", "adapter.rs", "post.by.as_deref() != Some(self.key.org().account.id())", "true",
     "own_posts_use_by_not_the_viewers_runtime_name"),
    ("acknowledgement", "state.rs", "Some(unread_replies(&replies, seen))",
     "Some(replies.len())", "opening_acknowledges_only_the_scoped_request"),
    ("reply-occurrences", "state.rs", "occurrences > presented", "presented == 0",
     "reply_counts_ignore_removal_and_count_identical_new_occurrences"),
    ("hidden-open", "state.rs", "let Some(row) = row else {\n            return self.clone();",
     "let Some(row) = row else {\n            return Self { selected: Some(key.clone()), ..self.clone() };",
     "filters_clear_hidden_selection_and_reject_hidden_open_events"),
    ("scope", "filters.rs", "scope_matches\n            && author_matches", "true\n            && author_matches",
     "filters_use_scoped_keys_with_or_within_and_between_sets"),
    ("author", "filters.rs", "scope_matches\n            && author_matches", "scope_matches\n            && true",
     "filters_use_scoped_keys_with_or_within_and_between_sets"),
    ("query", "filters.rs", "pattern.is_match(text)))", "true))",
     "filters_use_scoped_keys_with_or_within_and_between_sets"),
    ("group", "filters.rs", "self.group.is_none_or(|group| group == row.group)", "true",
     "search_expands_without_overwriting_collapsed_groups_or_counts"),
    ("expansion", "state.rs", "!self.filters.query().trim().is_empty() ||", "false ||",
     "search_expands_without_overwriting_collapsed_groups_or_counts"),
    ("literal-query", "filters.rs", "&regex::escape(query.trim())", "query.trim()",
     "search_reads_all_plain_content_and_returns_unicode_post_matches"),
    ("unicode-case", "filters.rs", ".case_insensitive(true)", ".case_insensitive(false)",
     "search_reads_all_plain_content_and_returns_unicode_post_matches"),
    ("newest-post", "filters.rs", ".enumerate()\n            .rev()", ".enumerate()",
     "search_reads_all_plain_content_and_returns_unicode_post_matches"),
    ("query-bound", "filters.rs", "query.chars().take(160).collect(),", "query.to_owned(),",
     "conditions_toggle_individually_and_bound_the_query_by_characters"),
    ("highlight-bound", "filters.rs", 'pattern(&query.chars().take(160).collect::<String>())',
     'pattern(query)', "highlights_bound_the_query_without_a_filter"),
    ("excerpt-before", "filters.rs", "cut_before: start > 0,", "cut_before: false,",
     "long_excerpts_bound_characters_and_report_both_cut_edges"),
    ("excerpt-after", "filters.rs", "cut_after: start + excerpt.len() < text.len(),", "cut_after: false,",
     "long_excerpts_bound_characters_and_report_both_cut_edges"),
    ("excerpt-length", "filters.rs", ".chars().take(200)", ".chars().take(199)",
     "long_excerpts_bound_characters_and_report_both_cut_edges"),
    ("excerpt-context", "filters.rs", ".nth(39)", ".nth(0)",
     "long_excerpts_bound_characters_and_report_both_cut_edges"),
    ("unknown-group", "adapter.rs", "_ => Group::Decision,", "_ => Group::Question,",
     "unknown_kinds_are_read_as_decisions_without_changing_the_request"),
    ("list-unreadable", "list.rs", "failure.map_or(List::Loading, List::Unreadable)", "List::Loading",
     "a_failed_first_read_is_unreadable_and_says_its_kind"),
    ("list-summary", "list.rs", "(failure.is_none() && counted).then(|| Summary", "true.then(|| Summary",
     "a_failed_read_after_a_complete_one_keeps_its_rows_and_hides_its_numbers"),
    ("partial-summary", "list.rs", "(failure.is_none() && counted).then(|| Summary", "failure.is_none().then(|| Summary",
     "reading_again_after_a_read_that_missed_a_team_shows_no_count"),
    ("partial-counted", "list.rs", "let counted = data.is_complete();", "let counted = true;",
     "a_first_read_that_missed_a_team_shows_the_teams_read_with_the_failure_and_no_count"),
    ("partial-failure", "list.rs", ".and_then(InboxData::team_failure)", ".and_then(|_: &InboxData| None::<Error>)",
     "a_first_read_that_missed_a_team_shows_the_teams_read_with_the_failure_and_no_count"),
    ("partial-not-empty", "list.rs", ".and_then(InboxData::team_failure)", ".and_then(|_: &InboxData| None::<Error>)",
     "a_read_that_missed_a_team_and_shows_no_row_is_not_empty"),
    ("partial-keeps-complete", "state.rs", "Ok(data) if self.data().is_some_and(InboxData::is_complete) && !data.is_complete() =>",
     "Ok(data) if false =>", "partial_client_reads_are_not_published_as_complete"),
    ("list-failed-empty", "list.rs", "let settled = failure.is_none() && ", "let settled = ",
     "a_failed_read_after_a_complete_one_keeps_its_rows_and_hides_its_numbers"),
    ("list-rereading-empty", "list.rs", "&& !rereading && rows.is_empty()", "&& rows.is_empty()",
     "a_read_under_way_keeps_the_rows_and_numbers_of_the_last_complete_one"),
    ("list-rereading", "list.rs", "self.status() == ReadStatus::Loading;", "false;",
     "a_read_under_way_keeps_the_rows_and_numbers_of_the_last_complete_one"),
    ("list-no-match", "list.rs", "self.filters().count() > 0", "false",
     "conditions_that_hide_every_request_offer_to_remove_them"),
    ("failure-unreachable", "list.rs", "Error::Transport => Self::Unreachable,", "Error::Transport => Self::Other,",
     "each_node_answer_is_told_as_one_kind"),
    ("failure-not-admitted", "list.rs", "Error::NotAdmitted => Self::Refused,", "Error::NotAdmitted => Self::Other,",
     "each_node_answer_is_told_as_one_kind"),
    ("failure-client-error", "list.rs", "(400..500).contains(&status)", "(400..=500).contains(&status)",
     "each_node_answer_is_told_as_one_kind"),
    ("failure-update", "list.rs", "Error::UpdateApp => Self::UpdateApp,", "Error::UpdateApp => Self::Other,",
     "each_node_answer_is_told_as_one_kind"),
    ("detail-order", "detail.rs", ".rev()", "", "posts_are_the_newest_first_with_the_owners_own_said_as_theirs"),
    ("detail-viewer", "detail.rs", "post.by.as_deref() == Some(viewer)", "false",
     "posts_are_the_newest_first_with_the_owners_own_said_as_theirs"),
    ("detail-fold", "detail.rs", "self.posts.len().min(SHOWN_POSTS)", "self.posts.len()",
     "the_newest_six_posts_show_and_the_older_ones_fold"),
    ("detail-choice", "detail.rs", ".map_or(choice, |option| option.text.as_str())", ".map_or(choice, |_| choice)",
     "a_chosen_option_is_said_by_its_text_or_else_its_key"),
    ("detail-place", "detail.rs", "orgs.len() > 1", "orgs.len() >= 1",
     "the_place_names_the_org_only_when_the_account_has_several"),
    ("detail-blocked", "detail.rs", "filter(|name| label_of(name).is_some())", "filter(|_| true)",
     "only_people_of_the_team_count_as_blocked"),
    ("detail-only-team", "filters.rs", ".filter(|scope| **scope != Scope::Org(team.org.clone()))", ".filter(|_| true)",
     "the_place_tag_narrows_to_the_team_in_place_of_its_org_and_back"),
    ("time-month-days", "time.rs", "|| day > days_in_month(year, month)", "|| day > 31",
     "only_the_protocols_one_form_is_read"),
    ("time-leap", "time.rs", "2 if is_leap(year) => 29,", "2 if true => 29,",
     "only_the_protocols_one_form_is_read"),
    ("time-hour", "time.rs", "if hour > 23 ||", "if hour > 24 ||",
     "only_the_protocols_one_form_is_read"),
    ("time-fraction", "time.rs", 'format!("{digits:0<3}")', 'format!("{digits:0>3}")',
     "a_node_time_is_its_milliseconds_since_the_epoch"),
]


def run_case(case):
    name, file, deciding, replacement, test = case
    path = source / file
    original = path.read_text()
    assert original.count(deciding) == 1, (name, "deciding line changed")
    try:
        path.write_text(original.replace(deciding, replacement))
        result = subprocess.run(
            ["cargo", "test", "--locked", "-p", "desktop-inbox", test], cwd=root,
            text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
        )
        (output / f"inbox-mutant-{name}.txt").write_text(result.stdout)
        assert (result.returncode != 0 and f"{test} ... FAILED" in result.stdout
                and "\nassertion" in result.stdout), (name, result.stdout)
        print(f"KILLED inbox {name}: {test}", flush=True)
    finally:
        path.write_text(original)


for case in cases:
    run_case(case)
