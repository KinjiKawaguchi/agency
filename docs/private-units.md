# Private units: the design

**Not built yet.** This is the rule and the protocol design for a unit that is not shown to the whole org (agency#1479). [protocol.md](protocol.md) describes what a node does today, and each part below moves there in the pull request that builds it.

Today every member of an org reads every unit and every team of it. The owner decided that a unit can be hidden with its name and its structure, not only the contents of its team, and that whoever may not read a private unit is not told that it is there: they are answered as if it did not exist.

## The rule

**Who sets it.** Only a version the root key signs makes a unit private, changes whom it is shown to, or makes it public again. No key the root delegated a unit to may do so: what was shown to someone cannot be taken back afterwards, so a take-back would not undo it.

**What it says.** A private unit names whom it is shown to: units, members, or both. Its **readers** are:

- the members who sit in the unit or in a unit below it;
- the members who sit in a unit it names, or below one;
- the members it names;
- the root's person, always, so that no unit is hidden from the owner of the org.

A unit that says nothing is public, as every unit is today. The list says who may see, never who may not: a division added to the org later does not see the unit until the root says so.

A head gets nothing from being a head, since a head holds no authority: the head of the unit above reads a private unit only when the rule above makes them a reader. `agency` names such a head in the prompt before the root signs, so that the omission is a choice.

**How it is inherited.** Everything below a private unit is private with it. A unit below may be private in its own right, and a member reads it only when they are a reader of it **and** of every private unit above it. So a unit below can narrow and never widen, by how it is worked out and not by a check someone could forget.

**What a member who is not a reader sees.** Nothing. No screen draws a line, a count or a note for it, and every answer about it, or about anything in it, is the one for a unit that does not exist (404, never 403).

The owner also decided that the definition a member's node keeps carries no trace of a private unit they may not read. So a private unit leaves no trace in a screen, in an answer of the API, or in a definition.

The table says what a member is told.

| Of a private unit | A reader | Another member |
|---|---|---|
| That a private unit is there, and under which public unit | yes | no |
| That something in it changed, and in which version | yes | no |
| Name, id, head, units below, agents, seats, targets, budget, plan, settings | yes | no |
| Which members sit in it | yes | no |
| Whom it is shown to | yes | no |
| Its team: that there is one, its node, view, activity, evaluation, effort, tickets, usage | yes, as their role allows | no |

**A member stays a member in plain sight.** Every node checks a member's signatures against `people[]`, so a member's id, label, role and keys stay in the part every node holds. What is hidden is where they sit: for another member they are a person with no unit. A person whose membership itself is a secret needs an org of its own.

## The protocol

**Waits for a redesign. Nothing is built from this chapter, the rollout or the work below until then.** It keeps a stub for each private unit in the one signed definition, which the rule above does not allow. The redesign, around a definition for each set of readers, has to say how versions chain, how many signatures a change takes, what a delegated key may sign, and how a node checks and hands on versions when the nodes around it hold other definitions than its own.

### What was considered

| | Split, with a commitment (chosen) | Encrypted in the definition | A definition for each reader |
|---|---|---|---|
| What a node that may not read receives | 32 bytes that say nothing | The whole text, encrypted, for ever | Another document |
| A reader's key leaks later | Shows what that reader's node was sent | Opens every version it was a reader of, from any node's copy | As the split |
| A reader leaves | They are not sent the next part | A new key for all who stay | They are not sent the next one |
| Keys | None new | An encryption key for each account, and its rotation | None new |
| One chain, the same on every node | Yes | Yes | No: `prev` differs for each reader, so a fork can no longer be told from a private unit |

### In the signed definition: a stub

The top unit of each private subtree leaves `units[]`, with everything in and below it, and a **stub** stands for it:

```json
{ "privateUnits": [{ "ref": "5f0c1d9ab27e4c3f8a6b0d1e2f334455", "parent": "dev",
                     "part": "<hex SHA-256 of the part's signed text>" }] }
```

- `ref` is 16 random bytes as hex. It is never made from the unit's id or label, and it stays the same while the unit is private.
- `parent` is a public unit, or is left out at the top.
- `privateUnits` is only in a definition written in units and is left out when empty, so every version signed before keeps its bytes and its signature. **No signed version is rewritten and the chain goes on**: `prev`, the root's signature and the sequencer's mark cover the stub like any other field.

### Beside it: the part

The **part** (kind `org-part`) is what the stub stands for. It is not signed on its own: the root's signature covers its digest.

```json
{ "org": "acme", "ref": "5f0c1d9ab27e4c3f8a6b0d1e2f334455", "salt": "<32 random bytes, base64>",
  "units": [{ "id": "deal", "label": "Deal", "team": { "node": "https://host.example" } }],
  "agents": [], "seats": [], "privateUnits": [],
  "places": [{ "person": "bob", "unit": "deal" }],
  "shownTo": { "units": ["finance"], "people": ["carol"] },
  "readers": ["bob", "carol", "owner"],
  "heldBy": ["host"] }
```

- **The digest** is SHA-256 of `agency/v1/org-part\n` and the part's canonical JSON. `org` and `ref` are inside, so a part never stands for another stub.
- **The salt** is new whenever anything in the part changes. Without it, a node could guess a short part ("is there a unit `layoffs`?") and compare digests.
- **`units`, `agents` and `seats`** are written as in the definition. The one unit with no `parent` here is the top.
- **`places`** holds what `people[]` would say of where a member sits: `unit`, and the `askAbout` and `formerly` of a seat they took. The public entry leaves these out, and looks like that of any member with no unit.
- **`readers`** is the result of the rule, as member ids, sorted. The root's node works it out from the whole definition when it signs. Any node that holds the part then decides a read by looking the account up, and needs no other private unit to do so. A reader is a listed member who is still in `people[]`.
- **`heldBy`** is the accounts of the nodes that run a team of the part. They receive it to serve the team. That alone lets them read nothing else: an account that only hosts teams still reads nothing a team holds.
- **A private unit inside a private unit** is a stub in the part's own `privateUnits`, with a part of its own. Its readers are a subset of the outer part's.

### What a valid version is

The root's node checks the whole: the definition with every part put back must be valid by today's rules (one namespace of ids, depth, limits, references), and also:

- nothing public names an id that is only in a part (a head, a relay, `shownTo`, a delegation, `retiredAgents`), and no part names an id that is only in another, except a part that contains it;
- `shownTo.units` names units that are public or in the same part;
- everyone a private team needs is a reader: its owner, its participants who are members, and the members who answer for its seats;
- `readers` is exactly what the rule gives.

A node that holds some of the parts checks what it holds: each digest, the shape, and the references it can see. A node with none checks the public body and the stubs. It cannot check the rest and does not need to: the root's signature stands for it, as it does for every other statement of the org.

A refusal that says an id is taken tells the one who asked that the id exists. Only the owner and the holders of delegations write versions, so only they ever see one.

### Delegations

- **A private unit is out of reach of every delegated key.** A version signed by a unit's key, a person's or an agent's, leaves `privateUnits` as it was, `parent` included. Every node can check that without the parts. A delegation of the whole subtree does not cover a private unit in it, and the ceiling of its budgets counts the public units only.
- **No delegation names a private unit or an agent in one.** `root.delegations` is public, so it would name what is hidden. The root takes such a delegation back before it makes the unit private.
- **A change that would alter who reads is not the key's.** A member moved into or out of a unit that a `shownTo` names gains or loses a reading, and so does everyone in such a unit when it is moved or removed. The root's node holds the parts, so it sees this. It holds an agent's version for the owner as arming (see "An agent-held delegation" in protocol.md), and the version the owner then signs carries the new parts. It refuses a person's unit key, which has nothing held. Other nodes cannot see it and rely on the mark, which the root's node withholds. A member removed from the org needs no new part, since a reader must still be in `people[]`.
- **A public unit that holds a stub** is not removed by such a key: the stub's `parent` would name nothing, which every node sees.

So the owner signs each change inside a private unit. Handing one to an agent needs a delegation that is itself in the part, and is left for later.

### How a part travels

- **Push.** The root's node sends a version, as today, to the nodes of the org's teams. To the node of a team in a part it sends that part beside the version.
- **Pull.** `GET /fed/v1/orgs/<org>/parts/<ref>?digest=<digest>`, a signed read of the path with its query. **Only the root's node answers it**, since it alone holds every part. It answers with the part of any version it keeps, when the account is in `readers` or `heldBy` of that part **and** of the part the current version has for that `ref`. So a node one version behind is still answered, and one that lost its reading is not, whichever digest it asks for. Everything else (not a reader, no such `ref`, an unknown digest) is the same 404 as for an org the node does not have.
- **Not yet read.** A node that holds an earlier part of a `ref` knows from the digest that its copy is old. While the root's node cannot be reached, it says that the unit could not be read, and never drops a part it holds because a read failed. A node that holds no part of that `ref` says nothing, since saying anything would tell that the unit is there.
- **A reader who leaves.** A node that takes a version with a new digest and is refused the new part deletes the parts of that `ref` it holds, and the replicas of the team's views with them.
- **A private team's node** serves the team only while it holds the part of the current digest, and answers a member who is not in `readers` with the 404 of a team it does not run, on every route of the team: reads, envelopes and messages.

### Versions from before

- **A member who joins later is not served what became private before they joined.** Today `GET …/versions?after=<n>` answers any member with every version from the first, and those say in plain text what is private since. For an account, let the *floor* be the newest version that added a stub, among those up to the version that last added the account to `people[]`. A node answers that account only with versions from its floor on. Every node works it out from the public chain alone, and an org with no private unit has no floor, so nothing changes there.
- **A join that crosses the floor.** A joiner reads the definition with its invite code, and later the versions between that one and the one that adds it (`chain_to`). When a unit became private in between, those are refused. The joiner then takes the version that added it as its first copy: the root key signed it, and the joiner checks that key against the fingerprint in the invite link, as for any first copy.
- **Parts of old versions** are kept by the nodes that took them, and served only by the route above.

### Losing the root's node

The parts are no longer on every node, so a recovery on a new machine has the chain but maybe not the parts. The root's person is a reader of all of them, so their other nodes hold them, and `agency export` includes them. `agency root-recover --finish` asks the nodes that answer the root's account for each part, checks it against its digest, and names every stub whose part it did not find. For such a stub the root can only sign it out and write the unit again. For this one case a holder other than the root's node answers the route above, and only to the root's own account.

## What every node must filter

A reader's node holds what is hidden, so the node must also filter for those who ask **it** and are not its account:

- **A guest** (a hosted member) of the root's node: every answer that names a unit, a team or a place is worked out for the guest, with `readers`.
- **An agent**: its directory and its tools show what a member sitting in the agent's unit would read, plus nothing for the node's account being a reader. An agent of a public team must not learn a private unit's name because it runs on the owner's node.
- **Agent messages** pass between two teams only when each one's unit is shown to the other's; otherwise the team is unknown to the sender.
- **Stubs** do not reach a client of one who is not a reader: an answer of the Client API carries none.
- **Sums** (`holds`, `waiting`, budgets given below, progress, evaluation) count only what the reader may see, and say nothing of what is left out. A sum that includes a private unit gives it away by subtraction.
- **History** leaves a change to a private unit out for one who is not a reader: a version that changed nothing else has no entry for them, though version numbers go on. A reader is told the change in words.
- Push notices, the export, the decision record and the logs follow the same rule.

## Rollout

1. A release reads `privateUnits` and parts, serves the route, filters its answers and lists the capability **`privateUnits`**, and writes none.
2. The root's node signs the first stub only when every node of the org's teams lists the capability (the rule for signed data in [compatibility.md](compatibility.md)). A node that cannot read it stays at the version before. A member's home node that runs no team is not checked, and stays behind until it is updated.
3. Clients draw nothing for a private unit they may not read. An older app ignores the field and shows nothing there either.

No stored definition is converted: an org with no private unit has the same bytes as before.

## What it does not hide

- **The past.** A unit that was public is in the versions every node already keeps, with its name, and no protocol takes that back. The prompt says so before the root signs. Only a unit that is private from its first version was never shown, and one that must be hidden again under a new name is made new.
- **What a reader's machine was sent.** A reader who leaves keeps whatever they copied. The deletion above is what an honest node does.
- **The machine.** A process of the operating system user of a reader's node reads what the node holds, as for all data of a node.
- **That it exists, from what a node holds**, under the protocol above: the signed definition carries a stub under the public parent, and its digest changes when the unit does. The redesign removes this.
- **What can be guessed.** A member who sits nowhere, a node in `nodes[]` that runs no team anyone can see, and a version that shows no change also suggest a private unit.

## Property and proof

| Property | Proof |
|---|---|
| Two definitions that differ only inside a part, or in a place it holds, give a member who is not a reader the same public body but for `part`, and the same answer on every route | A property test that generates pairs of definitions and every kind of reader |
| A member who is not a reader gets on every route the answer they would get if the private units were not there, version numbers aside | A property test that answers each route for a definition with its private units and without them |
| `readers` of a private unit is a subset of the `readers` of each private unit above it, and always has the root's person | A property test over generated trees |
| A version signed by a delegated key that a node takes leaves `privateUnits` as it was | A Kani harness on the function that decides it, beside the one for "An agent-held delegation" |
| A part is taken only when it hashes to the digest of a stub of a version the node took | Test vectors, and a mutation of the comparing line |

## The work

Each step ships on its own, in this order.

1. **Protocol** (`agency-proto`): the stub, the part, its digest, validity, the readers and the delegation rule, with vectors and the proofs above.
2. **Node, holding and serving**: storing parts, push and pull, the 404 of a private team, versions from before, recovery and export, and `docs/data.md`.
3. **Node, answering**: the filter for guests, agents, sums, history and notices.
4. **Node, setting** (the first step that can write a stub, so it ships after 1 to 3): `agency unit-private --org <org> --unit <unit> [--shown-to <unit or member>]...` and `agency unit-public`, and the same change asked for by the owner's app and held for the root key.
5. **Clients**: in the web client, the Apple apps and the Android app, the mark of a private unit on a reader's org screen and the owner's control on the unit page. The desktop app has no org screen.
