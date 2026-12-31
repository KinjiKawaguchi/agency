//! The browser and the protocol must see the same ordered differences for settings.
//! Regenerate with AGENCY_WRITE_VECTORS=1 cargo test -p agency-proto --test settings_words.
use agency_proto::{root_approval::draft_words, AccountKey, OrgDefinition};
use serde_json::{json, Value};

fn organization() -> Value {
    let fixture = |n| AccountKey::from_seed([n; 32]).public();
    json!({
        "org":"studio", "label":"Studio", "version":1, "shape":2, "at":"2026-12-21T12:00:00Z",
        "root":{
            "account":"owner", "publicKey":fixture(1),
            "delegations":[
                {"unit":"apps","account":"lead","publicKey":fixture(2),"units":2,"agents":2},
                {"unit":"ops","account":"other","publicKey":fixture(3),"units":1,"agents":1}
            ],
            "agentDelegations":[{"unit":"ops","agent":"runner","publicKey":fixture(4),
                "units":[],"agents":[],"externals":[],"weeklyBudgetCeilingUsd":40}]
        },
        "units":[
            {"id":"apps","label":"Apps","team":{"node":"https://a.example","owner":"lead","talk":{"custody":["hardware","browser"]}}},
            {"id":"ops","label":"Ops","team":{"node":"https://b.example"}},
            {"id":"empty","label":"Empty"}
        ],
        "people":[{"id":"lead","label":"Lead","account":"lead","department":null,"role":"member"}],
        "agents":[{"id":"runner","label":"Runner","unit":"ops","job":"Check"}],
        "revoked":[], "departments":[], "teams":[]
    })
}

fn edits() -> Vec<Value> {
    vec![
        json!({"kind":"renameTeam","id":"apps","label":"制作"}),
        json!({"kind":"setTeamNode","id":"apps","node":"https://b.example"}),
        json!({"kind":"removeBrowserAccess","id":"apps"}),
        json!({"kind":"endDelegation","id":"apps","account":"lead"}),
        json!({"kind":"endDelegation","id":"ops","agent":"runner"}),
        json!({"kind":"deleteEmptyTeam","id":"empty"}),
        json!({"kind":"setAgentJob","id":"runner","job":"Inspect"}),
    ]
}

fn change(mut body: Value, edit: &Value) -> Value {
    match edit["kind"].as_str().unwrap() {
        "renameTeam" => body["units"][0]["label"] = edit["label"].clone(),
        "setTeamNode" => body["units"][0]["team"]["node"] = edit["node"].clone(),
        "removeBrowserAccess" => {
            body["units"][0]["team"]["talk"]["custody"] = json!(["hardware"]);
        }
        "endDelegation" if edit.get("agent").is_some() => {
            body["root"]
                .as_object_mut()
                .unwrap()
                .remove("agentDelegations");
        }
        "endDelegation" => {
            body["root"]["delegations"]
                .as_array_mut()
                .unwrap()
                .remove(0);
        }
        "deleteEmptyTeam" => {
            body["units"].as_array_mut().unwrap().remove(2);
        }
        "setAgentJob" => body["agents"][0]["job"] = edit["job"].clone(),
        _ => unreachable!(),
    }
    body
}

fn vectors() -> Value {
    let base: OrgDefinition = serde_json::from_value(organization()).unwrap();
    let example = |changes: &[Value]| {
        let body = changes.iter().fold(organization(), change);
        let next = serde_json::from_value(body).unwrap();
        json!({"changes":changes, "words":draft_words(&base, &next)})
    };
    let all = edits();
    let cases = all
        .chunks(1)
        .chain([all.as_slice()])
        .map(example)
        .collect::<Vec<_>>();
    json!({"definition":base, "cases":cases})
}

#[test]
fn settings_approval_words_match_the_shared_fixture() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../testdata/settings-approval.vectors.json"
    );
    let text = serde_json::to_string_pretty(&vectors()).unwrap() + "\n";
    if std::env::var_os("AGENCY_WRITE_VECTORS").is_some() {
        std::fs::write(path, &text).unwrap();
    }
    assert_eq!(std::fs::read_to_string(path).unwrap(), text);
}
