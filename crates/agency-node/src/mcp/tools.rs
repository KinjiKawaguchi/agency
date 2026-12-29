//! The tools of `agency mcp`, each said in words an agent reads to know when to use it, and each one call to the
//! node's agent routes. What the node refuses comes back as a tool error with the node's status and reason.
use super::node_calls::{path_segment, Answer, NodeCalls};
use super::page_template::{self, PAGE_TEMPLATE};
use super::request_page::{self, GUIDE, PAGE_GUIDE};
use super::Agent;
use crate::page_check::PageCheck;
use agency_proto::agent_tools::{AgentClose, AgentMoveTicket, AgentReply, AgentTalkReply, Ask};
use agency_proto::explanation::PART_TYPES;
use serde_json::{json, Map, Value};

const ASK_OWNER: &str = "ask_owner";
const MY_REQUESTS: &str = "my_requests";
const REPLY: &str = "reply";
const DIRECTORY: &str = "directory";
const TALK_REPLY: &str = "talk_reply";
/// What an agent is told when its answer was held (agency#1544): why, that the member did not see it, and what to do.
const HELD_ANSWER: &str = "Your answer looked as if it held a secret, so it was held back and not shown to the member. Write it again without the secret, and answer the same message again with talk_reply.";
const CLOSE_REQUEST: &str = "close_request";
const MOVE_TICKET: &str = "move_ticket";
const MESSAGE_AGENT: &str = "message_agent";
const MY_MESSAGES: &str = "my_messages";
const FUNDING_FORECAST: &str = "funding_forecast";
const ORG_PROGRESS: &str = "org_progress";

fn option_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "key": { "type": "string", "description": "A short key, up to 20 characters, such as a or keep" },
            "text": { "type": "string", "description": "The option in one line, up to 300 characters" },
            "isRecommended": { "type": "boolean", "description": "Whether you recommend it" },
            "detail": { "type": "string", "description": "What choosing it changes: cost, people, scope" }
        },
        "required": ["key", "text"]
    })
}

/// One part of an explanation, by its `type`: the closed catalog of "Rich requests" in protocol.md, each member with its limit.
fn part_schema() -> Value {
    json!({
        "type": "object",
        "description": "One part, by its type. Plain text only: no Markdown, no HTML, no link, except the html of a mock.",
        "properties": {
            "type": { "type": "string", "enum": PART_TYPES },
            "title": { "type": "string", "description": "One line, up to 100 characters (not on caution and source; required on mock)" },
            "text": { "type": "string", "description": "text (2000 characters), caution (1000) and source (300, where the figures come from)" },
            "rows": { "description": "delta: up to 12 rows of { label, from, to, effect? } with effect better or worse, from and to as display text such as ±8.0% or $4. table: up to 30 rows of cells (arrays of strings, as many cells as columns, 120 characters each)" },
            "columns": { "type": "array", "items": { "type": "string" }, "description": "table: up to 6 column headers; the first column holds the names of the rows and its header may be empty" },
            "recommended": { "type": "integer", "description": "table: the index of the column of the option you recommend, counting the first column, so at least 1" },
            "items": { "description": "bars: up to 20 of { label, value } with value a non-negative whole number. checklist: up to 30 of { text, done }" },
            "decimals": { "type": "integer", "description": "bars: 0 to 3; a value is value divided by 10 to the power of decimals (7.4 is 74 with decimals 1)" },
            "max": { "type": "integer", "description": "bars: the value that fills a bar, in the same unit; the largest item when left out" },
            "unit": { "type": "string", "description": "bars: up to 12 characters, such as %" },
            "html": { "type": "string", "description": "mock: a whole static HTML page that shows a design, up to 60000 characters, its CSS inline and its images as data: URIs; at most 2 mocks in an explanation, not counted in its 30000. A team's view holds only so many pages: when its open requests have many, the later ones show their fallback. The app draws it in a sandbox with no scripts and no network, and takes out links, forms and meta elements" },
            "fallback": { "type": "string", "description": "mock: what the page shows, in words, up to 1000 characters; it stands for the page where the page is not drawn, and is put in context when you leave context empty" }
        },
        "required": ["type"]
    })
}

