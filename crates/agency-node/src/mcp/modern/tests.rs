use super::*;
use crate::mcp::request_page::GUIDE;
use crate::mcp::tests::{server, text_of, Fake};
use sha2::{Digest, Sha256};

/// A modern request's `_meta`, with the skills extension when `takes_skills`.
fn meta(takes_skills: bool) -> Value {
    let extensions = if takes_skills {
        json!({ SKILLS: {} })
    } else {
        json!({})
    };
    json!({
        VERSION_KEY: "2026-07-28",
        "io.modelcontextprotocol/clientInfo": { "name": "test", "version": "1" },
        CAPABILITIES_KEY: { "extensions": extensions }
    })
}

fn request(method: &str, takes_skills: bool, mut params: Value) -> Value {
    params["_meta"] = meta(takes_skills);
    json!({ "jsonrpc": "2.0", "id": 7, "method": method, "params": params })
}

async fn answer(method: &str, takes_skills: bool, params: Value) -> Value {
    let server = server("backend", Fake::answering(200, json!({ "id": "r-1" })));
    server
        .handle(request(method, takes_skills, params))
        .await
        .unwrap()
}

#[tokio::test]
async fn discover_names_the_modern_version_the_skills_extension_and_the_page_by_default() {
    let answer = answer("server/discover", false, json!({})).await;
    let result = &answer["result"];
    assert_eq!(result["supportedVersions"], json!(["2026-07-28"]));
    assert_eq!(result["capabilities"]["extensions"][SKILLS], json!({}));
    assert_eq!(result["capabilities"]["resources"], json!({}));
    assert_eq!(result["resultType"], "complete");
    assert!(result["ttlMs"].is_u64() && result["cacheScope"] == "private");
    let instructions = result["instructions"].as_str().unwrap();
    assert!(
        instructions.contains("a page by default") && instructions.contains("request-page skill"),
        "{instructions}"
    );
}

#[tokio::test]
async fn a_request_without_the_modern_meta_is_answered_as_before() {
    let server = server("backend", Fake::answering(200, json!({})));
    let list = server
        .handle(json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }))
        .await
        .unwrap();
    assert!(list["result"].get("resultType").is_none());
    let discover = server
        .handle(json!({ "jsonrpc": "2.0", "id": 2, "method": "server/discover" }))
        .await
        .unwrap();
    assert_eq!(discover["error"]["code"], -32601);
    let skills = server
        .handle(json!({ "jsonrpc": "2.0", "id": 3, "method": "skills/list" }))
        .await
        .unwrap();
    assert_eq!(
        skills["error"]["code"], -32601,
        "a client of the handshake era is never offered the skill"
    );
}

#[tokio::test]
async fn another_version_or_no_capabilities_is_refused_naming_what_is_spoken() {
    let server = server("backend", Fake::answering(200, json!({})));
    let mut asked = request("tools/list", false, json!({}));
    asked["params"]["_meta"][VERSION_KEY] = json!("2025-06-18");
    let refused = server.handle(asked).await.unwrap();
    assert_eq!(refused["error"]["code"], -32022);
    assert_eq!(
        refused["error"]["data"],
        json!({ "supported": ["2026-07-28"], "requested": "2025-06-18" })
    );
    let mut bare = request("tools/list", false, json!({}));
    bare["params"]["_meta"]
        .as_object_mut()
        .unwrap()
        .remove(CAPABILITIES_KEY);
    assert_eq!(server.handle(bare).await.unwrap()["error"]["code"], -32602);
}

#[tokio::test]
async fn the_skill_is_offered_only_to_a_request_whose_client_says_it_takes_the_extension() {
    for method in ["skills/list", "skills/get"] {
        let refused = answer(
            method,
            false,
            json!({ "uri": "skill://request-page/SKILL.md" }),
        )
        .await;
        assert_eq!(refused["error"]["code"], -32021, "{method}");
        assert_eq!(
            refused["error"]["data"]["requiredCapabilities"]["extensions"][SKILLS],
            json!({})
        );
    }
    let listed = answer("resources/list", false, json!({})).await;
    assert_eq!(listed["result"]["resources"], json!([]));
    let listed = answer("resources/list", true, json!({})).await;
    assert_eq!(listed["result"]["resources"].as_array().unwrap().len(), 3);
}

#[tokio::test]
async fn a_file_of_the_skill_is_read_by_a_request_that_does_not_name_the_extension() {
    for file in skill::files() {
        let uri = format!("skill://request-page/{}", file.path);
        let read = answer("resources/read", false, json!({ "uri": uri })).await;
        assert_eq!(read["result"]["contents"][0]["text"], file.text, "{read}");
    }
    let unknown = answer(
        "resources/read",
        false,
        json!({ "uri": "skill://request-page/other.md" }),
    )
    .await;
    assert_eq!(unknown["error"]["code"], -32602);
}

