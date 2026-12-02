"""Run small, explicit behavior mutations in CI and restore every source."""
import os
import pathlib
import subprocess
import sys

assert os.environ.get("CI") == "true", "Prototype tests run in GitHub CI only"
root = pathlib.Path(__file__).resolve().parents[1]
output = root / "artifacts"
output.mkdir(exist_ok=True)
cases = [
    ("query", "search.rs", "&& query_matches(request, &self.query)", "&& true",
     "search_reads_posts_and_returns_a_matching_unicode_excerpt"),
    ("scope", "search.rs", "scope_matches && author_matches", "true && author_matches",
     "combined_filters_intersect_while_multiple_values_are_unioned"),
    ("author", "search.rs", "scope_matches && author_matches", "scope_matches && true",
     "combined_filters_intersect_while_multiple_values_are_unioned"),
    ("reply", "state.rs", "row.new_reply && !self.acknowledged.contains(&row.id)", "row.new_reply",
     "opening_acknowledges_only_the_opened_request"),
    ("expansion", "state.rs", "!self.filters.query.trim().is_empty() ||", "false ||",
     "search_expands_groups_without_losing_the_previous_collapsed_state"),
]


def run_case(case, package="inbox-model"):
    name, file, deciding, replacement, test = case
    path = root / "crates" / package / "src" / file
    original = path.read_text()
    assert original.count(deciding) == 1, (name, "deciding line changed")
    try:
        path.write_text(original.replace(deciding, replacement))
        result = subprocess.run(["cargo", "test", "--locked", "-p", package, test],
                                cwd=root, text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        (output / f"mutant-{name}.txt").write_text(result.stdout)
        assert result.returncode != 0 and f"tests::{test} ... FAILED" in result.stdout, (name, result.stdout)
        print(f"KILLED {name}: {test}", flush=True)
    finally:
        path.write_text(original)


for case in cases:
    run_case(case)
run_case(("failure", "ui/read_region.rs",
          "ReadState::Failed(reason) => self.failure(reason, cx).into_any_element(),",
          "ReadState::Failed(_) => self.empty(cx).into_any_element(),",
          "failed_read_renders_retry_region_instead_of_empty"), "inbox-prototype")
run_case(("open-row", "ui/grouped_list.rs", "this.state = this.state.open(&id);",
          "let _ = &id;", "opening_a_row_removes_its_rendered_new_reply_marker"), "inbox-prototype")
run_case(("row-layout", "ui/grouped_list.rs",
          "ListItem::new(SharedString::from(id.clone()))\n                .selected(self.state.selected.as_ref() == Some(&id))",
          "gpui_component::Selectable::selected(Button::new(SharedString::from(id.clone())), self.state.selected.as_ref() == Some(&id))",
          "row_content_stays_inside_its_clickable_bounds"), "inbox-prototype")

run_case(("result-count", "ui/filter_bar.rs", "ReadState::Ready(rows) if self.state.filters.count() > 0 =>",
          "ReadState::Ready(rows) =>", "result_count_appears_only_while_conditions_apply"), "inbox-prototype")
run_case(("japanese-failure", "labels.rs",
          'Self::Japanese => "リクエストを読み込めませんでした",',
          'Self::Japanese => "リクエストはありません",',
          "locales_keep_loading_failure_and_empty_distinct"), "desktop-words")
run_case(("post-plural", "templates.rs",
          'Self::English => if count == 1 { "1 post".to_owned() }',
          'Self::English => if false { "1 post".to_owned() }',
          "counts_distinguish_zero_one_and_many_in_each_language"), "desktop-words")
run_case(("literal-value", "templates.rs",
          'format!("「{words}」")', 'format!("「{}」", words.replace("{what}", ""))',
          "values_are_inserted_once_as_plain_text"), "desktop-words")
run_case(("smoke-flag", "launch.rs", '[flag] if flag == "--smoke" => Ok(Self::Smoke),', '[_] => Ok(Self::Smoke),',
          "only_no_argument_or_smoke_starts_the_app"), "agency-desktop")
subprocess.run([sys.executable, str(root / "ci" / "client_mutants.py")], check=True)

subprocess.run([sys.executable, str(root / "ci" / "inbox_mutants.py")], check=True)

for name, deciding, replacement in [
    ("message-leading", ".children(self.leading)", ""),
    ("message-title", ".child(div().font_weight(FontWeight::SEMIBOLD).child(self.title))", ""),
    ("message-description", ".children(self.description)", ""),
    ("message-action", ".children(self.action)", ""),
    ("message-order", ".flex_col()", ".flex_row()"),
]:
    run_case((name, "read_message.rs", deciding, replacement,
              "slots_keep_their_order_and_deliver_the_callers_action"), "desktop-components")
for name, deciding, replacement in [
    ("placeholder-width", ".w(width)", ".w(px(1.))"),
    ("placeholder-height", ".h(px(9.))", ".h(px(1.))"),
]:
    run_case((name, "read_message.rs", deciding, replacement,
              "placeholder_keeps_the_requested_width_and_value_height"), "desktop-components")

for name, deciding, replacement in [
    ("filter-search", ".child(self.search)", ""),
    ("filter-trigger", ".child(self.trigger)", ""),
    ("filter-choices", ".children(self.choices)", ""),
    ("filter-conditions", ".children(self.conditions)", ""),
    ("filter-summary", ".children(self.summary)", ""),
    ("filter-order", ".flex_col()", ".flex_row()"),
]:
    run_case((name, "filter_bar.rs", deciding, replacement,
              "filter_slots_keep_their_order_and_call_the_supplied_action"), "desktop-components")
run_case(("filter-search-width", "filter_bar.rs", ".flex_1()", "",
          "filter_search_fills_the_space_left_by_the_trigger"), "desktop-components")
for name, deciding, replacement in [
    ("filter-open-action", "this.filters_open = !this.filters_open;", ""),
    ("filter-remove-query", 'input.set_value("", window, cx)', 'input.set_value("unchanged", window, cx)'),
]:
    run_case((name, "ui/filter_bar.rs", deciding, replacement,
              "filter_controls_keep_the_search_entity_and_dispatch_actions"), "inbox-prototype")