fn explanation_schema() -> Value {
    json!({
        "type": "object",
        "description": "What the person needs to decide, drawn by the app (see the rules in the tool's description). Up to 30000 characters in all, the pages of mocks and the page aside.",
        "properties": {
            "summary": { "type": "string", "description": "One sentence that says what is to be decided, up to 300 characters" },
            "background": {
                "type": "object",
                "description": "For a reader who knows nothing of your team",
                "properties": {
                    "about": { "type": "string", "description": "What it is about, up to 1000 characters" },
                    "whyNow": { "type": "string", "description": "Why it is asked now, and by when, up to 1000 characters" },
                    "ifNobodyDecides": { "type": "string", "description": "What happens if nobody decides, and when, up to 1000 characters" },
                    "terms": {
                        "type": "array",
                        "description": "Up to 20 words a stranger would not know",
                        "items": {
                            "type": "object",
                            "properties": {
                                "term": { "type": "string", "description": "Up to 80 characters" },
                                "meaning": { "type": "string", "description": "Up to 300 characters" }
                            },
                            "required": ["term", "meaning"]
                        }
                    }
                },
                "required": ["about", "whyNow", "ifNobodyDecides"]
            },
            "parts": { "type": "array", "items": part_schema(), "description": "Up to 20 parts, drawn in this order" },
            "page": request_page::schema()
        },
        "required": ["summary", "background", "parts"]
    })
}

fn ask_owner() -> Value {
    json!({
        "name": ASK_OWNER,
        "description": "Ask a person of your team a question, or propose choices, and get the answer later with my_requests. Use it whenever you need a decision, an approval, or something only a person knows, instead of asking in chat or waiting: the request reaches the team owner's inbox on the web and on the phone and stays there until it is answered. A request's main body is a page by default: unless it is a plain question that a line of text answers, write it as explanation.page, a whole HTML page that runs its own scripts and can hold interactive views (tabs, toggles, sliders, a working mock of a screen), charts drawn from data written into the page, and libraries from a short list; read page_guide first, for what a page can do and the rules it keeps. By default it goes to the team's owner; to ask someone else, find their name with directory and pass it as to. A question needs only a title and the background in context. A proposal offers 2 to 8 options, one of which may be recommended. Put a longer proposal in document, as Markdown. Returns the request's id. To let the person decide from the request alone, even if they know nothing of your team, add an explanation and follow these seven points. 1. Say what is to be decided in its first sentence (summary). 2. Write the background for a stranger: what it is about, why now, what happens if nobody decides, and the words you use (background). 3. Say what each option does, with numbers, in its detail. 4. Mark at most one option as recommended, and give the reason in its detail. 5. Give figures as figures, with a source: a delta for a change, a table for options side by side, bars for a series, a source part; never bury a figure in a paragraph. 6. Keep the plain text whole: leave context empty and the node writes it from your summary, background, cautions, the fallbacks of your mocks and terms, or begin it with the summary, otherwise the request is refused; the delta, table, bars, checklist and source parts never reach a screen that shows context alone, so put the figures that decide in the summary or in each option's detail. 7. When the person comments or asks, answer in the same request with reply, say what it changes in the decision, and put any correction to your explanation in that reply, in the thread. If you lack the information to decide, ask a question, not a proposal. To show a design, add a mock part: a static HTML page that the app draws inside the request, with a title and a fallback that says in words what it shows; give each option its own mock when the options are designs. To make the request's main body a page of your own (a whole HTML page with its CSS and scripts, drawn in a frame under your name, with a fallback in words that stands for it), put it in explanation.page, and read page_guide before you write it. Everything else in an explanation is plain text that the app draws as yours: no Markdown, no HTML, no link. A member or a word that does not exist is refused, naming it. A team whose harness does not take explanations files the request with the context alone: look at it with my_requests.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "title": { "type": "string", "description": "What you ask, in one line, up to 200 characters" },
                "context": { "type": "string", "description": "What the person needs to know to answer, up to 4000 characters" },
                "kind": { "type": "string", "enum": ["question", "proposal"], "description": "question (the default) or proposal" },
                "options": { "type": "array", "items": option_schema(), "description": "For a proposal: 2 to 8 options" },
                "document": { "type": "string", "description": "A longer proposal, as Markdown, up to 40000 characters" },
                "to": { "type": "string", "description": "Whom to ask, by their name in your team (see directory); the team's owner when left out" },
                "issue": { "type": "string", "description": "The work item it is about, as <repo>#<number>" },
                "blocks": { "type": "array", "items": { "type": "string" }, "description": "Who or what waits for the answer: up to 20 names or work items" },
                "explanation": explanation_schema()
            },
            "required": ["title"]
        }
    })
}

