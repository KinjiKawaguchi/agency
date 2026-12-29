//! The modern era of MCP (revision 2026-07-28, agency#4589): no handshake; each request names its protocol version
//! and the client's capabilities in `params._meta`, and the server answers each on its own. `agency mcp` serves both
//! eras on one stdio: a request with the modern `_meta` is answered here, an `initialize` and what follows it as before.
//! Only the modern era carries extensions, and the one the server offers is the skills extension, with the
//! `request-page` skill, offered only to a request whose client says it takes it; its files are read as any resource.
use super::{error, skill, NodeCalls, Server, INSTRUCTIONS, METHOD_NOT_FOUND};
use serde_json::{json, Map, Value};

/// The modern revisions this server speaks.
pub const VERSIONS: [&str; 1] = ["2026-07-28"];

const VERSION_KEY: &str = "io.modelcontextprotocol/protocolVersion";
const CAPABILITIES_KEY: &str = "io.modelcontextprotocol/clientCapabilities";
const SERVER_INFO_KEY: &str = "io.modelcontextprotocol/serverInfo";
/// The skills extension's identifier.
pub(super) const SKILLS: &str = "io.modelcontextprotocol/skills";

/// A JSON-RPC error code: a parameter is missing or names nothing the server has.
const INVALID_PARAMS: i64 = -32602;
/// The request needs a capability its client did not declare.
const MISSING_REQUIRED_CLIENT_CAPABILITY: i64 = -32021;
/// The request names a protocol version the server does not speak.
const UNSUPPORTED_PROTOCOL_VERSION: i64 = -32022;
/// How long a client may keep a list or a skill's file: they change only with a new release of `agency`.
const TTL_MS: u64 = 300_000;

/// How one request is to be answered.
#[derive(Debug, PartialEq)]
pub(super) enum Era {
    /// No modern `_meta`: the handshake era.
    Legacy,
    /// A modern request, and whether its client says it takes the skills extension.
    Modern { takes_skills: bool },
    /// A modern request the server cannot answer: the error, as `code`, `message` and `data`.
    Refused(i64, String, Value),
}

/// The era of a request with `params`.
pub(super) fn era_of(params: &Value) -> Era {
    let Some(meta) = params.get("_meta").and_then(Value::as_object) else {
        return Era::Legacy;
    };
    let Some(version) = meta.get(VERSION_KEY) else {
        return Era::Legacy;
    };
    let version = version.as_str().unwrap_or_default();
    if !VERSIONS.contains(&version) {
        let data = json!({ "supported": VERSIONS, "requested": version });
        return Era::Refused(
            UNSUPPORTED_PROTOCOL_VERSION,
            "Unsupported protocol version".into(),
            data,
        );
    }
    let Some(capabilities) = meta.get(CAPABILITIES_KEY).and_then(Value::as_object) else {
        return Era::Refused(
            INVALID_PARAMS,
            format!("the request's _meta has no {CAPABILITIES_KEY}"),
            Value::Null,
        );
    };
    let takes_skills = capabilities
        .get("extensions")
        .and_then(Value::as_object)
        .is_some_and(|extensions| extensions.contains_key(SKILLS));
    Era::Modern { takes_skills }
}

/// A modern error, with its `data` when it has one.
pub(super) fn refused(id: Value, code: i64, message: &str, data: Value) -> Value {
    let mut answer = error(id, code, message);
    if !data.is_null() {
        answer["error"]["data"] = data;
    }
    answer
}

/// A complete modern result: `resultType`, the server's name, and, for one a client may keep, how long and for whom.
fn complete(id: Value, result: Value, is_cacheable: bool) -> Value {
    let mut result: Map<String, Value> = match result {
        Value::Object(fields) => fields,
        _ => Map::new(),
    };
    result.insert("resultType".into(), json!("complete"));
    result.insert("_meta".into(), json!({ SERVER_INFO_KEY: server_info() }));
    if is_cacheable {
        result.insert("ttlMs".into(), json!(TTL_MS));
        result.insert("cacheScope".into(), json!("private"));
    }
    json!({ "jsonrpc": "2.0", "id": id, "result": Value::Object(result) })
}

pub(super) fn server_info() -> Value {
    json!({ "name": "agency", "version": env!("CARGO_PKG_VERSION") })
}

/// The answer to `server/discover`. It names the skills extension whatever the request says, since a client may say it
/// takes an extension only on the requests that use it; those requests are where the server holds to what it says.
fn discovered() -> Value {
    json!({
        "supportedVersions": VERSIONS,
        "capabilities": { "tools": {}, "resources": {}, "extensions": { SKILLS: {} } },
        "serverInfo": server_info(),
        "instructions": INSTRUCTIONS,
    })
}

impl<N: NodeCalls> Server<N> {
    /// The answer to a modern request.
    pub(super) async fn modern(
        &self,
        id: Value,
        method: &str,
        params: &Value,
        takes_skills: bool,
    ) -> Value {
        let uri = params
            .get("uri")
            .and_then(Value::as_str)
            .unwrap_or_default();
        match method {
            "server/discover" => complete(id, discovered(), true),
            "ping" => complete(id, json!({}), false),
            "tools/list" => complete(id, json!({ "tools": self.tools() }), true),
            "tools/call" => complete(id, self.call(params).await, false),
            "resources/list" => {
                let resources = if takes_skills {
                    skill::resources()
                } else {
                    vec![]
                };
                complete(id, json!({ "resources": resources }), true)
            }
            "resources/templates/list" => complete(id, json!({ "resourceTemplates": [] }), true),
            "skills/list" | "skills/get" if !takes_skills => refused(
                id,
                MISSING_REQUIRED_CLIENT_CAPABILITY,
                "this request needs the skills extension, which the client did not declare",
                json!({ "requiredCapabilities": { "extensions": { SKILLS: {} } } }),
            ),
            "skills/list" => complete(id, json!({ "skills": [skill::entry()] }), true),
            "skills/get" if uri == skill::uri() => {
                complete(id, json!({ "skill": skill::entry() }), true)
            }
            "skills/get" => refused(id, INVALID_PARAMS, "no such skill", Value::Null),
            // Reading asks for no extension: the files are plain resources, and a client may say it takes the skills
            // extension only on the skills' own methods (Claude Code 2.1.358 lists the skill, then reads without it).
            "resources/read" => match skill::read(uri) {
                Some(contents) => complete(id, json!({ "contents": contents }), true),
                None => refused(id, INVALID_PARAMS, "no such resource", Value::Null),
            },
            _ => error(id, METHOD_NOT_FOUND, "no such method"),
        }
    }
}

#[cfg(test)]
mod tests;
