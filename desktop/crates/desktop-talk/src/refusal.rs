use desktop_words::Words;

/// What the team's node refused a message for, read from the words the home node repeats (a closed list in
/// `agency-core`'s `conversations::refusal`): anything that is not on the list is the team node's own, with no reason
/// given. A message the node holds as expired has no refusal word and is `Expired`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Refusal {
    /// This device's key is not kept as the team takes it.
    Custody,
    Expired,
    TakesNone,
    OwnerOnly,
    NoAgent,
    /// The team's runtime refused it, for a reason that has no line of its own, or for none.
    Runtime(Option<RuntimeReason>),
    /// The team's node refused it, or said nothing the app knows.
    Node,
}

/// The reasons a runtime gives that have no line of their own: custody, owner and expired are said as the kinds they are.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RuntimeReason {
    Signature,
    Device,
    Definition,
    Malformed,
}

const RUNTIME_PREFIX: &str = "the team's runtime refused the message: ";

/// The refusal a message was held for; `said` is what the node repeated, if it said anything.
pub fn refusal_of(said: Option<&str>) -> Refusal {
    let Some(said) = said else {
        return Refusal::Node;
    };
    match said {
        "the message expired, or its time is too far ahead" => Refusal::Expired,
        "this team takes no messages now" => Refusal::TakesNone,
        "this device cannot write to agents: its key is not kept as this team takes" => {
            Refusal::Custody
        }
        "only the owner of this team writes to its agents" => Refusal::OwnerOnly,
        "no agent of this team takes messages at that target" => Refusal::NoAgent,
        "the team's runtime refused the message" => Refusal::Runtime(None),
        other => other
            .strip_prefix(RUNTIME_PREFIX)
            .map_or(Refusal::Node, runtime_reason),
    }
}

fn runtime_reason(reason: &str) -> Refusal {
    match reason {
        "custody" => Refusal::Custody,
        "owner" => Refusal::OwnerOnly,
        "expired" => Refusal::Expired,
        "signature" => Refusal::Runtime(Some(RuntimeReason::Signature)),
        "device" => Refusal::Runtime(Some(RuntimeReason::Device)),
        "definition" => Refusal::Runtime(Some(RuntimeReason::Definition)),
        "malformed" => Refusal::Runtime(Some(RuntimeReason::Malformed)),
        _ => Refusal::Node,
    }
}

/// The sentence for a refusal, in the glossary's words and never the node's own (without the lead that says it was not
/// delivered).
pub fn refusal_sentence(refusal: Refusal, words: Words) -> String {
    match refusal {
        Refusal::Custody => words.refusal_custody().to_owned(),
        Refusal::Expired => words.refusal_expired().to_owned(),
        Refusal::TakesNone => words.refusal_takes_none().to_owned(),
        Refusal::OwnerOnly => words.refusal_owner_only().to_owned(),
        Refusal::NoAgent => words.refusal_no_agent().to_owned(),
        Refusal::Runtime(None) => words.refusal_runtime().to_owned(),
        Refusal::Runtime(Some(reason)) => words.refusal_runtime_because(match reason {
            RuntimeReason::Signature => words.refusal_signature(),
            RuntimeReason::Device => words.refusal_device(),
            RuntimeReason::Definition => words.refusal_definition(),
            RuntimeReason::Malformed => words.refusal_malformed(),
        }),
        Refusal::Node => words.refusal_node().to_owned(),
    }
}