fn my_requests() -> Value {
    json!({
        "name": MY_REQUESTS,
        "description": "Read your own requests, with their threads, and the messages members wrote to you. Use it to see whether the requests you filed with ask_owner were answered: an answer, and any question a person asked back, is in the request's thread. A request no longer listed is closed. If heldUntil lists your request, the person put it off until that time, or without a time for null. The messages are those written to you in a conversation, each with its id and whether you answered it.",
        "inputSchema": { "type": "object", "properties": {} }
    })
}

fn reply() -> Value {
    json!({
        "name": REPLY,
        "description": "Write in the thread of one of your own requests, for example to answer a question the person asked back. The turn goes back to the person the request is addressed to. You can reply only to requests you filed.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "request": { "type": "string", "description": "The request's id, as my_requests gives it" },
                "text": { "type": "string", "description": "Your reply, up to 4000 characters" }
            },
            "required": ["request", "text"]
        }
    })
}

fn directory() -> Value {
    json!({
        "name": DIRECTORY,
        "description": "Who in the org to ask about what: its members, its positions and the outside parties it works with, what to ask each about, and the names they have in the teams of this node. Read it before ask_owner when your question is for someone other than your team's owner, and pass their name in your team as to.",
        "inputSchema": { "type": "object", "properties": {} }
    })
}

fn close_request() -> Value {
    json!({
        "name": CLOSE_REQUEST,
        "description": "Close one of your own requests once you have acted on its answer, with a short note of what you did. Do it as soon as the answer has been used, so that the request leaves my_requests and the team is not reminded of it again. Only an answered request closes: one that still waits for the person's answer is refused.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "request": { "type": "string", "description": "The request's id, as my_requests gives it" },
                "note": { "type": "string", "description": "What you did with the answer, in a line or a few, up to 4000 characters" }
            },
            "required": ["request"]
        }
    })
}

fn move_ticket() -> Value {
    json!({
        "name": MOVE_TICKET,
        "description": "Move a ticket of your team's board to another status, if the owner delegated your team's unit to you, or a unit whose reach holds it: the node refuses any other agent, and a ticket the team's runtime cannot move. Name the ticket by its ref, as the board gives it.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "ticket": { "type": "string", "description": "The ticket's ref, such as app#12" },
                "status": { "type": "string", "enum": ["backlog", "next", "inProgress", "release", "done"] }
            },
            "required": ["ticket", "status"],
            "additionalProperties": false
        }
    })
}

fn talk_reply() -> Value {
    json!({
        "name": TALK_REPLY,
        "description": format!(
            "Answer a message a member wrote to you in a conversation, by the message's id (see the messages in my_requests). Each message takes one answer. An answer that looks as if it holds a secret is held back, is not shown, and is no answer: the result says so, and you write it again without the secret. A message takes at most {} held answers.",
            agency_proto::agent_tools::limits::HELD_ANSWERS
        ),
        "inputSchema": {
            "type": "object",
            "properties": {
                "message": { "type": "string", "description": "The message's id, as my_requests gives it" },
                "text": { "type": "string", "description": "Your answer, up to 4000 characters" }
            },
            "required": ["message", "text"]
        }
    })
}

fn message_agent() -> Value {
    json!({
        "name": MESSAGE_AGENT,
        "description": "Write a short message to an agent of another team of your org, on this machine or another, for example to ask the author of a pull request to fix a finding you reviewed. It reaches that agent's session as a colleague's words, not the owner's, so ask; do not instruct. Do not use it for decisions or for the owner: use ask_owner. Name the team and the agent as they are known there. The result says whether its team's node took it, or whether it is queued and will be told again within the hour. To answer an agent message you got, write back to its sender with this tool and name the message in inReplyTo. An agent of your own team is not written to here, but through your harness.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "team": { "type": "string", "description": "The addressee's team, an id of your org" },
                "to": { "type": "string", "description": "The addressee, as its team knows it" },
                "text": { "type": "string", "description": "Your message, up to 4000 characters, no attachments" },
                "inReplyTo": { "type": "string", "description": "The id of the agent message this answers, if it answers one" }
            },
            "required": ["team", "to", "text"]
        }
    })
}

