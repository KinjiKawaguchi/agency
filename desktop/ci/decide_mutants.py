"""Break each deciding line of desktop-decide (#2138, slice 1) and require the test that protects it to fail."""
import os
import pathlib
import subprocess

import mutant_legs

assert os.environ.get("CI") == "true", "Desktop tests run in GitHub CI only"
root = pathlib.Path(__file__).resolve().parents[1]
crates = root / "crates"
output = root / "artifacts"
output.mkdir(exist_ok=True)

NO_DOCUMENT = "stage: reviewing(Some(Notice::NoDocument(why))),"
NOT_SENT = "stage: reviewing(Some(Notice::NotSent(why))),"
EMPTIED = "\n                    draft: Draft::default(),"

# (name, file, [(deciding text, replacement), ...], test): every edit of a case is applied together.
cases = [
    ("silent", "provider.rs", [("silent: false,", "silent: true,")],
     "one_send_asks_the_provider_once_and_never_silently"),
    ("asked-once", "deciding.rs",
     [("let stage = Stage::AwaitingPresence {\n                    prepared,\n                    is_stale: false,\n                };",
       "let stage = Stage::Prepared(prepared);")],
     "a_prepared_decision_gives_its_request_once"),
    ("no-retry", "deciding.rs",
     [("match complete(prepared, outcome) {", "match complete(prepared.clone(), outcome) {"),
      (NO_DOCUMENT, "stage: Stage::Prepared(prepared),")],
     "no_answer_but_a_signature_signs_or_sends_anything_and_none_is_retried"),
    ("confirm-first", "deciding.rs",
     [("Ok(prepared) if confirmation == Confirmation::Ask || self.is_confirmation_forced => {",
       "Ok(prepared) if false => {")],
     "the_confirmation_asks_nothing_until_confirmed_and_a_cancel_asks_nothing"),
    ("digest-once", "provider.rs",
     [("digest: Sha256::digest(text).into(),", "digest: Sha256::digest(Sha256::digest(text)).into(),")],
     "the_digest_is_one_sha256_of_the_signed_text"),
    ("kind-line", "prepare.rs", [("const KIND: Kind = Kind::Envelope;", "const KIND: Kind = Kind::Message;")],
     "the_provider_signs_the_reviewed_envelope"),
    ("low-s", "complete.rs", [("signature.normalize_s().to_bytes()", "signature.to_bytes()")],
     "a_high_s_signature_still_gives_a_document_with_the_low_s"),
    ("signed-trim", "prepare.rs", [("text: draft.text.trim().to_owned(),", "text: draft.text.clone(),")],
     "the_words_signed_have_no_blank_around_them"),
    ("comment", "prepare.rs", [("SendKind::Comment => None,", "SendKind::Comment => draft.choice.clone(),")],
     "a_comment_never_carries_an_option"),
    ("unknown-option", "prepare.rs",
     [("Some(key) if !decidable.option_keys", "Some(key) if false && !decidable.option_keys")],
     "deciding_takes_one_of_the_requests_options"),
    ("need-option", "prepare.rs",
     [("None if send == SendKind::Decide &&", "None if false && send == SendKind::Decide &&")],
     "deciding_takes_one_of_the_requests_options"),
    ("not-a-decision", "prepare.rs",
     [("if !matches!(kind, EnvelopeKind::Answer | EnvelopeKind::Judge) {", "if false {")],
     "deciding_takes_one_of_the_requests_options"),
    ("held", "deciding.rs", [("_ if is_changed => Stage::Held,", "_ if false => Stage::Held,")],
     "a_rewritten_explanation_before_the_check_drops_the_prepared_decision"),
    ("forced-confirmation", "deciding.rs", [(" || self.is_confirmation_forced", "")],
     "a_rewritten_explanation_before_the_check_drops_the_prepared_decision"),
    ("stale-marked", "deciding.rs", [("is_stale: is_stale || is_changed", "is_stale")],
     "a_rewritten_explanation_during_the_check_sends_nothing_even_when_signed"),
    ("stale-dropped", "deciding.rs",
     [("Stage::AwaitingPresence { is_stale: true, .. } => Self {",
       "Stage::AwaitingPresence { is_stale: true, .. } if false => Self {")],
     "a_rewritten_explanation_during_the_check_sends_nothing_even_when_signed"),
    ("held-after-send", "deciding.rs",
     [("(Stage::Sending(_), Err(_)) if !is_read => Self {", "(Stage::Sending(_), Err(_)) if false => Self {")],
     "a_send_not_taken_after_a_rewrite_holds_the_box_for_the_new_explanation"),
    ("held-on-poll", "deciding.rs",
     [("Stage::Held if !is_changed => Stage::Reviewing { notice: None },", "Stage::Held => Stage::Reviewing { notice: None },")],
     "a_second_read_of_the_same_rewrite_keeps_the_box_held"),
    ("forced-spent-on-show", "deciding.rs",
     [("stage: Stage::Confirming(prepared),", "stage: Stage::Confirming(prepared),\n                    is_confirmation_forced: false,")],
     "a_confirmation_asked_by_a_rewrite_is_spent_only_by_confirming"),
    ("forced-kept", "deciding.rs",
     [("stage: Stage::Prepared(prepared),\n                is_confirmation_forced: false,", "stage: Stage::Prepared(prepared),")],
     "a_confirmation_asked_by_a_rewrite_is_spent_only_by_confirming"),
    ("edit-guard", "deciding.rs",
     [("Stage::Reviewing { .. } | Stage::Held => Self { draft, ..self },", "_ => Self { draft, ..self },")],
     "nothing_typed_while_the_box_is_closed_changes_what_was_written"),
    ("gone", "deciding.rs", [("stage: Stage::Gone,", "stage: self.stage,")],
     "a_request_gone_during_the_check_sends_nothing"),
    ("draft-cancel", "deciding.rs", [("stage: reviewing(notice),", "stage: reviewing(notice)," + EMPTIED)],
     "a_cancel_or_a_failure_keeps_what_was_written"),
    ("draft-unsigned", "deciding.rs", [(NO_DOCUMENT, NO_DOCUMENT + EMPTIED)],
     "a_cancel_or_a_failure_keeps_what_was_written"),
    ("draft-not-sent", "deciding.rs", [(NOT_SENT, NOT_SENT + EMPTIED)],
     "a_cancel_or_a_failure_keeps_what_was_written"),
    ("qual-software", "qualify.rs", [("if policy.provider != ProviderKind::Hardware {", "if policy.provider == ProviderKind::Unknown {")],
     "a_key_is_accepted_only_when_every_fact_of_its_policy_allows_it"),
    ("qual-imported", "qualify.rs", [("if !policy.is_generated_in_provider {", "if false {")], "a_key_is_accepted_only_when_every_fact_of_its_policy_allows_it"),
    ("qual-export", "qualify.rs", [("if policy.is_exportable {", "if false {")], "a_key_is_accepted_only_when_every_fact_of_its_policy_allows_it"),
    ("qual-archive", "qualify.rs", [("if policy.is_archivable {", "if false {")], "a_key_is_accepted_only_when_every_fact_of_its_policy_allows_it"),
    ("qual-presence", "qualify.rs", [("if !policy.asks_presence_each_use {", "if false {")], "a_key_is_accepted_only_when_every_fact_of_its_policy_allows_it"),
    ("custody-requested", "qualify.rs", [("pub const fn requested_custody(self) -> Custody {\n        Custody::Hardware", "pub const fn requested_custody(self) -> Custody {\n        Custody::File")],
     "only_a_qualified_key_asks_for_hardware_custody"),
    ("custody-raised", "qualify.rs", [("None => Custody::File,", "None => Custody::Hardware,")],
     "an_approval_signs_the_custody_the_request_asked_for_and_never_a_higher_one"),
    ("custody-raised-some", "qualify.rs", [("Some(custody) => custody,", "Some(_) => Custody::Hardware,")],
     "an_approval_signs_the_custody_the_request_asked_for_and_never_a_higher_one"),
    ("run-verdict", "qualification.rs", [(".all(|finding| finding.verdict == Verdict::Passed)", ".any(|finding| finding.verdict == Verdict::Passed)")],
     "a_software_provider_is_refused_and_nothing_is_signed"),
    ("run-policy-skip", "qualification.rs", [("if is_policy_accepted {", "if true {")],
     "a_software_provider_is_refused_and_nothing_is_signed"),
    ("run-export", "qualification.rs", [("if key.refuses_private_export() {", "if true {")],
     "a_provider_that_exports_the_private_key_fails_that_check_only"),
    ("run-signature", "qualification.rs", [("public_key.verify(TEXT, &signature))", "{ let _ = &signature; true })")],
     "a_signature_that_does_not_verify_fails_the_signature_checks"),
    ("run-presence", "qualification.rs", [("asks_after_first == asks_before + 1 && asks_after_second == asks_after_first + 1;", "asks_after_first == asks_before + 1;")],
     "a_provider_that_does_not_ask_for_the_second_signature_fails_the_presence_check"),
    ("run-cancel", "qualification.rs", [("Outcome::Cancelled => Verdict::Passed,", "Outcome::Cancelled | Outcome::Signed(_) => Verdict::Passed,")],
     "a_provider_that_signs_after_a_cancellation_fails_the_cancellation_check"),
    ("run-silent", "qualification.rs", [("Outcome::SilentContext => Verdict::Passed,", "Outcome::SilentContext | Outcome::Signed(_) => Verdict::Passed,")],
     "a_provider_that_signs_without_asking_when_told_not_to_ask_fails_the_silent_check"),
    ("run-reopen", "qualification.rs", [("if !key.reopen() {", "if false {")],
     "a_key_that_reopens_as_another_key_fails_the_reopen_check"),
    ("run-loss", "qualification.rs", [("Outcome::KeyInvalidated => Verdict::Passed,", "Outcome::KeyInvalidated | Outcome::Signed(_) => Verdict::Passed,")],
     "a_key_that_still_signs_after_it_was_lost_fails_the_loss_check"),
    ("run-write", "qualification.rs", [("std::fs::write(path, record.to_json())", "Ok(())")],
     "the_record_is_written_to_the_file_named"),
    ("scope-node", "keys.rs", [("node: node.into(),", "node: String::new(),")],
     "the_same_account_name_on_another_node_has_no_key_and_is_not_given_this_one"),
    ("scope-fallback", "keys.rs", [("self.records.get(scope)", "self.records.get(scope).or_else(|| self.records.values().next())")],
     "the_same_account_name_on_another_node_has_no_key_and_is_not_given_this_one"),
    ("scope-replace", "keys.rs", [("if self.records.contains_key(&scope) {", "if false {")],
     "a_pair_that_has_a_key_is_never_given_another_by_the_book"),
    ("scope-remove", "keys.rs", [("records.remove(scope);", "records.clear();")],
     "a_removed_key_is_gone_for_its_pair_only_and_the_pair_may_then_be_given_another"),
    ("scope-reference-account", "keys.rs", [("for part in [self.node.as_bytes(), self.account.as_str().as_bytes()] {", "for part in [self.node.as_bytes()] {")],
     "two_pairs_never_share_the_name_their_key_is_kept_under"),
    ("scope-reference-length", "keys.rs", [("            hasher.update((part.len() as u64).to_be_bytes());\n", "")],
     "the_name_of_a_key_follows_each_part_of_the_pair_with_its_length"),
    ("life-changed", "lifetime.rs", [("if held.public != *record.public() {", "if false {")],
     "a_key_under_the_kept_name_with_another_public_key_is_refused"),
    ("life-fact-read", "lifetime.rs", [("policy_of(&held.facts, record.is_generated_in_provider())", "policy_of(&held.facts, true)")],
     "a_record_that_does_not_say_the_app_generated_the_key_is_refused"),
    ("life-fact-written", "keys.rs", [("Self::loaded(reference, public, true)", "Self::loaded(reference, public, false)")],
     "a_pair_with_none_kept_gets_one_made_under_its_own_name_and_kept_as_generated_there"),
    ("life-make-only-when-none", "lifetime.rs", [("if book.find(scope).is_some() {", "if false {")],
     "a_pair_that_has_a_key_kept_gets_no_other_and_the_provider_is_not_asked"),
    ("life-name-taken", "lifetime.rs", [("StoreFailure::Exists => Unavailable::NameTaken,", "StoreFailure::Exists => Unavailable::Failed,")],
     "a_key_the_provider_already_has_under_the_name_is_not_overwritten"),
    ("life-refused-deleted", "lifetime.rs", [("            store.delete(&reference);\n            return Err(Unavailable::Refused(refusal));", "            return Err(Unavailable::Refused(refusal));")],
     "a_key_made_with_facts_that_are_refused_is_deleted_and_not_kept"),
    ("life-book-kept", "lifetime.rs", [("    Ok((\n        kept,", "    Ok((\n        book.clone(),")],
     "a_pair_with_none_kept_gets_one_made_under_its_own_name_and_kept_as_generated_there"),
    ("life-fact-provider", "lifetime.rs", [("        provider: facts.provider,", "        provider: ProviderKind::Hardware,")],
     "a_key_opens_only_when_it_is_there_the_one_kept_and_every_fact_allows_it"),
    ("life-fact-export", "lifetime.rs", [("        is_exportable: facts.is_exportable,", "        is_exportable: false,")],
     "a_key_opens_only_when_it_is_there_the_one_kept_and_every_fact_allows_it"),
    ("life-fact-archive", "lifetime.rs", [("        is_archivable: facts.is_archivable,", "        is_archivable: false,")],
     "a_key_opens_only_when_it_is_there_the_one_kept_and_every_fact_allows_it"),
    ("life-fact-presence", "lifetime.rs", [("        asks_presence_each_use: facts.asks_presence_each_use,", "        asks_presence_each_use: true,")],
     "a_key_opens_only_when_it_is_there_the_one_kept_and_every_fact_allows_it"),
    ("life-record-from-file", "lifetime.rs",
     [("KeyRecord::created(reference.clone(), held.public.clone())", "KeyRecord::loaded(reference.clone(), held.public.clone(), true)")],
     "only_make_device_key_builds_a_record_with_the_fact_set"),
    ("cng-fact-export-literal", "desktop-cng:key.rs",
     [("            is_exportable: export_flags.is_none_or(|flags| flags & export_mask != 0),", "            is_exportable: false,")],
     "no_fact_the_adapter_reports_is_a_literal"),
    ("cng-fact-presence-literal", "desktop-cng:key.rs",
     [("            asks_presence_each_use: ui_flags(key)\n                .is_some_and(|flags| flags & NCRYPT_UI_FORCE_HIGH_PROTECTION_FLAG != 0),", "            asks_presence_each_use: true,")],
     "no_fact_the_adapter_reports_is_a_literal"),
    ("cng-fact-made-literal", "desktop-cng:key.rs",
     [("is_generated_in_provider: self.was_made_here,", "is_generated_in_provider: true,")],
     "no_fact_the_adapter_reports_is_a_literal"),
    ("cng-fact-unread", "desktop-cng:key.rs",
     [("let export_flags = property_u32(key, NCRYPT_EXPORT_POLICY_PROPERTY);", "let export_flags = Some(0u32);")],
     "each_fact_comes_from_a_property_of_the_key"),
    ("life-gone-failed", "lifetime.rs", [("StoreFailure::Missing => Unavailable::Gone,", "StoreFailure::Missing => Unavailable::Failed,")],
     "a_key_that_is_gone_is_reported_and_no_other_is_made_in_its_place"),
    ("message-kind", "message.rs", [("const KIND: Kind = Kind::Message;", "const KIND: Kind = Kind::Envelope;")],
     "the_signing_text_is_the_protocols_text_of_a_message_and_not_of_a_decision"),
    ("message-org", "message.rs", [("org: target.org.clone(),", 'org: Id::parse("acme").unwrap(),')],
     "the_message_names_what_the_person_opened_and_who_they_are"),
    ("message-team", "message.rs", [("team: target.team.clone(),", 'team: Id::parse("app").unwrap(),')],
     "the_message_names_what_the_person_opened_and_who_they_are"),
    ("message-to", "message.rs", [("to: target.talk_with.clone(),", 'to: "lead".to_owned(),')],
     "the_message_names_what_the_person_opened_and_who_they_are"),
    ("message-account", "message.rs", [("account: signer.account.clone(),", 'account: Id::parse("alice").unwrap(),')],
     "the_message_names_what_the_person_opened_and_who_they_are"),
    ("message-no-reply-hint", "message.rs", [("in_reply_to: None,", 'in_reply_to: Some("r-1".to_owned()),')],
     "the_message_names_what_the_person_opened_and_who_they_are"),
    ("message-text-trimmed", "message.rs", [("text: text.to_owned(),", "text: text.trim().to_owned(),")],
     "the_text_is_kept_with_its_spaces_and_lines"),
    ("message-validated", "message.rs", [("    message.validate().map_err(|_| NotPrepared::Shape)?;\n", "")],
     "a_text_the_protocol_refuses_or_an_agent_it_does_not_name_is_not_prepared"),
    ("message-ask-silent", "provider.rs", [("            silent: false,\n        }\n    }\n}", "            silent: true,\n        }\n    }\n}")],
     "the_provider_is_asked_for_the_key_of_the_device_and_the_digest_of_the_text_once"),
    ("message-body", "message.rs", [("serde_json::to_vec(&SignedMessageInput { message: signed })", "serde_json::to_vec(&signed)")],
     "the_body_posted_is_the_signed_message_as_the_protocols_input_and_nothing_else"),
]


def run_case(case):
    name, file, edits, test = case
    # A file is the deciding crate's own, or "crate:file" for another crate of the desktop.
    package, _, relative = file.rpartition(":")
    package = package or "desktop-decide"
    path = crates / package / "src" / relative
    original = path.read_text()
    mutated = original
    for deciding, replacement in edits:
        assert mutated.count(deciding) == 1, (name, "deciding line changed", deciding)
        mutated = mutated.replace(deciding, replacement)
    if not mutant_legs.picked(name):
        return
    command = ["cargo", "test", "--locked", "-p", package, *mutant_legs.targets(package, test, exact=True),
               "--", "--exact", test]
    try:
        path.write_text(mutated)
        result = subprocess.run(
            command, cwd=root,
            text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
        )
        (output / f"decide-mutant-{name}.txt").write_text(result.stdout)
        assert result.returncode != 0 and f"{test} ... FAILED" in result.stdout, (name, result.stdout)
        print(f"KILLED decide {name}: {test}", flush=True)
    finally:
        path.write_text(original)


for case in cases:
    run_case(case)
