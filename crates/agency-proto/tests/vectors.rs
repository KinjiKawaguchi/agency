//! The test vectors: `testdata/vectors.json` is what the protocol's code makes of the fixed keys and values here
//! (`AGENCY_WRITE_VECTORS=1` writes it again; CI fails when an existing entry changes).
// One `json!` holds every entry, and each entry is a level of the macro's expansion.
#![recursion_limit = "256"]
use agency_proto::canonical::canonical_of;
use agency_proto::{
    AccountKey, Device, DeviceChange, DeviceOp, EnvelopeId, Kind, Signed, Timestamp,
};
mod common;
use common::agent_settings_vectors::{org_with_agent_settings, org_with_refused_agent_settings};
use common::agent_unit_key_vectors::{
    agent_unit_keys_vectors, agent_unit_limits_optional_vectors, agent_unit_whole_subtree_vectors,
    label_fold_vectors,
};
use common::device_vectors::*;
use common::held_approval_vectors::held_approval_vectors;
use common::org_nodes_vectors::{
    org_with_node_proof, org_with_nodes, org_with_refused_node_proofs, org_with_refused_nodes,
};
use common::org_vectors::*;
use common::plugin_vectors::{
    part_tones, plugin_kept_key, plugin_malformed_known_part, plugin_numbers, plugin_rule_items,
    plugin_translations, plugin_uncounted, plugin_uncounted_causes, plugin_unread, plugin_vectors,
};
use common::read_vectors::*;
use common::root_approval_vectors::{draft_code_vector, root_approval_vectors};
use common::unit_key_vectors::unit_keys_vectors;
use common::weak_key_vectors::weak_keys_vectors;
use common::working_settings_vectors::{
    org_with_refused_working_settings, org_with_working_settings,
};
use common::*;