fn my_messages() -> Value {
    json!({
        "name": MY_MESSAGES,
        "description": "Read the agent messages you wrote in the last hour, each with whether it was taken, is still queued, was refused (and why) or expired; and the ones your node took for you, by sender. Their text is in your session, where your harness put it.",
        "inputSchema": { "type": "object", "properties": {} }
    })
}

fn funding_forecast() -> Value {
    json!({
        "name": FUNDING_FORECAST,
        "description": "Forecast each funding source of this node to its reset, to decide how many members can run: for each source, its 7-day use now, its rate in percent an hour over the last hours, when it resets, when it would reach its threshold at that rate (before or after the reset), the use at the reset, and, for a source whose running sessions are counted, how many such sessions fit until the reset without passing the threshold. A source with no rate yet (the node keeps readings from its first hour of this release) says so. The node counts the members that run now on each source itself, from its teams; a source it cannot count (a team does not answer) has no sessions. Give running, the number of sessions that did the work over the hours the rate covers, only to override a source (scrum member list --json shows which member runs on which source).",
        "inputSchema": {
            "type": "object",
            "properties": {
                "tool": { "type": "string", "enum": ["claude", "codex"], "description": "Only the sources that run this tool" },
                "hours": { "type": "integer", "minimum": 1, "maximum": 168, "description": "How many hours back the rate looks (default 6); more smooths a rough rate" },
                "running": {
                    "type": "object",
                    "description": "Optional: sessions that ran on each source over those hours, by the source's id, such as { \"max-1\": 5 }; it overrides the node's own count of that source",
                    "additionalProperties": { "type": "integer", "minimum": 0 }
                }
            }
        }
    })
}

fn org_progress() -> Value {
    json!({
        "name": ORG_PROGRESS,
        "description": "How the organization is doing over the last days, from every node its teams run on, in one call: the pull requests merged by type, day and team, the issues closed and the owner's requests (closed, and open with the oldest), the releases cut and how far each node's release is behind the default branch, each member's busy, waiting and idle time and cost, the utilization (busy over busy plus idle) and the cost per merged feature and per merged pull request, where each funding source stands, and for each team what the org intends (its plan) beside what was measured: the cost by work type, the measured split in percents, and this week's spend against the weekly budget. A table for a person comes first, then the data. A team or a repository that could not be read is named and the rest is counted: say what is missing, never count it as 0 (a team whose effort or spend is not told has no such numbers). GitHub's numbers are given again for ten minutes.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "days": { "type": "integer", "minimum": 1, "maximum": 90, "description": "How many days back, today included (default 7)" }
            }
        }
    })
}

/// The tools, as `tools/list` gives them. The ones that read the org's numbers (`reads_numbers`) are only for an agent
/// whose server was asked for them: they say what the owner pays and how the work goes, which no other agent needs.
pub fn list(reads_numbers: bool) -> Vec<Value> {
    let mut tools = vec![
        ask_owner(),
        request_page::tool(),
        page_template::tool(),
        my_requests(),
        reply(),
        directory(),
        close_request(),
        move_ticket(),
        talk_reply(),
        message_agent(),
        my_messages(),
    ];
    if reads_numbers {
        tools.push(funding_forecast());
        tools.push(org_progress());
        tools.push(super::org_messages::tool());
    }
    tools
}

/// A tool's result: its text, and whether it is an error.
pub(super) fn said(text: String, is_error: bool) -> Value {
    json!({ "content": [{ "type": "text", "text": text }], "isError": is_error })
}

fn shown(value: &Value) -> String {
    serde_json::to_string_pretty(value).unwrap_or_default()
}

/// The node's answer as the agent reads it: the body when it is a success, the status and the reason when not.
pub(super) fn answered(
    answer: Result<Answer, String>,
    done: impl FnOnce(&Value) -> String,
) -> Value {
    match answer {
        Ok(answer) if (200..300).contains(&answer.status) => said(done(&answer.body), false),
        Ok(answer) => {
            let reason = answer
                .body
                .get("error")
                .and_then(Value::as_str)
                .unwrap_or("no reason given");
            said(format!("Refused ({}): {reason}", answer.status), true)
        }
        Err(reason) => said(reason, true),
    }
}

/// The arguments as `T`, or a tool error that says what is wrong with them.
pub(super) fn arguments<T: serde::de::DeserializeOwned>(
    arguments: Value,
    what: &str,
) -> Result<T, Value> {
    serde_json::from_value(arguments)
        .map_err(|error| said(format!("The arguments are not {what}: {error}"), true))
}

