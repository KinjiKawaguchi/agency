"""Run small, explicit behavior mutations of the app's words and components in CI and restore every source.

The client's, the inbox's and the deciding model's mutants are client_mutants.py, inbox_mutants.py and decide_mutants.py, run beside
this in their own jobs.
"""
import os
import pathlib
import subprocess

import mutant_legs

assert os.environ.get("CI") == "true", "These mutations run in GitHub CI only"
root = pathlib.Path(__file__).resolve().parents[1]
output = root / "artifacts"
output.mkdir(exist_ok=True)


def run_case(case, package):
    name, file, deciding, replacement, test = case
    path = root / "crates" / package / "src" / file
    original = path.read_text()
    assert original.count(deciding) == 1, (name, "deciding line changed")
    if not mutant_legs.picked(name):
        return
    command = ["cargo", "test", "--locked", "-p", package, *mutant_legs.targets(package, test), test]
    try:
        path.write_text(original.replace(deciding, replacement))
        result = subprocess.run(command,
                                cwd=root, text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        (output / f"mutant-{name}.txt").write_text(result.stdout)
        assert result.returncode != 0 and f"tests::{test} ... FAILED" in result.stdout, (name, result.stdout)
        print(f"KILLED {name}: {test}", flush=True)
    finally:
        path.write_text(original)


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
run_case(("root-value-order", "templates.rs",
          'format!("{member} のブラウザやアプリ「{label}」の追加")',
          'format!("{label} のブラウザやアプリ「{member}」の追加")',
          "root_changes_put_each_value_where_each_language_puts_it"), "desktop-words")
for name, file, deciding, replacement, test in [
    ("composer-wait-singular", "composer.rs", "Self::English if seconds == 1 =>", "Self::English if seconds == 7 =>",
     "a_wait_is_whole_seconds_with_a_singular_in_english_and_digits_in_both"),
    ("composer-wait-digits", "composer.rs", 'Self::Japanese => format!("{} 秒後にもう一度試せます。", crate::integer(seconds)),',
     'Self::Japanese => format!("{} 秒後にもう一度試せます。", seconds),',
     "a_wait_is_whole_seconds_with_a_singular_in_english_and_digits_in_both"),
    ("composer-custody-join", "composer.rs", 'taken.join("または")', 'taken.join("、")',
     "the_custody_a_team_takes_is_named_in_each_languages_joining"),
    ("composer-expired-next-step", "composer.rs", 'Self::English => "This message is over an hour old, so no node takes it. Write again.",',
     'Self::English => "This message is over an hour old, so no node takes it.",',
     "the_failures_that_keep_the_words_say_so"),
    ("composer-kept", "composer.rs", 'Self::English => "Not signed. What you wrote is kept.",',
     'Self::English => "Not signed.",', "the_failures_that_keep_the_words_say_so"),
    ("composer-web-field", "talk.rs", 'Self::Japanese => format!("{label}へのメッセージ"),', 'Self::Japanese => format!("{label}への手紙"),',
     "the_web_words_the_composer_uses_are_the_webs"),
]:
    run_case((name, file, deciding, replacement, test), "desktop-words")
for name, deciding, replacement, test in [
    ("ago-future", "if elapsed < MINUTE {", "if (0..MINUTE).contains(&elapsed) {",
     "each_span_is_said_in_its_own_unit_at_the_webs_bounds"),
    ("ago-hours", "} else if elapsed < 2 * DAY {", "} else if elapsed < DAY {",
     "each_span_is_said_in_its_own_unit_at_the_webs_bounds"),
    ("ago-half", "let count = (elapsed - unit / 2 + unit - 1) / unit;", "let count = (elapsed + unit / 2) / unit;",
     "a_half_rounds_as_the_web_rounds_it"),
    ("ago-group", "is_multiple_of(3)", "is_multiple_of(4)", "counts_are_grouped_by_threes"),
]:
    run_case((name, "ago.rs", deciding, replacement, test), "desktop-words")
for name, file, deciding, replacement, test in [
    ("item-title-focus", "inbox/mod.rs", "window.focus(&self.title_focus);", "",
     "opening_a_row_shows_the_request_beside_the_list_and_focuses_its_title"),
    ("item-row-focus", "inbox/mod.rs", "window.focus(&self.row_focus);", "",
     "below_the_wide_width_the_item_takes_the_lists_place_and_back_returns_to_its_row"),
    ("item-narrow", "inbox/mod.rs", "let is_wide = window.viewport_size().width >= item::WIDE;", "let is_wide = true;",
     "below_the_wide_width_the_item_takes_the_lists_place_and_back_returns_to_its_row"),
    ("item-unfold", "inbox/item.rs", "this.opened.is_unfolded = true;", "",
     "the_newest_six_posts_show_and_the_older_ones_fold"),
    ("item-copy", "inbox/item.rs", "cx.write_to_clipboard(ClipboardItem::new_string(\n", "drop((\n",
     "a_held_change_opens_to_the_command_that_signs_it"),
    ("item-raw-time", "inbox/item.rs", "utc_millis(at).map(|time| self.words.ago((self.clock)() - time))",
     "Some(utc_millis(at).map_or_else(|| at.to_owned(), |time| self.words.ago((self.clock)() - time)))",
     "a_time_not_in_the_protocols_form_is_said_with_the_webs_word"),
    ("item-time-word", "inbox/item.rs", ".unwrap_or_else(|| self.words.time_unknown().to_owned())", ".unwrap_or_default()",
     "a_time_not_in_the_protocols_form_is_said_with_the_webs_word"),
    ("item-raised-word", "inbox/item.rs", "None => self.words.time_unknown().to_owned(),", "None => author.to_owned(),",
     "a_time_not_in_the_protocols_form_is_said_with_the_webs_word"),
    ("item-jump", "inbox/item.rs", "this.item_scroll.scroll_to_top_of_item(first_index);", "",
     "the_jump_scrolls_to_the_first_explanation"),
    ("element-id-dash", "inbox/element_ids.rs", '.map(|part| format!("{}:{part}", part.len()))',
     ".map(|part| part.to_string())", "keys_that_read_alike_when_joined_with_a_dash_have_their_own_ids"),
    ("explanation-drawn", "inbox/item.rs", "Some(explanation) => el.child(self.explanation(explanation, author, cx)),",
     "Some(_) => el,", "every_part_is_drawn_in_the_authors_order_in_place_of_the_context"),
    ("explanation-context", "inbox/item.rs", "None => el.when(!request.context.is_empty(), |el| {",
     "None => el.when(false, |el| {", "a_request_without_an_explanation_shows_its_context"),
    ("explanation-pick", "inbox/explanation.rs", "let is_claim = Some(column) == *recommended;", "let is_claim = false;",
     "every_part_is_drawn_in_the_authors_order_in_place_of_the_context"),
    ("explanation-wide", "inbox/explanation.rs", "frame.w_full()", "frame.flex_grow().flex_basis(SMALL_PART)",
     "small_parts_share_a_row_only_where_two_fit"),
    ("explanation-small", "inbox/explanation.rs", "frame.flex_grow().flex_basis(SMALL_PART)", "frame.w_full()",
     "small_parts_share_a_row_only_where_two_fit"),
    ("explanation-fill", "inbox/explanation.rs", ".w(relative(bar.fill as f32))", ".w(relative(1.))",
     "a_bar_is_filled_as_far_as_its_value_goes"),
    ("link-opens", "inbox/linked_text.rs", "cx.open_url(target);", "let _ = target;",
     "an_https_address_opens_and_another_scheme_is_no_link"),
    ("link-drawn", "inbox/linked_text.rs", "if found.is_empty() {", "if true {",
     "every_free_text_of_an_explanation_makes_its_addresses_links"),
    ("link-summary", "inbox/explanation.rs", 'linked_text("inbox-exp-summary", summary, cx.theme().link)', "plain_text(summary)",
     "every_free_text_of_an_explanation_makes_its_addresses_links"),
    ("link-mock", "inbox/explanation.rs", "div().whitespace_normal().child(Prose::new(text.to_owned()))",
     'linked_text("plain", text, gpui::black())', "nothing_in_a_mock_opens_anything"),
    ("page-told", "inbox/explanation.rs", "explanation.page.as_deref()", "None::<&str>",
     "a_request_with_a_page_says_what_the_page_shows"),
    ("item-nothing-open", "inbox/item.rs", "None if self.inbox.visible().is_some_and(|rows| !rows.is_empty()) =>",
     "None if true =>", "the_line_to_open_a_request_is_said_only_beside_rows_to_open"),
]:
    run_case((name, file, deciding, replacement, test), "agency-desktop")
run_case(("inbox-reason", "inbox/titles.rs",
          "Failure::Refused => (words.failed_title(), Some(words.failed_refused())),",
          "Failure::Refused => (words.failed_title(), Some(words.failed_other())),",
          "each_failure_is_told_in_its_own_words"), "agency-desktop")
run_case(("inbox-root-words", "inbox/titles.rs",
          '("addMember", Some(label), _) => words.root_add_member(label, member),',
          '("addMember", Some(_), _) => change.what.clone(),',
          "known_complete_changes_use_the_apps_words_not_the_nodes"), "agency-desktop")
run_case(("inbox-root-titles", "inbox/mod.rs", "|change| titles::root_title(words, change)",
          "|change| change.what.clone()", "held_changes_are_titled_in_the_apps_words"), "agency-desktop")
run_case(("inbox-uncounted", "inbox/rows.rs", "let count = if counted {", "let count = if true {",
          "a_team_that_could_not_be_read_leaves_the_teams_read_with_no_count"), "agency-desktop")
run_case(("inbox-kept-failure", "inbox/body.rs", ".when_some(failure, |el, failure| {",
          ".when_some(None::<Failure>, |el, failure| {",
          "a_later_read_keeps_the_rows_and_hides_numbers_once_it_fails"), "agency-desktop")
run_case(("inbox-reread-offer", "inbox/mod.rs", ".when(can_reread, |el| {", ".when(true, |el| {",
          "a_later_read_keeps_the_rows_and_hides_numbers_once_it_fails"), "agency-desktop")
run_case(("inbox-open", "inbox/mod.rs", "self.inbox = self.inbox.open(key);", "let _ = key;",
          "opening_a_row_acknowledges_only_its_new_reply"), "agency-desktop")
for name, deciding, replacement, test in [
    ("keys-modifier", "if modifiers.modified() || self.is_typing(window, cx) {", "if self.is_typing(window, cx) {",
     "a_key_with_a_modifier_or_typed_in_the_search_moves_nothing"),
    ("keys-search", "self.search.read(cx).focus_handle(cx).is_focused(window)", "false",
     "a_key_with_a_modifier_or_typed_in_the_search_moves_nothing"),
    ("keys-title-focus", "if (self.title_focus.is_focused(window) && !title_drawn)", "if false",
     "the_keys_still_move_after_the_open_request_leaves_the_list"),
    ("keys-row-focus", "|| (self.row_focus.is_focused(window) && !row_drawn)", "|| false",
     "below_the_wide_width_a_step_opens_the_request_in_the_lists_place"),
    ("keys-listener", ".on_key_down(cx.listener(Self::step_key))", "",
     "j_and_k_open_the_requests_in_the_lists_order_and_stop_at_the_ends"),
    ("layout-page", "px(1760.) } else { px(1200.) }", "px(1760.) } else { px(1760.) }", "the_wide_layout_holds_up_to_the_widest_capture"),
]:
    run_case((name, "inbox/mod.rs", deciding, replacement, test), "agency-desktop")
for name, file, deciding, replacement, test in [
    ("decide-opened", "inbox/mod.rs", "self.decisions = self.decisions.opened(key, decidable);",
     "self.decisions = self.decisions.clone();",
     "opening_a_request_gives_it_a_box_that_a_read_keeps_with_what_was_written"),
    ("restart-restored", "inbox/mod.rs", ".restored(&waiting, data)", "", "after_a_restart_the_same_envelope_is_sent_again_and_its_file_goes"),
    ("restart-store-used", "inbox/mod.rs", "view.use_kept_store(Arc::new(store));", "drop(store);", "after_a_restart_the_same_envelope_is_sent_again_and_its_file_goes"),
    ("restart-posted-kept", "inbox/confirm.rs", "post_kept(store.as_ref(), &document, |document| deliver(document))", "{ let _ = &store; deliver(&document) }", "after_a_restart_the_same_envelope_is_sent_again_and_its_file_goes"),
    ("decide-read", "inbox/mod.rs", "let decisions = this.decisions.restored(&waiting, data).after_read(data);",
     "let decisions = this.decisions.restored(&waiting, data);", "a_read_that_no_longer_lists_a_request_drops_its_box"),
    ("restart-words-shown", "inbox/mod.rs", "self.show_box_words(window, cx);\n", "\n", "a_decision_found_on_disk_takes_an_open_box_and_the_words_typed_there_come_back"),
    ("decide-reason", "inbox/decide.rs", "Signing::Unavailable => self.cannot_sign(cx),",
     "Signing::Unavailable => div(),",
     "with_no_key_that_can_sign_the_request_says_why_instead_of_showing_a_box"),
    ("decide-first-index", "inbox/item.rs", "+ usize::from(is_box_in_flow)", "",
     "the_jump_scrolls_to_the_first_explanation"),
    ("decide-pick", "inbox/decide.rs", "let draft = deciding.draft().after_press(&option.key);", "let draft = deciding.draft().clone();",
     "the_options_are_drawn_and_a_click_or_a_number_key_picks_one"),
    ("decide-pick-again", "inbox/decide.rs", "let draft = deciding.draft().after_press(&option.key);",
     "let draft = Draft { choice: Some(option.key.clone()), ..deciding.draft().clone() };",
     "pressing_the_picked_option_again_lets_go_of_it_by_a_click_or_a_number_key"),
    ("decide-typing", "inbox/mod.rs", "if modifiers.modified() || self.is_typing(window, cx) {", "if modifiers.modified() {", "a_number_typed_in_the_note_is_text_and_picks_nothing"),
    ("decide-ready", "inbox/decide.rs", "detail.actions(deciding.draft()).is_primary_ready)", "true)", "ctrl_enter_sends_from_anywhere_in_the_open_request_when_the_primary_could_be_pressed"),
    ("decide-ctrl-note", "inbox/decide.rs", '["Input", KEY_CONTEXT].map', "[KEY_CONTEXT, KEY_CONTEXT].map",
     "ctrl_enter_sends_from_the_note_and_adds_no_line_to_it"),
    ("decide-buttons", "inbox/decide.rs", "this.buttons(detail, draft, is_held, cx)", "{ let _ = (this, detail, draft, is_held, cx); div() }", "where_a_key_can_sign_the_buttons_say_what_they_do_and_a_decision_needs_an_option"),
    ("decide-need-option", "inbox/decide.rs", "&& draft.choice.is_none(),", "&& false,", "where_a_key_can_sign_the_buttons_say_what_they_do_and_a_decision_needs_an_option"),
    ("decide-over", "inbox/decide.rs", ".when(over > 0, |el| {", ".when(over > 1_000_000, |el| {", "words_past_the_limit_are_told_and_cannot_be_sent"),
    ("decide-held-note", "inbox/decide.rs", ".when(is_held, |el| el.child(self.held_note(&key, cx)))", ".when(false, |el| el.child(self.held_note(&key, cx)))", "a_rewritten_explanation_holds_the_box_until_it_is_read"),
    ("decide-held-wrap", "inbox/decide.rs", "                    .min_w_0()\n                    .max_w_full()\n", "", "the_held_note_wraps_inside_the_box_where_it_is_narrow"),
    ("decide-queued-shown", "inbox/decide.rs", "if detail.row.decision == Some(LoggedState::Queued) {", "if false {", "a_request_whose_decision_the_node_holds_says_it_is_on_its_way_and_takes_no_other"),
    ("decide-refused-shown", "inbox/decide.rs", "Some(LoggedState::Refused { message }) => Some(message),", "Some(LoggedState::Refused { .. }) => None,", "a_decision_the_team_refused_is_told_with_its_reason_and_the_box_is_there"),
    ("decide-sent-stays", "inbox/mod.rs", "decidable.filter(|_| !is_sent)", "decidable", "a_request_opened_again_before_the_log_knows_the_decision_offers_no_second_one"),
    ("decide-read-explanation", "inbox/decide.rs","this.decisions.step(&key, Deciding::read_explanation);", "this.decisions.clone();", "a_rewritten_explanation_holds_the_box_until_it_is_read"),
    ("decide-note-draft", "inbox/decide.rs", "let text = self.note.read(cx).value().to_string();", "let text = String::new();", "the_words_written_are_the_draft_and_come_back_with_the_request"),
    ("decide-note-shown", "inbox/mod.rs", ".map(|deciding| deciding.draft().text.clone())", ".map(|_| String::new())", "the_words_written_are_the_draft_and_come_back_with_the_request"),
    ("notice-key-gone", "inbox/confirm.rs", "Notice::NoDocument(NoDocument::KeyInvalidated) => {", "Notice::NoDocument(NoDocument::KeyInvalidated) if false => {", "each_notice_has_its_own_words"),
    ("notice-cancel", "inbox/confirm.rs", "Notice::NoDocument(NoDocument::Cancelled) => None,", "Notice::NoDocument(NoDocument::Cancelled) => Some(self.words.signing_failed().to_owned()),", "a_cancelled_check_says_nothing_and_a_failed_one_says_so"),
    ("notice-refused", "inbox/confirm.rs", ".write_failure(self.words.send_failed(), self.words.sign_in_not_accepted()),", ".write_failure(self.words.send_failed(), self.words.send_failed()),", "each_notice_has_its_own_words"),
    ("confirm-ask", "inbox/confirm.rs", "deciding.confirm().ask_presence()", "deciding.ask_presence()", "the_confirmed_decision_is_signed_and_sent_once_and_says_nothing_of_it"),
    ("confirm-reread", "inbox/confirm.rs", "if is_taken {\n            self.refresh(cx);", "if false {\n            self.refresh(cx);", "the_confirmed_decision_is_signed_and_sent_once_and_says_nothing_of_it"),
    ("confirm-cancel", "inbox/sheet.rs", "self.decisions = self.decisions.step(&key, Deciding::cancel);", "self.decisions = self.decisions.clone();", "a_cancel_says_nothing_asks_nothing_and_keeps_what_was_written"),
    ("confirm-focus", "inbox/sheet.rs", "            window.focus(&self.focus);\n        }\n        self.sheet = settled;", "        }\n        self.sheet = settled;", "enter_confirms_and_a_press_outside_cancels"),
    ("confirm-enter", "inbox/mod.rs", "if keystroke.key == \"enter\" && !modifiers.modified() {", "if false {", "enter_confirms_and_a_press_outside_cancels"),
    ("confirm-open", "inbox/sheet.rs", "Some(Stage::Confirming(_)) => Some(Sheet::Confirm),", "Some(Stage::Confirming(_)) => None,", "the_decision_is_said_back_before_the_key_is_asked"),
    ("confirm-failed-box", "inbox/decide.rs", ".children(self.notice_line(&detail.row.key, deciding, cx))", "", "a_decision_the_node_refused_is_back_in_the_box_with_why"),
    ("confirm-note-shown", "inbox/confirm.rs", ".when(!payload.text.is_empty(), |el| {", ".when(false, |el| {", "the_decision_is_said_back_before_the_key_is_asked"),
    ("confirm-note-empty", "inbox/confirm.rs", ".when(!payload.text.is_empty(), |el| {", ".when(true, |el| {", "words_that_were_not_written_are_not_said_back"),
    ("sheet-settle", "inbox/sheet.rs", "Some(Stage::Reviewing { .. }) if holds_decide => Some(Sheet::Decide),", "Some(_) if holds_decide => Some(Sheet::Decide),", "a_rewritten_explanation_closes_the_sheet"),
    ("column-width", "inbox/item.rs", "pub(super) const COLUMNED: gpui::Pixels = px(1400.);", "pub(super) const COLUMNED: gpui::Pixels = px(1700.);", "from_1400_px_the_box_is_a_column_beside_the_posts_and_no_bar_is_drawn"),
    ("column-below", "inbox/item.rs", "pub(super) const COLUMNED: gpui::Pixels = px(1400.);", "pub(super) const COLUMNED: gpui::Pixels = px(1200.);", "below_1400_px_the_box_is_among_the_posts"),
    ("column-act-width", "inbox/item.rs", "pub(super) const ACT_COLUMN: gpui::Pixels = px(390.);", "pub(super) const ACT_COLUMN: gpui::Pixels = px(300.);", "from_1400_px_the_box_is_a_column_beside_the_posts_and_no_bar_is_drawn"),
    ("column-bar", "inbox/item.rs", "        let bar = if is_columned {\n            None\n        } else {\n            self.decide_bar(detail, cx)\n        };", "        let bar = self.decide_bar(detail, cx);", "the_column_does_not_scroll_with_the_posts_so_the_bar_is_never_needed"),
    ("column-sheet", "inbox/sheet.rs", "let holds_decide = self.sheet == Some(Sheet::Decide) && !is_columned;", "let holds_decide = self.sheet == Some(Sheet::Decide);", "a_sheet_open_when_the_window_grows_to_the_columns_width_closes"),
    ("column-page", "inbox/mod.rs", "if is_columned { px(1760.) } else { px(1200.) }", "px(1200.)", "the_wide_layout_holds_up_to_the_widest_capture"),
    ("bar-offset", "inbox/sheet.rs", "laid_out.origin + self.item_scroll.offset(),", "laid_out.origin,", "the_bar_is_drawn_only_while_the_box_is_out_of_view"),
    ("bar-under-sheet", "inbox/sheet.rs", "|| self.sheet.is_some()\n", "|| false\n", "before_an_option_is_picked_the_bar_opens_the_box_and_the_sheet_holds_it"),
    ("bar-needs-key", "inbox/sheet.rs", "matches!(self.signing, Signing::Ready(_)) && actions.is_primary_ready;", "actions.is_primary_ready;", "where_no_key_can_sign_the_bar_only_opens_the_box_which_says_why"),
    ("skip-kept", "inbox/confirm.rs", "self.set_confirmation(Confirmation::Skip, cx);", "self.confirmation = Confirmation::Skip;", "do_not_ask_again_is_kept_when_the_decision_is_sent_and_the_next_goes_straight_out"),
    ("skip-on-send", "inbox/confirm.rs", "if self.is_skip_next_checked {", "if false {", "do_not_ask_again_is_kept_when_the_decision_is_sent_and_the_next_goes_straight_out"),
    ("skip-forgotten", "inbox/sheet.rs", "self.is_skip_next_checked = false;\n        }", "}", "a_cancel_keeps_the_setting_and_forgets_the_check"),
    ("skip-direct", "inbox/decide.rs", "if is_prepared {", "if false {", "with_the_confirmation_off_a_send_goes_straight_to_the_key"),
    ("skip-setting-toggle", "inbox/settings.rs", "Confirmation::Skip => Confirmation::Ask,", "Confirmation::Skip => Confirmation::Skip,", "the_switch_in_the_settings_turns_the_confirmation_off_and_back_on"),
    ("skip-setting-passed", "inbox/decide.rs", "deciding.send(kind, confirmation, &signer, id_at)", "deciding.send(kind, desktop_decide::Confirmation::Ask, &signer, id_at)", "with_the_confirmation_off_a_send_goes_straight_to_the_key"),
    ("skip-only-false", "preferences.rs", 'value.get("confirmBefore") == Some(&serde_json::Value::Bool(false))', 'value.get("confirmBefore").is_some()', "only_the_web_s_off_value_turns_the_confirmation_off"),
    ("settings-note-width", "inbox/settings.rs", "                            .flex_1()\n                            .min_w_0()\n", "", "the_note_of_the_switch_takes_the_whole_width_right_of_the_switch"),
    ("sheet-j", "inbox/mod.rs", "\"j\" | \"k\" if self.sheet.is_some() => return,", "\"j\" | \"k\" if false => return,", "under_the_sheet_the_page_does_not_run"),
]:
    run_case((name, file, deciding, replacement, test), "agency-desktop")
run_case(("account-flag", "launch.rs",
          ".map(|id| AccountKey::new(address, &id).map_err(|_| USAGE))\n            .transpose()?;",
          ".and_then(|id| AccountKey::new(address, &id).ok());",
          "a_development_account_is_a_valid_id_given_once_with_the_node"), "agency-desktop")
run_case(("node-address", "launch.rs",
          ".and_then(|address| NodeOrigin::new(address).ok())\n            .ok_or(USAGE)?;",
          ".and_then(|address| NodeOrigin::new(address).ok())\n            .unwrap_or_else(|| NodeOrigin::new(\"https://localhost\").unwrap());",
          "a_node_to_sign_in_to_takes_a_valid_address_and_the_shared_options_and_no_account"), "agency-desktop")
run_case(("node-no-account", "launch.rs",
          "} else if takes_account && flag == \"--development-account\"",
          "} else if flag == \"--development-account\"",
          "a_node_to_sign_in_to_takes_a_valid_address_and_the_shared_options_and_no_account"), "agency-desktop")
run_case(("smoke-flag", "launch.rs", '[flag] if flag == "--smoke" => Ok(Self::Smoke),', '[_] => Ok(Self::Smoke),',
          "only_no_argument_or_smoke_starts_the_app"), "agency-desktop")
for name, file, deciding, replacement, test in [
    ("startup-identity", "startup.rs", 'ClientIdentity::current(env!("CARGO_PKG_VERSION"), None)?',
     'ClientIdentity::current("999999.0.0", None)?', "discovery_uses_the_binary_version_and_only_the_about_route"),
    ("startup-floor", "startup.rs", "about.check(&identity)", "Compatibility::Compatible",
     "discovery_checks_the_matching_platform_floor_and_api_range"),
    ("startup-discovery", "startup.rs", "Ok(client.about()?.map(|about| about.check(&identity)))", "Ok(None)",
     "discovery_uses_the_binary_version_and_only_the_about_route"),
    ("startup-legacy", "startup.rs", "Ok(None) => Self::Unreported,", "Ok(None) => Self::Compatible,",
     "absent_discovery_is_unreported_and_a_failed_read_never_becomes_compatible"),
    ("startup-failure", "startup.rs", "Err(_) => Self::Failed,", "Err(_) => Self::Compatible,",
     "absent_discovery_is_unreported_and_a_failed_read_never_becomes_compatible"),
    ("startup-update-app", "startup.rs", "Ok(Some(Compatibility::UpdateApp)) => Self::UpdateApp,",
     "Ok(Some(Compatibility::UpdateApp)) => Self::Compatible,",
     "absent_discovery_is_unreported_and_a_failed_read_never_becomes_compatible"),
    ("startup-update-node", "startup.rs", "Ok(Some(Compatibility::UpdateNode)) => Self::UpdateNode,",
     "Ok(Some(Compatibility::UpdateNode)) => Self::Compatible,",
     "absent_discovery_is_unreported_and_a_failed_read_never_becomes_compatible"),
    ("startup-message", "startup.rs", "Self::UpdateNode => words.update_node(),",
     "Self::UpdateNode => words.update_app(),",
     "notices_distinguish_checking_failure_updates_and_unreported_compatibility"),
    ("startup-render", "shell.rs", ".when_some(self.phase, |el, phase|", ".when_some(None, |el, phase|",
     "startup_states_render_their_own_notice_and_checking_has_no_retry"),
    ("startup-retry", "shell.rs", "cx.listener(|this, _, _, cx| this.read(cx))",
     "cx.listener(|this, _, _, cx| { let _ = (this, cx); })", "retry_runs_discovery_and_presents_its_answer"),
    ("startup-answer", "shell.rs", "this.phase = Some(phase);", "this.phase = Some(Phase::Checking);",
     "retry_runs_discovery_and_presents_its_answer"),
    ("startup-checking", "shell.rs", "self.phase = Some(Phase::Checking);",
     "self.phase = Some(Phase::Compatible);", "development_start_checks_the_address_before_any_network_read"),
    ("startup-checking-retry", "shell.rs", ".when(phase != Phase::Checking, |el|", ".when(true, |el|",
     "startup_states_render_their_own_notice_and_checking_has_no_retry"),
]:
    run_case((name, file, deciding, replacement, test), "agency-desktop")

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

for name, deciding, replacement, test in [
    ("break-rule", "!NOT_AT_LINE_START.contains(after) && !NOT_AT_LINE_END.contains(before)", "true",
     "a_closing_mark_does_not_start_a_line_and_brings_the_character_before_it_down"),
    ("break-paragraph", ".filter(|&start| !text[..start].ends_with('\\n'))", ".filter(|_| true)",
     "a_line_feed_the_text_has_makes_one_line_end_and_no_empty_line"),
    ("break-run-over", "None if may_break_between(before, character) => {", "None => {",
     "a_line_with_no_place_to_break_runs_over_by_the_mark_instead_of_starting_with_it"),
]:
    run_case((name, "prose.rs" if name == "break-paragraph" else "line_break.rs", deciding, replacement, test),
             "desktop-components")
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

SEND_CASES = [
    ('send-signed-age', 'talk/send/flow.rs', '.signed(message_body(signed), self.age_seconds());', '.signed(message_body(signed), 0);', 'a_signature_that_comes_back_past_the_hour_posts_nothing_and_says_it_expired'),
    ('send-retry-age', 'talk/send/flow.rs', 'self.sending.retry(self.age_seconds())', 'self.sending.retry(0)', 'a_resend_past_the_hour_is_no_post_and_says_it_expired'),
    ('send-age-unit', 'talk/send/flow.rs', '((self.sources.millis)() - self.started) / 1000', '((self.sources.millis)() - self.started) / 1', 'a_resend_within_the_hour_is_posted_whatever_time_has_gone'),
    ('send-clears', 'talk/send/flow.rs', 'input.set_value("", window, cx)', 'input.set_value("kept", window, cx)', 'a_send_asks_the_key_once_posts_what_it_signed_and_empties_the_field_when_the_node_took_it'),
    ('send-tells-sent', 'talk/send/flow.rs', 'cx.emit(Sent);', '', 'a_send_asks_the_key_once_posts_what_it_signed_and_empties_the_field_when_the_node_took_it'),
    ('send-tells-gone', 'talk/send/flow.rs', 'PostAnswer::Failed(Unposted::SignInGone) => cx.emit(SignInGone),', 'PostAnswer::Failed(Unposted::SignInGone) => {}', 'a_gone_sign_in_is_told_to_the_app_and_the_words_stay'),
    ('send-finishes', 'talk/send/flow.rs', 'self.sending = self.sending.finished();', '', 'a_second_message_goes_after_the_first_was_taken_with_a_new_id_and_a_new_ask'),
    ('send-key-break', 'talk/send/flow.rs', '.filter(|at| text.get(*at..cursor) == Some("\\n"))', '.filter(|_| false)', 'ctrl_and_enter_send_and_a_plain_enter_does_not'),
    ('send-count-from', 'talk/send/mod.rs', 'const COUNT_FROM: usize = 3_600;', 'const COUNT_FROM: usize = 3_601;', 'the_count_comes_only_near_the_most'),
    ('send-again-button', 'talk/send/mod.rs', 'if self.sending.can_retry() {\n            return row', 'if false {\n            return row', 'a_busy_node_is_asked_again_with_the_very_bytes_and_the_key_is_not_asked_again'),
    ('send-write-again-button', 'talk/send/mod.rs', 'if let Some(failure) = self.sending.failure() {', 'if let Some(failure) = self.sending.failure().filter(|_| false) {', 'a_message_the_node_refused_is_dead_and_the_words_come_back_for_a_new_message'),
    ('send-signer-pin', 'talk/send/signing.rs', 'if device != key.device_id() {', 'if false {', 'a_signer_is_the_device_its_key_names_and_no_other'),
    ('send-pair-origin', 'talk/send/signing.rs', 'key.signer_for_sign_in(kept.origin(), kept.account())?', 'key.signer_for_sign_in(kept.account(), kept.account())?', 'the_app_s_device_key_signs_for_its_own_sign_in_as_the_device_it_names'),
    ('send-pair-account', 'talk/send/signing.rs', 'key.signer_for_sign_in(kept.origin(), kept.account())?', 'key.signer_for_sign_in(kept.origin(), kept.origin())?', 'the_app_s_device_key_signs_for_its_own_sign_in_as_the_device_it_names'),
    ('pair-signing-added', 'pair/mod.rs', 'let Screen::Added { .. } = self.screen else {\n            return None;\n        };', 'let _ = &self.screen;', 'the_key_is_given_up_for_signing_only_once_the_page_is_added_and_nothing_of_it_stays'),
    ('pair-signing-kept', 'pair/mod.rs', 'let backend = self.backend.try_lock().ok()?.take()?;', 'let backend = self.backend.try_lock().ok()?.take()?;\n        if true {\n            return None;\n        }', 'the_key_is_given_up_for_signing_only_once_the_page_is_added_and_nothing_of_it_stays'),
    ('pair-new-key-removed-only', 'pair/mod.rs', 'if !self.offers_new_key() || self.is_making_key {', 'if self.is_making_key {', 'a_press_for_a_new_key_asks_nothing_unless_the_node_said_the_key_was_removed'),
    ('pair-new-key-once', 'pair/mod.rs', 'if !self.offers_new_key() || self.is_making_key {', 'if !self.offers_new_key() {', 'a_key_the_node_says_was_removed_offers_a_new_key_and_one_press_makes_one_for_the_next_request'),
    ('pair-refused-from-answer', 'pair/mod.rs', '        .then(|| self.key.public().clone());', '        .then(|| self.key.public().clone())\n        .or_else(|| self.refused.take());', 'the_backend_makes_a_key_only_after_its_own_key_was_refused_and_the_old_key_is_dropped_by_it'),
    # No mutant for `self.refused = None` after a replacement: a second attempt with the spent key is refused by `replace_device_key`
    # (it is no longer the pair's key), so the line decides nothing a test can see; it keeps the backend's own state honest.
    ('pair-new-key-restarts', 'pair/mod.rs', 'self.screen = Screen::start(&self.name(cx));', '', 'a_key_the_node_says_was_removed_offers_a_new_key_and_one_press_makes_one_for_the_next_request'),
    ('pair-ask-while-making', 'pair/mod.rs', 'if self.is_working || self.is_making_key || name_problem(&name).is_some() {', 'if self.is_working || name_problem(&name).is_some() {', 'no_request_goes_while_a_new_key_is_made_and_a_key_that_could_not_be_made_may_be_asked_again'),
    ('pair-ask-while-asking', 'pair/mod.rs', 'if self.is_working || self.is_making_key || name_problem(&name).is_some() {', 'if self.is_making_key || name_problem(&name).is_some() {', 'a_press_while_the_first_one_waits_makes_no_second_key_and_asks_once'),
    ('pair-backend-holds-pair', 'pair/mod.rs', 'self.hold = Some(hold);', 'let _ = hold;', 'a_pending_key_is_kept_while_a_page_holds_its_backend_and_forgotten_once_the_page_is_gone'),
    ('pair-start-unasked', 'pair/starting.rs', 'if let Some(unasked) = screen.unasked(name) {\n            return unasked;\n        }', '', 'a_name_that_is_a_problem_makes_no_key_and_asks_nothing'),
    ('pair-start-signed-out', 'pair/starting.rs', '.ok_or(Failure::SignedOut)?;', '.ok_or(Failure::NotAsked)?;', 'a_sign_in_that_is_gone_makes_no_key_and_asks_nothing'),
    ('pair-start-claims-pair', 'pair/starting.rs', 'parts.holds.claim(&scope).ok_or(Failure::PairInUse)?;', 'parts.holds.claim(&scope).unwrap_or_else(|| Holds::default().claim(&scope).expect("a new set holds nothing"));', 'a_pair_that_something_holds_is_not_started'),
    ('pair-start-in-use', 'pair/starting.rs', 'parts.holds.claim(&scope).ok_or(Failure::PairInUse)?;', 'parts.holds.claim(&scope).ok_or(Failure::KeysNotStarted(NotStarted::Key(Unavailable::Failed)))?;', 'a_page_whose_pair_is_held_says_the_key_is_in_use_and_starts_once_it_is_let_go'),
    ('pair-in-use-line', 'pair/mod.rs', 'Failure::PairInUse => words.pairing_key_in_use(),', 'Failure::PairInUse => words.pairing_key_unusable(),', 'the_page_says_the_key_is_in_use_while_another_holds_the_pair'),
    ('pair-new-key-gated', 'pair/starting.rs', 'if !parts.is_key_lost {\n            return Err(Failure::NotAsked);\n        }', '', 'no_new_key_is_made_unless_the_last_start_found_the_key_lost'),
    ('pair-lost-remembered', 'pair/starting.rs', 'parts.is_key_lost = matches!(&started, Err(failure) if failure.offers_new_key());', 'parts.is_key_lost = started.is_err();', 'no_new_key_is_made_unless_the_last_start_found_the_key_lost'),
    ('pair-lost-found-again', 'pair/starting.rs', 'let NotStarted::Key(Unavailable::Gone | Unavailable::Refused(_)) = why else {\n            return None;\n        };', '', 'a_press_for_a_new_key_replaces_only_a_key_found_lost_again_and_not_one_that_failed_to_open'),
    ('pair-lost-replaced', 'pair/starting.rs', 'replace_device_key(store, books, scope, &lost)', 'Err::<DeviceKey<S::Key>, _>(lost).map_err(|_| desktop_decide::NotReplaced::Failed)', 'a_key_the_book_keeps_and_the_store_lost_is_said_lost_and_replaced_only_on_the_persons_press'),
    ('pair-lost-line', 'pair/starting.rs', 'NotStarted::Key(Unavailable::Gone | Unavailable::Refused(_)) => words.pairing_key_lost(),', '', 'each_failure_of_the_start_has_its_own_sentence_in_both_languages'),
    ('pair-lost-offered', 'pair/mod.rs', '            } if failure.offers_new_key() => Some(', '            } if matches!(failure, Failure::KeyRemoved) => Some(', 'a_key_the_store_lost_says_so_and_the_page_offers_a_new_key'),
    ('sign-boxes-not-added', 'frame/mod.rs', 'inbox.update(cx, |inbox, cx| inbox.set_signing(Signing::NotAdded, cx));', '', 'the_boxes_say_not_added_only_where_there_is_a_page_that_adds_the_app'),
    ('sign-key-taken-on-added', 'frame/mod.rs', '                this.sign_with_the_key_of(&add, cx);\n', '                let _ = &add;\n', 'an_app_that_is_added_signs_in_both_boxes_and_in_a_conversation_opened_before'),
    ('sign-key-to-inbox', 'frame/mod.rs', 'inbox.set_signing(signers.decisions, cx)', 'drop((signers.decisions, inbox, cx))', 'an_app_that_is_added_signs_in_both_boxes_and_in_a_conversation_opened_before'),
    ('sign-post-of-the-key', 'frame/mod.rs', 'talk.set_signing(signers.messages, Some(signers.post), cx);', 'talk.set_signing(signers.messages, None, cx);', 'an_app_that_is_added_signs_in_both_boxes_and_in_a_conversation_opened_before'),
    ('sign-again-told', 'frame/mod.rs', '|_, _, _: &SignInAgain, cx| cx.emit(SignInGone)', '|_, _, _: &SignInAgain, _| {}', 'a_sign_in_gone_on_the_page_is_told_to_the_app_when_the_person_asks_to_sign_in_again'),
    ('sign-open-boxes', 'talk/writes.rs', '                composer.set_signing(signing.clone(), post, cx);\n', '                let _ = (post, &signing, &composer, &cx);\n', 'an_app_that_is_added_signs_in_both_boxes_and_in_a_conversation_opened_before'),
    ('sign-refused-not-sent', 'pair/signers.rs', 'Ok(DecisionAnswer::Refused) => Err(SendFailure::Refused),', 'Ok(DecisionAnswer::Refused) => Ok(()),', 'only_a_decision_the_node_has_reads_as_sent'),
    ('sign-gone-not-refused', 'pair/signers.rs', 'Ok(DecisionAnswer::SignInGone) => Err(SendFailure::SignInGone),', 'Ok(DecisionAnswer::SignInGone) => Err(SendFailure::Refused),', 'only_a_decision_the_node_has_reads_as_sent'),
    ('sign-gone-told-from-box', 'inbox/confirm.rs', '            cx.emit(SignInGone);\n', '', 'a_decision_that_finds_the_sign_in_gone_tells_the_app_and_is_kept'),
    ('lost-key-told-by-talk', 'talk/send/flow.rs', 'if no_document == NoDocument::KeyInvalidated {', 'if false {', 'a_key_that_is_lost_while_the_app_runs_leads_to_the_page_that_adds_it_again'),
    ('refused-device-page-in-talk', 'talk/send/mod.rs', 'let offers_page = *failure == Failure::Unposted(Unposted::DeviceNotAccepted);', 'let offers_page = *failure != *failure;', 'a_message_refused_for_the_app_offers_the_page_in_its_box_and_tells_no_loss'),
    ('refused-device-page-in-talk-only', 'talk/send/mod.rs', 'let offers_page = *failure == Failure::Unposted(Unposted::DeviceNotAccepted);', 'let offers_page = true;', 'any_other_failure_of_a_message_offers_no_page'),
    ('refused-device-is-no-loss', 'talk/send/flow.rs', '            PostAnswer::Failed(_) => {}', '            PostAnswer::Failed(Unposted::DeviceNotAccepted) => self.tell_signing_lost(cx),\n            PostAnswer::Failed(_) => {}', 'a_device_that_one_org_refuses_signs_on_for_the_other_and_the_refused_box_offers_the_page'),
    ('lost-device-of-the-send', 'talk/send/flow.rs', 'self.signing_device = Some(ready.signer.device.clone());', '', 'a_key_that_signs_nothing_more_is_told_with_its_device_and_the_words_stay'),
    ('lost-heard-from-the-box', 'talk/writes.rs', 'cx.emit(lost.clone())', 'let _ = (lost, cx);', 'a_loss_is_heard_from_a_box_whose_conversation_was_left'),
    ('lost-failure-over', 'talk/send/mod.rs', 'self.sending = self.sending.write_again().0;', '', 'a_key_that_signs_nothing_more_is_told_with_its_device_and_the_words_stay'),
    ('lost-retry-stays', 'talk/send/mod.rs', ' && !self.sending.can_retry()', '', 'a_message_the_node_may_have_is_still_the_same_one_after_the_key_is_mended'),
    ('lost-key-told-by-inbox', 'inbox/confirm.rs', 'if outcome == Outcome::KeyInvalidated {', 'if false {', 'a_key_that_signs_nothing_more_is_told_to_the_app_and_the_box_offers_to_add_it'),
    ('refused-device-page-in-inbox', 'inbox/decide.rs', '*notice == Notice::DeviceNotAccepted && matches!(self.signing, Signing::Ready(_))', 'false && matches!(self.signing, Signing::Ready(_))', 'a_decision_refused_for_the_app_offers_the_page_in_its_box_and_leaves_the_key_in_use'),
    ('refused-device-page-in-inbox-only', 'inbox/decide.rs', '*notice == Notice::DeviceNotAccepted && matches!(self.signing, Signing::Ready(_))', '*notice != Notice::NoDocument(desktop_decide::NoDocument::Cancelled) && matches!(self.signing, Signing::Ready(_))', 'a_decision_the_node_refused_is_back_in_the_box_with_why'),
    ('lost-notice-over', 'inbox/confirm.rs', 'Signing::Ready(_) => self.decisions.each(Deciding::without_notice),', 'Signing::Ready(_) => self.decisions.clone(),', 'a_key_that_signs_nothing_more_is_told_to_the_app_and_the_box_offers_to_add_it'),
    ('lost-confirmation-closed', 'inbox/confirm.rs', 'Signing::NotAdded | Signing::Unavailable => self.decisions.each(Deciding::cancel),', 'Signing::NotAdded | Signing::Unavailable => self.decisions.clone(),', 'a_key_that_goes_while_a_decision_is_made_leaves_none_that_is_stuck'),
    ('lost-key-in-use', 'inbox/confirm.rs', 'self.signing_device() == Some(device)', 'self.signing_device() == Some(device) || self.signing_device().is_some()', 'a_loss_the_decide_box_tells_counts_for_the_key_in_use_and_for_no_other'),
    ('lost-key-in-use-asked', 'frame/mod.rs', 'if self.inbox.read(cx).signs_with(device) {', 'if false {', 'a_loss_the_decide_box_tells_counts_for_the_key_in_use_and_for_no_other'),
    ('lost-page-again', 'frame/mod.rs', 'add.update(cx, |add, cx| add.start_again(awaited, cx));', 'let _ = (add, awaited);', 'a_key_that_is_lost_while_the_app_runs_leads_to_the_page_that_adds_it_again'),
    ('lost-page-again-backend', 'pair/mod.rs', 'self.backend = Arc::new(Mutex::new(Some((self.new_backend)())));', '', 'a_page_whose_key_was_given_up_starts_again_and_finds_the_key_lost'),
    ('lost-page-goes-on', 'pair/mod.rs', 'Screen::Added { .. } => {\n                let name', 'Screen::Added { .. } | Screen::Waiting { .. } => {\n                let name', 'a_page_whose_key_was_given_up_starts_again_and_finds_the_key_lost'),
    ('awaited-of-the-refusal', 'frame/mod.rs', '(Some(org), Some(signing)) => Awaited::RefusedBy { org, signing },', '(Some(_), Some(_)) => Awaited::AnyOrg,', 'the_page_waits_for_the_org_that_refused_the_app_and_the_other_org_signs_throughout'),
    ('awaited-by-a-request', 'pair/mod.rs', 'self.screen = screen.awaiting(&self.awaited);', 'self.screen = screen;', 'the_page_waits_for_the_org_that_refused_the_app_and_the_other_org_signs_throughout'),
    ('awaited-told-by-the-conversation', 'talk/conversation/mod.rs', 'cx.emit(add.clone())', 'cx.emit(AddThisApp { refused_by: add.refused_by.clone().filter(|_| false) })', 'the_page_waits_for_the_org_that_refused_the_app_and_the_other_org_signs_throughout'),
    ('awaited-told-by-talk', 'talk/mod.rs', 'cx.emit(add.clone())', 'cx.emit(crate::pair::AddThisApp { refused_by: add.refused_by.clone().filter(|_| false) })', 'the_page_waits_for_the_org_that_refused_the_app_and_the_other_org_signs_throughout'),
    ('awaited-kept', 'pair/mod.rs', 'self.awaited = awaited;', 'let _ = awaited;', 'a_page_that_waits_waits_for_the_org_it_was_last_wanted_for'),
    ('awaited-by-a-page-that-waits', 'pair/mod.rs', 'self.ask(Screen::start(&name), name, cx);', 'drop(name);', 'a_page_that_waits_waits_for_the_org_it_was_last_wanted_for'),
    ('awaited-asked-once', 'pair/mod.rs', 'Screen::Waiting { .. } if !self.is_working => {', 'Screen::Waiting { .. } => {', 'a_page_that_asks_again_is_not_asked_a_third_time_until_it_has_its_answer'),
    ('awaited-asked-again', 'pair/mod.rs', 'self.ask(Screen::start(&name), name, cx);', 'drop(name);\n                self.wait_and_read(cx);', 'a_page_that_waits_offers_a_new_key_once_the_key_it_asks_with_was_removed'),
    ('awaited-kept-by-the-screen', 'pair/mod.rs', 'let screen = this.screen.clone().after_asking(answer);', 'let screen = this.screen.clone();', 'a_page_that_waits_offers_a_new_key_once_the_key_it_asks_with_was_removed'),
    ('awaited-org-of-the-message', 'talk/send/mod.rs', 'self.target.as_ref().map(|target| target.org.clone());', 'None;', 'a_message_refused_for_the_app_offers_the_page_in_its_box_and_tells_no_loss'),
    ('awaited-org-of-the-decision', 'inbox/decide.rs', 'Id::parse(&key.org().org).ok()', 'Id::parse(&key.org().org).ok().filter(|_| false)', 'a_decision_refused_for_the_app_offers_the_page_in_its_box_and_leaves_the_key_in_use'),
    ('sign-device-not-refused', 'pair/signers.rs', 'Ok(DecisionAnswer::DeviceNotAccepted) => Err(SendFailure::DeviceNotAccepted),', 'Ok(DecisionAnswer::DeviceNotAccepted) => Err(SendFailure::Refused),', 'only_a_decision_the_node_has_reads_as_sent'),
    ('sign-gone-to-screen', 'app.rs', 'move |this, _, SignInGone, window, cx| on_gone(this, window, cx),\n        ));', 'move |_, _, SignInGone, _, _| drop(&on_gone),\n        ));', 'a_frame_that_finds_the_sign_in_gone_leads_to_an_expired_sign_in'),
    ('kept-shown', 'inbox/decide.rs', 'Stage::Kept(document) => Some(self.kept(detail, document, cx)),', 'Stage::Kept(_) => None,', 'a_decision_with_no_answer_is_sent_again_as_it_was_signed'),
    ('kept-send-again', 'inbox/decide.rs', '.on_click(cx.listener(|this, _, _, cx| this.send_again(cx))),', ',', 'a_decision_with_no_answer_is_sent_again_as_it_was_signed'),
    ('kept-carried', 'app.rs', 'this.kept = inbox.read(cx).unresolved();', 'let _ = inbox;', 'a_kept_decision_goes_on_to_the_next_inbox_of_its_account'),
    ('kept-restored', 'app.rs', 'inbox.update(cx, |view, _| view.begin_with(kept));', 'drop(kept);', 'a_kept_decision_goes_on_to_the_next_inbox_of_its_account'),
    ('kept-of-its-account', 'app.rs', '            self.kept = Decisions::default();\n', '', 'a_kept_decision_does_not_go_to_another_accounts_inbox'),
    ('sign-unanswered-not-sent', 'pair/signers.rs', 'Ok(DecisionAnswer::NotAnswering) => Err(SendFailure::Unreachable),', 'Ok(DecisionAnswer::NotAnswering) => Ok(()),', 'only_a_decision_the_node_has_reads_as_sent'),
    ('sign-envelope-body', 'pair/signers.rs', 'json!({ "envelope": document })', 'json!(document)', 'a_decision_goes_to_the_team_it_names_as_the_envelope_that_was_signed'),
    ('release-every-depth', 'pair/tests/release_tests.rs', 'if path.is_dir() {\n                files_under(&path)', 'if false {\n                files_under(&path)', 'the_release_folder_is_read_at_every_depth'),
    ('release-default-read', 'pair/tests/release_tests.rs', 'if default_features(manifest).contains(FEATURE) {', 'if false {', 'each_way_a_release_would_build_the_key_store_is_refused'),
    ('release-default-followed', 'pair/tests/release_tests.rs', 'next.extend(named(&feature));', '', 'each_way_a_release_would_build_the_key_store_is_refused'),
    ('release-file-names-feature', 'pair/tests/release_tests.rs', '.find(|(_, text)| text.contains(FEATURE) || text.contains("--all-features"))', '.find(|(_, text)| text.contains("--all-features"))', 'each_way_a_release_would_build_the_key_store_is_refused'),
    ('pair-start-failure', 'pair/starting.rs', 'start_device_key(store, books, scope).map_err(Failure::KeysNotStarted)', 'start_device_key(store, books, scope).map_err(|_| Failure::KeysNotStarted(NotStarted::BookUnread))', 'each_way_the_book_fails_a_start_is_the_failure_the_screen_carries'),
    ('pair-start-replacing', 'pair/starting.rs', '.replacing(store, books);', '; let _ = (store, books);', 'a_started_key_the_node_removed_is_replaced_through_the_store_and_book_it_was_started_with'),
    ('pair-start-line-written', 'pair/starting.rs', 'NotStarted::BookNotWritten => words.pairing_keys_not_written(),', 'NotStarted::BookNotWritten => words.pairing_keys_not_confirmed(),', 'each_failure_of_the_start_has_its_own_sentence_in_both_languages'),
    ('pair-start-line-confirmed', 'pair/starting.rs', 'NotStarted::BookNotConfirmed => words.pairing_keys_not_confirmed(),', 'NotStarted::BookNotConfirmed => words.pairing_keys_not_written(),', 'each_failure_of_the_start_has_its_own_sentence_in_both_languages'),
    ('pair-start-line-shown', 'pair/mod.rs', 'Failure::KeysNotStarted(why) => starting::keys_not_started_line(words, *why),', 'Failure::KeysNotStarted(_) => words.pairing_ask_failed(),', 'the_page_says_the_sentence_of_the_failure_of_the_start'),
    ('send-line-device', 'talk/send/lines.rs', 'Unposted::DeviceNotAccepted => words.composer_cannot_add_in(org),', 'Unposted::DeviceNotAccepted => words.composer_not_sent().to_owned(),', 'each_way_a_send_ends_is_said_in_its_own_words'),
    ('send-line-silent', 'talk/send/lines.rs', 'Unposted::NotAnswering => words.composer_not_answering().to_owned(),', 'Unposted::NotAnswering => words.composer_busy().to_owned(),', 'each_way_a_send_ends_is_said_in_its_own_words'),
    ('send-line-refused', 'talk/send/lines.rs', 'refusal_sentence(refusal_of(reason.as_deref()), words)', 'refusal_sentence(refusal_of(None), words)', 'a_refusal_is_told_in_the_apps_words_and_never_the_nodes'),
    ('send-line-empty', 'talk/send/lines.rs', 'DraftRefusal::Empty => None,', 'DraftRefusal::Empty => Some(words.composer_hidden().to_owned()),', 'what_is_wrong_with_the_words_is_said_and_an_empty_field_says_nothing'),
    ('send-line-wait', 'talk/send/lines.rs', '} => words.write_failure(\n            words.composer_busy(),', '} => words.write_failure(\n            words.composer_not_sent(),', 'a_busy_node_says_how_long_it_asked_to_wait_only_when_it_did'),
    ('send-box-kept', 'talk/writes.rs', 'if let Some(composer) = self.composers.get(place) {', 'if let Some(composer) = None::<&Entity<ComposerView>> {', 'what_was_written_in_a_conversation_is_there_when_it_is_opened_again_and_no_second_box_is_made'),
    ('send-page-box', 'talk/conversation/mod.rs', '.children(self.composer.clone())', '', 'the_box_is_under_a_conversation_that_was_read_and_a_message_it_sent_makes_a_read'),
    ('send-page-reads', 'talk/conversation/mod.rs', 'cx.subscribe(&composer, |this, _, _: &Sent, cx| this.start_reading(cx)),', 'cx.subscribe(&composer, |_, _, _: &Sent, _| {}),', 'the_box_is_under_a_conversation_that_was_read_and_a_message_it_sent_makes_a_read'),
    ('send-page-gone', 'talk/conversation/mod.rs', 'cx.subscribe(&composer, |_, _, _: &SignInGone, cx| cx.emit(SignInGone)),', 'cx.subscribe(&composer, |_, _, _: &SignInGone, _| {}),', 'a_sign_in_the_box_finds_gone_is_told_to_the_app'),
    ('send-draft-kept', 'talk/send/mod.rs', '.keep(&this.place, input.read(cx).value().as_ref());', '.keep(&this.place, "");', 'words_written_before_a_sign_in_ended_are_in_the_box_of_that_conversation_after_signing_in_and_no_other'),
    ('send-draft-restored', 'talk/send/mod.rs', '.default_value(kept)', '.default_value("")', 'words_written_before_a_sign_in_ended_are_in_the_box_of_that_conversation_after_signing_in_and_no_other'),
    ('send-draft-emptied', 'talk/send/drafts.rs', 'self.0.borrow_mut().insert(place.clone(), text.to_owned());', 'self.0.borrow_mut().entry(place.clone()).or_insert_with(|| text.to_owned());', 'a_box_that_was_emptied_keeps_nothing_for_the_next_page'),
    ('send-draft-above', 'app.rs', 'let drafts = self.drafts.clone();', 'let drafts = Drafts::default();', 'the_words_in_a_talk_box_are_still_there_after_the_sign_in_ended_and_came_back'),
    ('send-lock-gate', 'talk/send/mod.rs', '.disabled(self.holds_signed_message())', '.disabled(false)', 'the_field_takes_no_typing_while_a_signed_message_is_held_and_takes_it_again_after_write_again'),
    ('send-lock-retry', 'talk/send/flow.rs', ' || self.sending.can_retry()', '', 'the_field_takes_no_typing_while_a_signed_message_is_held_and_takes_it_again_after_write_again'),
    ('send-taken-clear', 'talk/send/flow.rs', 'if self.text(cx) == self.sent_words {', 'if true {', 'words_edited_after_a_failure_are_neither_replaced_by_the_old_message_nor_lost'),
    ('send-begin-only', 'talk/send/flow.rs', 'if !matches!(effect, Effect::Ask { .. }) {', 'if false {', 'a_press_while_a_send_is_under_way_moves_neither_its_time_nor_its_words'),
    ('send-account-clear', 'app.rs', 'if self.drafts_account.as_deref() != Some(key.account()) {', 'if false {', 'words_in_a_box_are_not_shown_to_another_account_that_signs_in'),
    ('send-account-same', 'app.rs', 'if self.drafts_account.as_deref() != Some(key.account()) {', 'if true {', 'the_words_in_a_talk_box_are_still_there_after_the_sign_in_ended_and_came_back'),
    ('stays-keeps', 'talk/send/flow.rs', 'self.sent = self.sent.with(message);', '', 'a_message_the_node_took_stays_in_the_conversation_until_its_copy_takes_its_place'),
    ('stays-settles', 'talk/conversation/mod.rs', 'composer.settle(&conversation.entries, cx);', '', 'a_message_the_node_took_stays_in_the_conversation_until_its_copy_takes_its_place'),
    ('stays-at-the-end', 'talk/conversation/entries.rs', 'self.sent_entry(shown.len() + offset, message, now, cx)', 'self.sent_entry(offset, message, now, cx)', 'a_message_the_node_took_stays_in_the_conversation_until_its_copy_takes_its_place'),
    ('stays-not-empty', 'talk/conversation/entries.rs', 'if conversation.entries.is_empty() && sent.is_empty() {', 'if conversation.entries.is_empty() {', 'a_read_that_fails_leaves_the_message_where_it_is'),
    ('stays-marked', 'talk/conversation/entries.rs', '.debug_selector(move || format!("entry-{index}-sending"))', '.debug_selector(move || format!("entry-{index}-sent"))', 'a_message_the_node_took_stays_in_the_conversation_until_its_copy_takes_its_place'),
    # Voice input in the box: nothing is heard before the agreement, a send and leaving stop the listening, and only finished words go in.
    ('voice-agreement', 'talk/send/voice.rs', 'speech.recognizer.sends_audio_away() && !speech.agreement.is_given()', 'false',
     'a_recognizer_that_sends_the_audio_away_listens_only_after_the_person_agreed'),
    ('voice-agreement-kept', 'talk/send/voice.rs', 'speech.recognizer.sends_audio_away() && !speech.agreement.is_given()', 'speech.recognizer.sends_audio_away()',
     'a_recognizer_that_sends_the_audio_away_listens_only_after_the_person_agreed'),
    ('voice-agreement-given', 'talk/send/voice.rs', '        speech.agreement.give();\n', '',
     'a_recognizer_that_sends_the_audio_away_listens_only_after_the_person_agreed'),
    ('voice-window-inactive', 'talk/send/voice.rs', 'if !window.is_window_active() {', 'if false {',
     'another_window_taking_the_focus_stops_the_listening'),
    ('voice-window-active', 'talk/send/voice.rs', 'if !window.is_window_active() {', 'if true {',
     'another_window_taking_the_focus_stops_the_listening'),
    ('voice-late-words', 'talk/send/voice.rs', '        self.voice.heard = None;\n', '',
     'a_send_stops_the_listening_first_and_signs_only_what_is_in_the_field'),
    ('voice-session-dropped', 'talk/send/voice.rs', '        self.voice.session = None;\n', '',
     'a_send_stops_the_listening_first_and_signs_only_what_is_in_the_field'),
    ('voice-held', 'talk/send/voice.rs', '.disabled(self.holds_signed_message())', '.disabled(false)',
     'nothing_is_heard_into_a_field_that_a_send_holds'),
    ('voice-stop', 'talk/send/voice.rs', '                    session.stop();\n', '',
     'a_second_press_asks_the_recognizer_to_stop_and_its_end_ends_the_listening'),
    ('voice-problem', 'talk/send/voice.rs', '                self.voice.problem = problem;\n', '',
     'a_problem_is_said_and_typing_goes_on'),
    ('voice-problem-cleared', 'talk/send/voice.rs', '                self.voice.problem = None;\n', '',
     'a_problem_is_said_and_typing_goes_on'),
    ('voice-send-stops', 'talk/send/flow.rs', '        self.stop_voice(cx);\n', '',
     'a_send_stops_the_listening_first_and_signs_only_what_is_in_the_field'),
    ('voice-back-stops', 'talk/mod.rs', '            this.stop_listening(cx);\n', '',
     'leaving_the_conversation_or_the_page_stops_the_listening'),
    ('voice-page-stops', 'talk/mod.rs', '        self.stop_listening(cx);\n', '',
     'leaving_the_conversation_or_the_page_stops_the_listening'),
]
for case in SEND_CASES:
    run_case(case, "agency-desktop")

SPEECH_CASES = [
    ('speech-gap-english', 'lib.rs', 'language == Language::English\n', 'language != Language::Japanese || true\n',
     'japanese_words_get_no_space'),
    ('speech-gap-white-space', 'lib.rs', '!last.is_whitespace()', 'true',
     'english_words_get_a_space_after_a_word_and_none_after_white_space'),
    ('speech-trim', 'lib.rs', 'let words = spoken.trim();', 'let words = spoken;',
     'english_words_get_a_space_after_a_word_and_none_after_white_space'),
    ('speech-privacy', 'lib.rs', 'PRIVACY_NOT_ACCEPTED => Problem::OnlineOff,', '',
     'an_error_at_the_start_says_what_to_change_where_the_system_tells_it'),
    ('speech-quiet-end', 'lib.rs', '0 | 5 | 7 | 8 => None,', '0 | 5 | 7 => None,',
     'an_ended_listening_is_a_problem_only_for_what_stops_it_unasked'),
]
for case in SPEECH_CASES:
    # mutants: skip next line: it only starts the speech crate's cases, which the desktop-mutants job runs and reports one by one
    run_case(case, "desktop-speech")
