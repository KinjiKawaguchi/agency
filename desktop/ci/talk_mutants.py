"""Require assertion failures for the talk state's deciding lines: the access the node gives, the refresh fence, the rows' filter and counts, the read mark and the custody note."""
import os
import pathlib
import subprocess

import mutant_legs

assert os.environ.get("CI") == "true", "Desktop tests run in GitHub CI only"
root = pathlib.Path(__file__).resolve().parents[1]
source = root / "crates" / "desktop-talk" / "src"
output = root / "artifacts"
output.mkdir(exist_ok=True)
cases = [
    ('ptr-eq', 'access.rs', 'Arc::ptr_eq(&pending.0, &refresh.0)', 'true',
     'only_the_current_attempt_completes_and_only_once'),
    ('404-none', 'access.rs', 'matches!(error, Error::Rejected(404) | Error::NotAdmitted)', 'matches!(error, Error::NotAdmitted)',
     'a_failed_first_read_is_unknown_told_by_its_kind_and_a_404_or_a_refusal_is_none'),
    ('refusal-none', 'access.rs', 'matches!(error, Error::Rejected(404) | Error::NotAdmitted)', 'matches!(error, Error::Rejected(404))',
     'a_failed_first_read_is_unknown_told_by_its_kind_and_a_404_or_a_refusal_is_none'),
    ('refusal-drops-list', 'access.rs', 'answer: if is_none_for_the_account(error) {', 'answer: if false {',
     'a_list_the_account_was_refused_is_gone_and_no_later_read_brings_it_back'),
    ('not-offered', 'access.rs', '(Some(Answer::NotOffered), _) => Access::None,', '(Some(Answer::NotOffered), _) => Access::Loading,',
     'a_node_without_talk_is_none_and_never_an_empty_list'),
    ('pending-set', 'access.rs', 'pending: Some(refresh.clone()),', 'pending: self.pending.clone(),',
     'a_count_that_a_mark_answered_does_not_go_over_a_list_read_after_the_mark_was_sent'),
    ('switch', 'access.rs', 'Self::new(account)', 'self.clone()',
     'a_switch_of_account_drops_the_answer_and_a_late_completion_cannot_apply'),
    ('is-of-place', 'access.rs', 'if place.is_of(agent) {', 'if true {',
     'a_count_the_node_gave_goes_in_one_row_and_no_other'),
    ('unread-value', 'access.rs', 'unread: Some(unread),', 'unread: Some(0),',
     'a_count_that_a_mark_answered_does_not_go_over_a_list_read_after_the_mark_was_sent'),
    ('is-of-org', 'access.rs', 'self.org == agent.org && ', 'true && ',
     'a_count_the_node_gave_goes_in_one_row_and_no_other'),
    ('is-of-team', 'access.rs', '&& self.team == agent.team &&', '&& true &&',
     'a_count_the_node_gave_goes_in_one_row_and_no_other'),
    ('is-of-target', 'access.rs', '&& self.talk_with == agent.talk_with', '&& true',
     'a_count_the_node_gave_goes_in_one_row_and_no_other'),
    ('team-key', 'agents.rs', 'format!("{}/{}", agent.org, agent.team)', 'format!("{}{}", agent.org, agent.team)',
     'a_chosen_team_keeps_only_its_agents_and_a_team_no_longer_listed_narrows_nothing'),
    ('shared-other', 'agents.rs', 'team_key(other) != team_key(agent) && other.team_label == agent.team_label', 'true && other.team_label == agent.team_label',
     'the_choices_are_the_teams_in_the_order_they_first_appear_and_a_shared_label_names_its_org'),
    ('shared-label', 'agents.rs', '&& other.team_label == agent.team_label', '|| other.team_label == agent.team_label',
     'the_choices_are_the_teams_in_the_order_they_first_appear_and_a_shared_label_names_its_org'),
    ('shared-name', 'agents.rs', 'format!("{} ({})", agent.team_label, agent.org)', 'agent.team_label.clone()',
     'the_choices_are_the_teams_in_the_order_they_first_appear_and_a_shared_label_names_its_org'),
    ('query-lower', 'agents.rs', 'filter.query.to_lowercase()', 'filter.query.clone()',
     'every_word_typed_is_in_a_name_or_a_teams_name_in_any_case'),
    ('chosen-kept', 'agents.rs', '.filter(|key| filter.teams.contains(key))', '.filter(|_| true)',
     'a_chosen_team_keeps_only_its_agents_and_a_team_no_longer_listed_narrows_nothing'),
    ('teams-empty', 'agents.rs', 'teams.is_empty() || teams.contains(&team_key(agent))', 'false || teams.contains(&team_key(agent))',
     'every_word_typed_is_in_a_name_or_a_teams_name_in_any_case'),
    ('teams-narrow', 'agents.rs', 'teams.is_empty() || teams.contains(&team_key(agent))', 'true',
     'a_chosen_team_keeps_only_its_agents_and_a_team_no_longer_listed_narrows_nothing'),
    ('haystack-lower', 'agents.rs', 'format!("{} {}", agent.label, agent.team_label).to_lowercase()', 'format!("{} {}", agent.label, agent.team_label)',
     'every_word_typed_is_in_a_name_or_a_teams_name_in_any_case'),
    ('words-all', 'agents.rs', 'words.iter().all(|word| haystack.contains(word))', 'words.iter().any(|word| haystack.contains(word))',
     'a_chosen_team_keeps_only_its_agents_and_a_team_no_longer_listed_narrows_nothing'),
    ('waiting', 'agents.rs', 'usize::from(agent.is_awaiting_reply)', '1',
     'the_counts_are_what_the_node_said_of_the_agents_listed'),
    ('counted', 'agents.rs', 'agents: counts.agents + 1,', 'agents: counts.agents,',
     'the_counts_are_what_the_node_said_of_the_agents_listed'),
    ('badge-threshold', 'rows.rs', 'agent.unread.filter(|count| *count > 0)', 'agent.unread.filter(|count| *count > 1)',
     'the_badge_is_the_nodes_count_when_it_is_more_than_none'),
    ('badge-shown', 'rows.rs', 'agent.unread.filter(|count| *count > 0)', 'agent.unread.filter(|count| *count > 1000)',
     'the_badge_is_the_nodes_count_when_it_is_more_than_none'),
    ('head-counts-shown', 'rows.rs', 'counts(shown.iter().copied())', 'counts(list.agents.iter())',
     'the_head_counts_what_the_filter_leaves_and_the_new_replies_of_the_whole_list'),
    ('unavailable', 'agents.rs', '!list.unavailable.is_empty() || list.agents.is_empty()', 'list.agents.is_empty()',
     'the_total_is_the_nodes_numbers_added_and_only_when_it_gave_every_one'),
    ('no-agents', 'agents.rs', '!list.unavailable.is_empty() || list.agents.is_empty()', '!list.unavailable.is_empty()',
     'the_total_is_the_nodes_numbers_added_and_only_when_it_gave_every_one'),
    ('offered', 'read_mark.rs', 'let is_due = is_offered\n            && is_on_screen', 'let is_due = true\n            && is_on_screen',
     'the_mark_moves_once_for_each_newest_entry_once_it_has_been_on_the_screen'),
    ('on-screen', 'read_mark.rs', '&& is_on_screen\n', '&& true\n',
     'the_mark_moves_once_for_each_newest_entry_once_it_has_been_on_the_screen'),
    ('refused-stops', 'read_mark.rs', '&& !self.is_refused\n', '&& true\n',
     'a_refusal_stops_every_conversation_for_good'),
    ('sent-once', 'read_mark.rs', 'self.sent.get(place).map(String::as_str) != Some(newest)', 'true',
     'a_failure_keeps_its_entry_as_sent_and_it_is_tried_again_only_for_a_newer_entry_or_a_reopening'),
    ('start-refused', 'read_mark.rs', 'is_refused: false,\n            },\n            newest', 'is_refused: true,\n            },\n            newest',
     'a_failure_keeps_its_entry_as_sent_and_it_is_tried_again_only_for_a_newer_entry_or_a_reopening'),
    ('custody-off', 'custody.rs', 'if agent.takes_custody.is_empty() {', 'if false {',
     'the_note_says_whether_the_teams_node_takes_a_key_kept_here'),
    ('custody-takes', 'custody.rs', 'if agent.takes_custody.contains(&own) {', 'if false {',
     'the_note_says_whether_the_teams_node_takes_a_key_kept_here'),
    ('custody-ok', 'custody.rs', 'if agent.takes_custody.contains(&own) {', 'if true {',
     'the_note_says_whether_the_teams_node_takes_a_key_kept_here'),
    ('refused-sets', 'read_mark.rs', 'is_refused: self.is_refused || outcome == Outcome::Refused,', 'is_refused: self.is_refused,',
     'a_refusal_stops_every_conversation_for_good'),
    ('failed-unsends', 'read_mark.rs', '        Self {\n            is_refused: self.is_refused || outcome == Outcome::Refused,\n            ..self.clone()\n        }', '        Self {\n            is_refused: self.is_refused || outcome == Outcome::Refused,\n            sent: if outcome == Outcome::Failed { HashMap::new() } else { self.sent.clone() },\n        }',
     'a_marked_or_let_go_entry_is_not_sent_again_and_a_late_failure_does_not_unsend_the_newer_one'),
    ('reopen-forgets', 'read_mark.rs', '        sent.remove(place);\n', '        let _ = place;\n',
     'a_failure_keeps_its_entry_as_sent_and_it_is_tried_again_only_for_a_newer_entry_or_a_reopening'),
    ('reopen-all', 'read_mark.rs', '        sent.remove(place);\n', '        sent.clear();\n',
     'a_failure_keeps_its_entry_as_sent_and_it_is_tried_again_only_for_a_newer_entry_or_a_reopening'),
    ('version-check', 'access.rs', 'if since != self.list_version() {', 'if false {',
     'a_count_that_a_mark_answered_does_not_go_over_a_list_read_after_the_mark_was_sent'),
    ('version-bump', 'access.rs', 'list_version: self.list_version + 1,', 'list_version: self.list_version,',
     'a_count_that_a_mark_answered_does_not_go_over_a_list_read_after_the_mark_was_sent'),
    ('version-of-talk', 'access.rs', '            talk: self.id,\n', '            talk: 0,\n',
     'a_count_sent_for_one_account_is_never_put_into_another_accounts_list'),
    ('talk-identity', 'access.rs', 'id: NEXT_TALK.fetch_add(1, Ordering::Relaxed),', 'id: 1,',
     'a_count_sent_for_one_account_is_never_put_into_another_accounts_list'),
]


def run_case(case):
    name, file, deciding, replacement, test = case
    path = source / file
    original = path.read_text()
    assert original.count(deciding) == 1, (name, "deciding line changed")
    if not mutant_legs.picked(name):
        return
    command = ["cargo", "test", "--locked", "-p", "desktop-talk", *mutant_legs.targets("desktop-talk", test), test]
    try:
        path.write_text(original.replace(deciding, replacement))
        result = subprocess.run(
            command, cwd=root,
            text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
        )
        (output / f"talk-mutant-{name}.txt").write_text(result.stdout)
        assert (result.returncode != 0 and f"{test} ... FAILED" in result.stdout
                and "\nassertion" in result.stdout), (name, result.stdout)
        print(f"KILLED talk {name}: {test}", flush=True)
    finally:
        path.write_text(original)


for case in cases:
    run_case(case)