/// Where `agent`'s own tools are: `/api/orgs/<org>/teams/<team>/agents/<name>`.
pub(super) fn agent_base(agent: &Agent) -> String {
    format!(
        "/api/orgs/{}/teams/{}/agents/{}",
        agent.org,
        agent.team,
        path_segment(&agent.name)
    )
}

/// The answer to `tools/call`.
pub async fn call<N: NodeCalls>(
    agent: &Agent,
    node: &N,
    params: &Value,
    reads_numbers: bool,
    pages: &PageCheck,
) -> Value {
    let name = params.get("name").and_then(Value::as_str).unwrap_or("");
    let given = params
        .get("arguments")
        .cloned()
        .unwrap_or_else(|| json!({}));
    let base = agent_base(agent);
    let result = match name {
        ASK_OWNER => ask(node, &base, given, pages).await,
        PAGE_GUIDE => Ok(said(GUIDE.to_owned(), false)),
        PAGE_TEMPLATE => arguments(given, "a page's title and options").map(page_template::answer),
        MY_REQUESTS => Ok(answered(node.get(&format!("{base}/requests")).await, shown)),
        REPLY => reply_in_thread(node, &base, given).await,
        DIRECTORY => Ok(answered(
            node.get(&format!("{base}/directory")).await,
            shown,
        )),
        TALK_REPLY => answer_message(node, &base, given).await,
        CLOSE_REQUEST => close(node, &base, given).await,
        MOVE_TICKET => move_to(node, &base, given).await,
        MESSAGE_AGENT => write_to_agent(node, &base, given).await,
        MY_MESSAGES => Ok(answered(
            node.get(&format!("{base}/agent-messages")).await,
            shown,
        )),
        FUNDING_FORECAST if reads_numbers => forecast(node, given).await,
        ORG_PROGRESS if reads_numbers => progress(node, &agent.org, given).await,
        super::org_messages::ORG_AGENT_MESSAGES if reads_numbers => {
            super::org_messages::read(agent, node, given).await
        }
        _ => Err(said(format!("There is no tool {name}."), true)),
    };
    result.unwrap_or_else(|refused| refused)
}

async fn ask<N: NodeCalls>(
    node: &N,
    base: &str,
    given: Value,
    pages: &PageCheck,
) -> Result<Value, Value> {
    let mut given: Map<String, Value> = arguments(given, "a request")?;
    request_page::check(&given, pages).await?;
    given
        .entry("kind")
        .or_insert_with(|| Value::from("question"));
    let ask: Ask = arguments(Value::Object(given), "a request")?;
    if let Some(refusal) = request_page::refusal(&ask) {
        return Err(said(refusal, true));
    }
    let note = request_page::filed_note(&ask);
    let body = serde_json::to_value(&ask).unwrap_or_default();
    let answer = node.post(&format!("{base}/ask"), body).await;
    Ok(answered(answer, |body| {
        let id = body.get("id").and_then(Value::as_str).unwrap_or("?");
        let filed = format!("Filed request {id}. Its answer will be in its thread in my_requests.");
        note.map_or_else(|| filed.clone(), |note| format!("{filed} {note}"))
    }))
}

async fn close<N: NodeCalls>(node: &N, base: &str, given: Value) -> Result<Value, Value> {
    let close: AgentClose = arguments(given, "a closing")?;
    let body = serde_json::to_value(&close).unwrap_or_default();
    let answer = node.post(&format!("{base}/close"), body).await;
    Ok(answered(answer, |_| {
        format!("Closed request {}.", close.request)
    }))
}

async fn move_to<N: NodeCalls>(node: &N, base: &str, given: Value) -> Result<Value, Value> {
    let moved: AgentMoveTicket = arguments(given, "a ticket and a status")?;
    let body = serde_json::to_value(&moved).unwrap_or_default();
    let answer = node.post(&format!("{base}/move-ticket"), body).await;
    Ok(answered(answer, |_| {
        format!("Asked the team's runtime to move ticket {}.", moved.ticket)
    }))
}

async fn reply_in_thread<N: NodeCalls>(node: &N, base: &str, given: Value) -> Result<Value, Value> {
    let reply: AgentReply = arguments(given, "a reply")?;
    let body = serde_json::to_value(&reply).unwrap_or_default();
    let answer = node.post(&format!("{base}/reply"), body).await;
    Ok(answered(answer, |_| {
        format!("Replied in the thread of request {}.", reply.request)
    }))
}