#[tokio::test]
async fn the_skill_lists_every_file_with_the_digest_and_size_of_what_is_read() {
    let listed = answer("skills/list", true, json!({})).await;
    let skills = listed["result"]["skills"].as_array().unwrap();
    assert_eq!(skills.len(), 1);
    let entry = &skills[0];
    assert_eq!(entry["uri"], "skill://request-page/SKILL.md");
    assert_eq!(entry["frontmatter"]["name"], "request-page");
    let got = answer(
        "skills/get",
        true,
        json!({ "uri": "skill://request-page/SKILL.md" }),
    )
    .await;
    assert_eq!(&got["result"]["skill"], entry);
    for resource in entry["resources"].as_array().unwrap() {
        let uri = resource["uri"].as_str().unwrap();
        let read = answer("resources/read", true, json!({ "uri": uri })).await;
        let text = read["result"]["contents"][0]["text"].as_str().unwrap();
        let digest: String = Sha256::digest(text.as_bytes())
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        assert_eq!(resource["digest"], format!("sha256:{digest}"), "{uri}");
        assert_eq!(resource["size"], text.len(), "{uri}");
    }
    let unknown = answer(
        "skills/get",
        true,
        json!({ "uri": "skill://other/SKILL.md" }),
    )
    .await;
    assert_eq!(unknown["error"]["code"], -32602);
    let unknown = answer(
        "resources/read",
        true,
        json!({ "uri": "skill://request-page/other.md" }),
    )
    .await;
    assert_eq!(unknown["error"]["code"], -32602);
}

#[tokio::test]
async fn the_skill_md_holds_its_frontmatter_the_guide_and_both_examples() {
    let read = answer(
        "resources/read",
        true,
        json!({ "uri": "skill://request-page/SKILL.md" }),
    )
    .await;
    let text = read["result"]["contents"][0]["text"].as_str().unwrap();
    let description = skill::entry()["frontmatter"]["description"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(text.starts_with(&format!(
        "---\nname: request-page\ndescription: \"{description}\"\n---\n"
    )));
    assert!(
        !description.contains(['"', '\\']),
        "the description stays a plain YAML double-quoted string"
    );
    assert!(
        text.ends_with(GUIDE),
        "the skill's rules are page_guide's, from one source"
    );
    for example in [
        "examples/compare-options.html",
        "examples/screen-mock.html",
        "page_template",
    ] {
        assert!(text.contains(example), "{example}");
    }
}

#[tokio::test]
async fn the_tools_are_listed_and_called_in_the_modern_era_with_a_complete_result() {
    let listed = answer("tools/list", false, json!({})).await;
    let names: Vec<&str> = listed["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| tool["name"].as_str().unwrap())
        .collect();
    assert!(names.contains(&"page_template") && names.contains(&"page_guide"));
    let called = answer(
        "tools/call",
        false,
        json!({ "name": "page_guide", "arguments": {} }),
    )
    .await;
    assert_eq!(called["result"]["resultType"], "complete");
    assert_eq!(text_of(&called).0, GUIDE);
}

fn proposal(page: Option<Value>) -> Value {
    let mut explanation = json!({
        "summary": "Where should the builds run?",
        "background": { "about": "a", "whyNow": "b", "ifNobodyDecides": "c" },
        "parts": []
    });
    if let Some(page) = page {
        explanation["page"] = page;
    }
    json!({
        "title": "Where should the builds run?",
        "kind": "proposal",
        "options": [{ "key": "keep", "text": "Keep" }, { "key": "move", "text": "Move" }],
        "explanation": explanation
    })
}

#[tokio::test]
async fn a_page_that_breaks_a_rule_is_not_sent_and_the_answer_names_each_problem() {
    let server = server("backend", Fake::answering(200, json!({ "id": "r-1" })));
    let html = "<section id=\"option-keep\"><h2>keep</h2>\n<a href=\"https://example.com\">more</a></section>\n<p style=\"color: #333\">x</p><button>Approve</button>";
    let page = json!({ "html": html, "fallback": "Keep or move." });
    let asked = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "ask_owner", "arguments": proposal(Some(page)) } });
    let (text, is_error) = text_of(&server.handle(asked).await.unwrap());
    assert!(is_error);
    assert!(
        server.node.calls().is_empty(),
        "a refused page is never sent"
    );
    assert!(
        text.starts_with("The request was not sent: its page has 4 problems."),
        "{text}"
    );
    for named in [
        "line 2 (in #option-keep): <a> is taken out",
        "#333",
        "\"Approve\"",
        "'move' has no place",
        "id=\"option-move\"",
    ] {
        assert!(text.contains(named), "{named} is not in {text}");
    }
}