#[test]
fn vectors_match_testdata() {
    let key = AccountKey::from_seed([7u8; 32]);
    let device_key = AccountKey::from_seed([9u8; 32]);
    let mut body = envelope(AT);
    body.id = EnvelopeId::try_from("00112233445566778899aabbccddeeff".to_owned()).unwrap();
    let signed = Signed::sign(Kind::Envelope, body.clone(), id("laptop"), &device_key).unwrap();
    let org = genesis(&key);
    let first_device = DeviceChange {
        org: id("acme"),
        account: id("alice"),
        op: DeviceOp::Add {
            device: Box::new(Device::new(
                id("laptop"),
                "Laptop".into(),
                device_key.public(),
                Timestamp::parse(AT).unwrap(),
            )),
        },
        at: Timestamp::parse(AT).unwrap(),
    };
    let change = Signed::sign(Kind::Device, first_device.clone(), id("alice"), &key).unwrap();
    let comment = comment_envelope();
    let signed_comment =
        Signed::sign(Kind::Envelope, comment.clone(), id("laptop"), &device_key).unwrap();
    let (moved_to_units, in_units) = org_units_vectors(&key, &org);
    let moved_signed = org_moved_to_units(&key, &org);
    let in_units_signed = org_in_units(&key, &moved_signed);
    let (with_unit_budgets, unit_budget_with_plan) = unit_budget_vectors(&key, &in_units_signed);
    let prioritize = prioritize_envelope();
    let signed_prioritize = Signed::sign(
        Kind::Envelope,
        prioritize.clone(),
        id("laptop"),
        &device_key,
    )
    .unwrap();
    let create_ticket = create_ticket_envelope();
    let signed_create_ticket = Signed::sign(
        Kind::Envelope,
        create_ticket.clone(),
        id("laptop"),
        &device_key,
    )
    .unwrap();
    let set_status = set_status_envelope();
    let signed_set_status = Signed::sign(
        Kind::Envelope,
        set_status.clone(),
        id("laptop"),
        &device_key,
    )
    .unwrap();
    let assign = assign_envelope();
    let signed_assign =
        Signed::sign(Kind::Envelope, assign.clone(), id("laptop"), &device_key).unwrap();
    let message = message();
    let signed_message =
        Signed::sign(Kind::Message, message.clone(), id("laptop"), &device_key).unwrap();
    let answering = message_with_reply();
    let signed_answering =
        Signed::sign(Kind::Message, answering.clone(), id("laptop"), &device_key).unwrap();
    let actual = serde_json::json!({
        "seed": "0707070707070707070707070707070707070707070707070707070707070707",
        "publicKey": key.public().encoded(),
        "fingerprint": key.public().fingerprint(),
        "device": {
            "seed": "0909090909090909090909090909090909090909090909090909090909090909",
            "publicKey": device_key.public().encoded(),
            "pairingCode": device_key.public().pairing_code(),
        },
        "envelope": { "canonical": canonical_of(&body).unwrap(), "signer": "laptop", "signature": signed.signature },
        "deviceChange": { "canonical": canonical_of(&first_device).unwrap(), "signer": "alice", "signature": change.signature },
        "org": { "canonical": canonical_of(&org.body).unwrap(), "signature": org.signature, "digest": org.digest() },
        "commentEnvelope": { "canonical": canonical_of(&comment).unwrap(), "signer": "laptop", "signature": signed_comment.signature },
        "prioritizeEnvelope": { "canonical": canonical_of(&prioritize).unwrap(), "signer": "laptop", "signature": signed_prioritize.signature },
        "createTicketEnvelope": { "canonical": canonical_of(&create_ticket).unwrap(), "signer": "laptop", "signature": signed_create_ticket.signature },
        "setStatusEnvelope": { "canonical": canonical_of(&set_status).unwrap(), "signer": "laptop", "signature": signed_set_status.signature },
        "assignEnvelope": { "canonical": canonical_of(&assign).unwrap(), "signer": "laptop", "signature": signed_assign.signature },
        "canonical": canonical_cases(),
        "p256Device": p256_device(&canonical_of(&comment).unwrap()),
        "orgWithPlan": org_with_plan(&key, &org),
        "orgWithSeats": org_with_seats(&key, &org),
        "orgWithClaimedSeat": org_with_a_claimed_seat(&key, &org),
        "orgWithHostedMember": org_with_hosted_member(&key, &org),
        "orgWithDeviceCustody": org_with_device_custody(&key, &org),
        "rootRotation": root_rotation(&key, &org),
        "rootRecovery": root_recovery(&key, &org),
        "orgWithOutcomes": org_with_outcomes(&key, &org),
        "deviceChangeP256": device_change_p256(),
        "deviceChangeHardware": device_change_with_custody(agency_proto::Custody::Hardware),
        "deviceChangeBrowser": device_change_with_custody(agency_proto::Custody::Browser),
        "deviceChangeFile": device_change_with_custody(agency_proto::Custody::File),
        "signedRead": signed_read(&key),
        "agentCall": agent_call(),
        "viewTag": view_tag_vector(),
        "orgMovedToUnits": moved_to_units,
        "orgInUnits": in_units,
        "orgWithUnitBudgets": with_unit_budgets,
        "orgUnitBudgetWithPlan": unit_budget_with_plan,
        "richOrgMovedToUnits": rich_org_moved_to_units(&key, &org),
        "orgShapeChangesRefused": refused_shape_changes(&key, &org),
        "orgMovedToUnitsWithAgents": moved_with_agents_vector(&key, &org),
        "message": { "canonical": canonical_of(&message).unwrap(), "signer": "laptop", "signature": signed_message.signature },
        "messageP256": message_p256(&message),
        "messageWithReply": { "canonical": canonical_of(&answering).unwrap(), "signer": "laptop", "signature": signed_answering.signature },
        "unitKeys": unit_keys_vectors(&key, &org),
        "weakKeys": weak_keys_vectors(),
        "fundingAccount": funding_account_vector(),
        "orgWithTargets": org_with_targets(&key, &org_in_units(&key, &org_moved_to_units(&key, &org))),
        "viewTagWithVia": view_tag_with_via_vector(),
    });
    // The json! above is at the macro's recursion limit, so the newest entries join it here.
    let actual = with_entries(
        actual,
        [
            ("p256HighS", p256_high_s(&canonical_of(&comment).unwrap())),
            (
                "reasonCodes",
                serde_json::json!(agency_proto::reason::ReasonCode::ALL),
            ),
            ("agentUnitKeys", agent_unit_keys_vectors(&key, &org)),
            ("labelFold", label_fold_vectors()),
            ("plugins", plugin_vectors()),
            ("pluginKeptKey", plugin_kept_key()),
            ("deviceChangeRename", device_change_rename()),
            ("pluginMalformedKnownPart", plugin_malformed_known_part()),
            (
                "orgWithTeamTalk",
                org_with_team_talk(&key, &in_units_signed),
            ),
            (
                "orgWithTeamParticipants",
                org_with_team_participants(&key, &in_units_signed),
            ),
            ("rootRecoveryNode", root_recovery_node(&key, &org)),
            ("pluginRuleItems", plugin_rule_items()),
            ("pluginNumbers", plugin_numbers()),
            ("partTones", part_tones()),
            ("pluginTranslations", plugin_translations()),
            ("deviceChangeRemove", device_change_remove()),
            (
                "orgWithRepeatedPartyId",
                org_with_repeated_party_id(&key, &in_units_signed),
            ),
            ("viewTagWithParents", view_tag_with_parents_vector()),
            (
                "viewTagWithParentState",
                view_tag_with_parent_state_vector(),
            ),
            (
                "agentUnitLimitsOptional",
                agent_unit_limits_optional_vectors(&key, &org),
            ),
            (
                "orgWithTeamParticipantsRefused",
                org_with_refused_team_participants(&key, &in_units_signed),
            ),
            ("rootApproval", root_approval_vectors(&key)),
            ("draftCode", draft_code_vector(&key)),
            (
                "agentUnitWholeSubtree",
                agent_unit_whole_subtree_vectors(&key, &org),
            ),
            (
                "orgWithAgentSettings",
                org_with_agent_settings(&key, &in_units_signed),
            ),
            (
                "orgWithAgentSettingsRefused",
                org_with_refused_agent_settings(&key, &in_units_signed),
            ),
            ("orgWithNodes", org_with_nodes(&key, &in_units_signed)),
            (
                "orgWithNodesRefused",
                org_with_refused_nodes(&key, &in_units_signed),
            ),
            (
                "orgWithNodeProof",
                org_with_node_proof(&key, &in_units_signed),
            ),
            (
                "orgWithNodeProofRefused",
                org_with_refused_node_proofs(&key, &in_units_signed),
            ),
            ("heldApproval", held_approval_vectors(&key)),
            ("orgWithSharedKpi", org_with_shared_kpi(&key, &org)),
            (
                "orgWithWorkingSettings",
                org_with_working_settings(&key, &in_units_signed),
            ),
            (
                "orgWithWorkingSettingsRefused",
                org_with_refused_working_settings(&key, &in_units_signed),
            ),
            ("pluginUnread", plugin_unread()),
            ("pluginUncounted", plugin_uncounted()),
            ("pluginUncountedCauses", plugin_uncounted_causes()),
            ("claimRedeem", claim_redeem(&device_key)),
        ],
    );
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../testdata/vectors.json");
    if std::env::var("AGENCY_WRITE_VECTORS").is_ok() {
        std::fs::write(path, serde_json::to_string_pretty(&actual).unwrap() + "\n").unwrap();
    }
    let expected: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(path)
            .expect("testdata/vectors.json is missing (write it with AGENCY_WRITE_VECTORS=1)"),
    )
    .unwrap();
    assert_eq!(actual, expected);
}

/// `vectors` with `entries` added at the top level.
fn with_entries<const N: usize>(
    vectors: serde_json::Value,
    entries: [(&str, serde_json::Value); N],
) -> serde_json::Value {
    let serde_json::Value::Object(mut map) = vectors else {
        unreachable!("the vectors are an object")
    };
    map.extend(entries.map(|(name, value)| (name.to_owned(), value)));
    serde_json::Value::Object(map)
}