async fn answer_message<N: NodeCalls>(node: &N, base: &str, given: Value) -> Result<Value, Value> {
    let mut given: Map<String, Value> = arguments(given, "an answer")?;
    if let Some(message) = given.remove("message") {
        given.insert("inReplyTo".into(), message);
    }
    let answer: AgentTalkReply = arguments(Value::Object(given), "an answer")?;
    let body = serde_json::to_value(&answer).unwrap_or_default();
    let sent = node.post(&format!("{base}/talk-reply"), body).await;
    Ok(answered(sent, |body| {
        if body.get("held").and_then(Value::as_bool) == Some(true) {
            HELD_ANSWER.to_owned()
        } else {
            "Answered.".to_owned()
        }
    }))
}

/// The query a forecast is asked with: the tool, the hours, and each source's count, each value written as a query's.
fn forecast_query(given: &Map<String, Value>) -> Result<String, Value> {
    let mut query = vec![];
    for (name, value) in given {
        match name.as_str() {
            "tool" | "hours" => {
                let text = match value {
                    Value::String(text) => text.clone(),
                    Value::Number(number) => number.to_string(),
                    _ => return Err(said(format!("{name} is not a word or a number."), true)),
                };
                query.push(format!("{name}={}", path_segment(&text)));
            }
            "running" => {
                let counts = value.as_object().ok_or_else(|| {
                    said("running is an object of counts by source.".into(), true)
                })?;
                for (source, count) in counts {
                    let count = count.as_u64().ok_or_else(|| {
                        said(format!("The count of {source} is not a number."), true)
                    })?;
                    query.push(format!(
                        "running={}",
                        path_segment(&format!("{source}={count}"))
                    ));
                }
            }
            _ => return Err(said(format!("There is no argument {name} here."), true)),
        }
    }
    Ok(query.join("&"))
}

async fn forecast<N: NodeCalls>(node: &N, given: Value) -> Result<Value, Value> {
    let given: Map<String, Value> = arguments(given, "a forecast's")?;
    let query = forecast_query(&given)?;
    let answer = node.get(&format!("/api/funding/forecast?{query}")).await;
    Ok(answered(answer, |body| {
        let said_in_a_line: Vec<&str> = body
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|one| one.get("summary").and_then(Value::as_str))
            .filter(|line| !line.is_empty())
            .collect();
        format!("{}\n\n{}", said_in_a_line.join("\n"), shown(body))
    }))
}

/// The progress of the agent's org: a table for a person, then the data. A node that answers something that is not a
/// progress (an older one) gives the data as it came.
async fn progress<N: NodeCalls>(
    node: &N,
    org: &agency_proto::Id,
    given: Value,
) -> Result<Value, Value> {
    let given: Map<String, Value> = arguments(given, "a progress's")?;
    let mut query = String::new();
    for (name, value) in &given {
        match (name.as_str(), value.as_u64()) {
            ("days", Some(days)) => query = format!("?days={days}"),
            ("days", None) => return Err(said("days is a whole number.".into(), true)),
            _ => return Err(said(format!("There is no argument {name} here."), true)),
        }
    }
    let answer = node.get(&format!("/api/orgs/{org}/progress{query}")).await;
    Ok(answered(answer, |body| {
        let table = serde_json::from_value::<agency_proto::progress::OrgProgress>(body.clone())
            .map(|progress| crate::progress_table::render(&progress))
            .unwrap_or_default();
        format!("{table}\n{}", shown(body))
    }))
}

async fn write_to_agent<N: NodeCalls>(node: &N, base: &str, given: Value) -> Result<Value, Value> {
    let to_send: agency_core::agent_tools::ToSend = arguments(given, "an agent message")?;
    let body = serde_json::to_value(&to_send).unwrap_or_default();
    let sent = node.post(&format!("{base}/agent-messages"), body).await;
    Ok(answered(sent, |body| {
        let id = body.get("id").and_then(Value::as_str).unwrap_or("?");
        match body.get("state").and_then(Value::as_str) {
            Some("taken") => format!(
                "Agent message {id} was taken by the node of team {}; {} will read it in their session.",
                to_send.team, to_send.to
            ),
            _ => format!(
                "Agent message {id} is queued: the node of team {} cannot take it now, and it is told again within its hour. See my_messages.",
                to_send.team
            ),
        }
    }))
}