#[tokio::test]
async fn the_template_filled_in_is_sent() {
    let server = server("backend", Fake::answering(200, json!({ "id": "r-1" })));
    let template = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "page_template", "arguments": {
        "title": "Where should the builds run?", "options": [{ "key": "keep", "text": "Keep" }, { "key": "move", "text": "Move" }], "recommend": "move"
    } } });
    let answer = server.handle(template).await.unwrap();
    let contents = answer["result"]["content"].as_array().unwrap().clone();
    assert_eq!(contents.len(), 3);
    let page = json!({ "html": contents[1]["text"], "fallback": contents[2]["text"] });
    let asked = json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": { "name": "ask_owner", "arguments": proposal(Some(page)) } });
    let (text, is_error) = text_of(&server.handle(asked).await.unwrap());
    assert!(!is_error, "{text}");
    assert_eq!(
        text,
        "Filed request r-1. Its answer will be in its thread in my_requests."
    );
}

#[tokio::test]
async fn a_proposal_without_a_page_is_filed_and_its_answer_points_to_the_skill() {
    let server = server("backend", Fake::answering(200, json!({ "id": "r-1" })));
    let asked = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "ask_owner", "arguments": proposal(None) } });
    let (text, is_error) = text_of(&server.handle(asked).await.unwrap());
    assert!(!is_error);
    assert_eq!(server.node.calls().len(), 1);
    assert!(
        text.starts_with("Filed request r-1.")
            && text.contains("a page by default")
            && text.contains("request-page skill"),
        "{text}"
    );
    let question = json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": { "name": "ask_owner", "arguments": { "title": "Which day?" } } });
    let (text, _) = text_of(&server.handle(question).await.unwrap());
    assert!(
        !text.contains("page by default"),
        "a plain question goes without a page"
    );
}

/// A holder of the unit `dev` that marks every change as version 3 and counts the changes and the figures it was given.
#[derive(Default)]
struct Holder {
    applied: std::sync::Mutex<usize>,
    figures: std::sync::Mutex<usize>,
}

#[async_trait::async_trait]
impl crate::mcp::org_changes::UnitHolder for Holder {
    fn unit(&self) -> String {
        "dev".into()
    }

    fn described(&self, _: &agency_core::reorganize::Reorganization) -> Vec<String> {
        vec!["add agent worker".into()]
    }

    async fn apply(
        &self,
        _: agency_core::reorganize::Reorganization,
        _: Option<String>,
    ) -> Result<crate::mcp::org_changes::Applied, String> {
        *self.applied.lock().unwrap() += 1;
        Ok(crate::mcp::org_changes::Applied::Marked { version: 3 })
    }

    async fn set_figures(
        &self,
        _: agency_core::agent_unit_changes::UnitFigures,
        _: Option<String>,
    ) -> Result<crate::mcp::org_changes::Applied, String> {
        *self.figures.lock().unwrap() += 1;
        Ok(crate::mcp::org_changes::Applied::Marked { version: 3 })
    }
}

#[tokio::test]
async fn a_server_that_holds_a_unit_lists_and_calls_change_org_in_the_modern_era() {
    let holder = std::sync::Arc::new(Holder::default());
    let server = server("backend", Fake::answering(200, json!({}))).holding_unit(holder.clone());
    let listed = server
        .handle(request("tools/list", false, json!({})))
        .await
        .unwrap();
    let names: Vec<&str> = listed["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| tool["name"].as_str().unwrap())
        .collect();
    assert!(names.contains(&"change_org"), "{names:?}");
    let hire = json!({ "agents": [{ "id": "worker", "label": "Worker", "unit": "dev" }] });
    let called = server
        .handle(request(
            "tools/call",
            false,
            json!({ "name": "change_org", "arguments": hire }),
        ))
        .await
        .unwrap();
    assert_eq!(called["result"]["resultType"], "complete");
    assert!(text_of(&called).0.contains("version 3"), "{called}");
    assert_eq!(
        *holder.applied.lock().unwrap(),
        1,
        "the change reached the holder"
    );
}

#[tokio::test]
async fn a_server_that_holds_a_unit_lists_and_calls_set_budgets_and_targets_in_the_modern_era() {
    let holder = std::sync::Arc::new(Holder::default());
    let server = server("backend", Fake::answering(200, json!({}))).holding_unit(holder.clone());
    let listed = server
        .handle(request("tools/list", false, json!({})))
        .await
        .unwrap();
    let names: Vec<&str> = listed["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| tool["name"].as_str().unwrap())
        .collect();
    assert!(names.contains(&"set_budgets_and_targets"), "{names:?}");
    let budget = json!({ "budgets": [{ "unit": "web", "weeklyBudgetUsd": 300 }] });
    let called = server
        .handle(request(
            "tools/call",
            false,
            json!({ "name": "set_budgets_and_targets", "arguments": budget }),
        ))
        .await
        .unwrap();
    assert!(text_of(&called).0.contains("version 3"), "{called}");
    assert_eq!(
        *holder.figures.lock().unwrap(),
        1,
        "the figures reached the holder"
    );
    assert_eq!(*holder.applied.lock().unwrap(), 0, "and no change of shape");
}
