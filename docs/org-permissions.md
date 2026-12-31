# What a person or an agent may do

**Client API read, built in part.** On the org page, the owner opens one member
or agent and sees which actions they may take, where they need the owner's
approval and which actions the node refuses. This design adds no way to edit
a role, make a delegation, approve a change or sign anything.

## What is built

The route, who reads it, the levels, the capability `orgPermissions` and the
web client's page are built as described below. The tables under "Where the four
groups come from" list more than the node gives. It leaves the other lines
out, as it does any line it cannot decide.

| Group | The node gives | Not built |
| --- | --- | --- |
| See | For a person, in each team this node runs: requests addressed to them, the team, its tasks and its token usage. | Any line for an agent. Private units. |
| Requests and tasks | Every row of the table, for the teams this node runs. | |
| Change a unit | For a unit key: why it may sign no version now, whether it may edit within its reach, and that it may not change the delegated unit itself. An agent's unit key also has removals by count, changes that let someone new act, and the weekly budget with its ceiling. For the root's owner: inviting a member. | A line for each row of the table: one line covers agents, subunits, targets and open seats together. The root's other rights over units. A member's own device changes. |
| Run the org | For the root's owner: adding, changing and removing KPIs, the first recovery key, ending a delegation, and the held changes that no device may approve. | Changing a member's role, making a delegation, and approving a draft. Visibility. |

## Who reads it

`GET /api/orgs/{org}/permissions/{kind}/{id}`, with `kind` equal to
`person` or `agent`. The id is the member id or agent id in this org's
current signed definition. An account id, participant name, label, seat,
external party or node account does not identify a subject here.

Restrict the comparison of people and agents to the org owner's page on
the root's node. That one reader can inspect every person and agent in
the org, including themselves. No other member needs a directory of who
can approve, change or remove whom. Apply these checks in order.

1. Declare the route `owner_only` in `crates/agency-adapters/src/client_api/route.rs`.
   Use `admission.rs` in that folder (`guard`, `route_refusal`,
   `is_owner_request`). Guests and claimants, and other sign-ins, get 403
   before any subject lookup, even for themselves. Give no agent tool or
   federation route for this read. An agent key alone admits no Client API
   reader. On a node with sign-in, also
   require the configured owner's sign-in. Refuse even a direct local
   request with 403 there. The ordinary owner check alone accepts it.
   On a node without sign-in, only an admitted direct local client can
   open the owner's page. That trust extends to every process admitted
   as local, including one running agent tools. No agent key is used.
2. Parse ids and kind strictly. Require `client.rs` `membership`,
   `org_members.rs` `reads_people` and `orgs/sign.rs` `is_root` on the same
   version. An answerer gets 403. Return the same 404 for no membership,
   no root here and no matching subject of this kind in this org.
3. Return only scopes the reader may already see. No keys, device ids,
   requests, task contents, addresses, proof material or approval handles.
   Send `Cache-Control: no-store`.

## What a line means

The reply names `org`, `version`, `kind`, `id`, `asOf` and four `groups`
in order (`see`, `work`, `change`, `org`). A group has an id and an array
of lines. Each line gives an action, a scope, the rule that grants or
limits it and one level. Use stable codes and ids so a client can
translate them. For example, one line for a member on a hosted team
might read

```json
{"action":"messageAgent","scope":{"team":"support","custody":"hardware"},"rule":"teamOwner","level":"can"}
```

- **can** means the subject passes the authority check for that action
  in the stated scope, assuming a valid call with the required key.
- **needsApproval** means this otherwise permitted change goes to the
  owner to sign. A refusal, a missing key or a signature prompt for
  one's own key never turns into approval by someone else.
- **cannot** means the authority check refuses it in that scope.

Split by team, unit, operation, custody or limit wherever the answers
differ. The node supplies the scope, including any exclusions, applicable
ceiling, expiry and count limits. For example, an agent's unit key can remove a
seat within reach up to the remaining removal allowance. Above that
allowance the same otherwise valid change needs approval. Neither line
permits removing the owner. The node must distinguish the whole subtree
from a named reach, including what the holders added.

Leave out a line with no deciding function, no visible scope or insufficient
evidence. An omitted scope means unknown, never `cannot`. An empty group
makes no claim. A subject id or an owner role proves neither possession
of the signing key nor its availability now. A remote team's private mapping,
a stale replica, an unavailable runtime or an ambiguous participant cannot
stand in for the team's own check. Omit the affected scope. Discard the
answer if the subject or version changes while reading it. Refresh when
opening the page and after a change. Even the same version can give a
different answer as time passes.

**Display only.** No client or node uses any line to authorize, route,
sign, enable or suppress an action. The read never takes a signature,
reserves a rate slot, prompts, writes a change or acts as the subject.
The actual call checks the caller, signature, freshness, replay, current
state, payload and runtime again. An offered status change, for example,
still needs the ticket's target and a board that matches what was seen.

## Where the four groups come from

Paths below start at `crates/agency-core/src/`. A path starting with
`proto/` starts at `crates/agency-proto/src/` instead. Each row names the
existing decision, or the part to omit. A combined title can yield several
lines. Holding a key, owning a team, heading a unit and answering for a
seat are separate things.

### See

| Action | Decision today and scope to show |
| --- | --- |
| Read requests addressed to oneself | `client.rs` `team_snapshot` and `views/addressing.rs` `mine` use `is_addressed_to`. For a guest, `guest_reads.rs` `addresses` and `team_snapshot` restrict even which teams answer. Show the person's scope, never the requests or a count. |
| See teams, agents and tasks | No single check. Split the chart (`org_chart.rs` `org_chart`, membership) from team views (`views/served.rs` `hosted_view`, `views/addressing.rs` `answerer_view`) and tickets (`tickets.rs` `org_tickets`, owner route, and `hosted_tickets`, refuses an answerer). State which read each line describes. An agent's `agent_tools.rs` `directory` and `agent_tools/org_version.rs` `org_version` grant different reads. Omit a blanket agent right to see its team's board. |
| Read token usage | `usage.rs` `team_usage` checks membership for the node's account. `hosted_usage` checks signed reads, refuses an answerer and gives a node account cost only. No corresponding agent tool decides this. Omit the agent line. |
| See private units | No function yet. Omit. [Private units](private-units.md) is a design. |

### Requests and tasks

For decisions, `decisions.rs` `accept_envelope_for` checks the envelope
against the member's device before applying the rule below. For keyed
agent calls, `agent_keys/admission.rs` `admit` checks the signed call and
live grant, then `agent_tools.rs` `team_of_agent` and `agent_of` check the
team, mapping and runtime participant. A grant for tools and a delegation
of a unit are independent.

| Subject and action | Decision today and scope to show |
| --- | --- |
| Person answers a request addressed to them | `decisions.rs` `check_addressee` and `check_choice_is_offered` use the waiting request and its offered choices. `views/addressing.rs` `is_addressed_to` uses the team's mapping, with the owner for an absent or unmapped addressee. `answer_custody.rs` `check` applies message custody to answers and judgements with text, including whitespace. |
| Person answers on behalf of another | Same gates. `views/addressing.rs` `answerers` and `addressed_party` distinguish a taken seat, a seat's relays (owner if empty) and an external party's relays. Show only the parties the person answers for. |
| Person messages an agent | `conversations/accept.rs` `checked`, `check_owner`, `check_custody`, `check_agent` and `check_rate` require the team's owner, accepted key custody, an offered agent and capacity. Show custody per team. |
| Person changes task status, priority or assignee | `task_changes.rs` `check_owner` for status and assignee, `priorities.rs` `check_owner` for priority. Each `apply` checks order. Only that team's owner passes. Each operation has its own target. |
| Agent sends a request | `agent_tools.rs` `ask` checks the participant and the limit on waiting requests before calling the runtime. |
| Agent answers a request | `proto/org_model.rs` `signs_no_decision` and `views/addressing.rs` `answerers` send the decision to the team's owner. The agent cannot sign it. `agent_tools.rs` `reply` allows a follow-up in its own thread. |
| Agent messages another agent | `agent_tools/messages.rs` `write` and `sender` require an offered sender. `agent_messages/send.rs` `send_with_key` requires a local source team and a destination in this org, local or remote. Omit any promise of delivery. |
| Agent changes task status | `agent_tools/move_ticket.rs` `move_ticket`, `org_id_of`, `is_delegated`, `is_live` require participation, a live chain covering that team, no pending recovery and a ticket with `moveWith`. |
| Agent changes priority or assignee | `decisions.rs` `accept_envelope_for` requires a member device, then the two owner checks above apply. Cannot as an agent. `move_ticket` grants neither action. |

### Change a unit

The checks shared by these rows operate on a **whole next version**.
They decide what each signing key may change. Report the extent of
that authority. Never predict the outcome of an unspecified edit or
combine the answers for separate edits to judge a batch.

- **Root.** `orgs/lifecycle.rs` `amend_signed_by` checks `is_root`, runs
  the edit and `refuse_next_version`. `orgs/sign.rs` `sign_by` checks
  `refuse_to_sign` and signs the successor with the root key.
  `proto/org/succession.rs` `verify_root_successor` checks it before
  publication. Owner requests through `owner_changes.rs` `request` can
  also be held for the root's signature.
- **Person's unit key.** `unit_changes.rs` `own_delegation` and `signed`
  bind the delegated account and key to the successor. `proto/unit_keys.rs`
  `check_unmarked`, `check_subtree_change` and `residual` protect the
  delegated unit and everything outside the subtree.
- **Agent's unit key.** `agent_unit_changes.rs` `holds` and `signed` bind
  the agent and key. `proto/agent_unit_keys/mod.rs` `verdict` checks the
  signature, pending recovery and expiry up the chain, then calls
  `check_agent_change`. In the table, **agent checks** are functions in
  `proto/agent_unit_keys/change.rs`. They compare reach before and after.
  A change that lets someone new act is called *arming*.
- **Root's node for either unit key.** `unit_versions.rs` `mark` checks
  `check_signed` (including suspension), the sequencer key, `check_next`,
  `judge`, validity and compatibility. An arming agent version or one
  over a removal limit is held for the owner. Otherwise `check_rates`
  refuses excess marks per hour or day. An accepted version gets the
  sequencer's mark and must pass `proto/org/succession.rs`
  `verify_successor`. A held version has no mark. `held_body` rechecks
  it against the current version before the owner signs.

| Action | Decision today and scope to show |
| --- | --- |
| Add, change or remove agents | `reorganize.rs` `apply_agents` and `remove_units_and_agents`, then the relevant key checks. A person's unit key is confined to the subtree. Agent checks `reach`, `check_agents` and `check_agent_change` protect the holder and restrict changes to agents in reach. |
| Add, change or remove subunits | `reorganize.rs` `apply_units` and `remove_units_and_agents`. A person's unit key can change departments below it and only move existing team units within the subtree. Agent checks `check_units`, `check_talk` and `check_parties` constrain placement, heads and team settings. |
| Set weekly budgets | `unit_budget_changes.rs` `apply`, `agent_unit_changes.rs` `set_figures_as_agent` and agent check `check_budget`. A raise taking the subtree total above the ceiling is refused. A person's unit key cannot change budgets. |
| Set targets | `targets.rs` `put_target` and `drop_target`, `agent_unit_changes.rs` `set_figures_as_agent` and agent check `masked` permit targets below the unit in reach. `proto/unit_keys.rs` `targets_below` protects them from a person's unit key. |
| Add or change open seats | `seats.rs` `add_seat_in`, `change_seat` and `reorganize.rs` `apply_seats`. `proto/agent_unit_keys/seats.rs` `check_seats` checks placement and relays. A person's unit key must leave seats alone. |
| Remove a member | `members.rs` `remove` and `still_named` on the root path. Agent checks `check_people` and `check_agent_change` count removals in reach and protect the owner and node proof keys. A person's unit key cannot remove members. |
| Invite a member | `invites.rs` `create_invite` requires the root's node. Agent check `check_people` marks adding a person as arming. That requires approval and gives the agent no right to issue an invite. |
| Register a browser or app | Distinguish a member's own signed device change (`devices.rs` `checked_here`, `decide_device_change`, `proto/device.rs` `check_device_change`, including custody and holds) from changing the definition. Agent check `check_people` marks a new or changed device in reach as arming. A person's unit key cannot register devices. |
| Delegate changes to someone else | `unit_delegations.rs` `set_delegation` and `set_agent_delegation` use the root path. Agent check `check_delegations` marks new or changed agent delegations below as arming, except pruning removed ids. A person's unit key cannot delegate. |
| Move a team to a node the org does not use | `orgs/lifecycle.rs` `move_team` for the root. `proto/agent_unit_keys/placement.rs` `check_team_nodes` compares origins with the previous definition. A new origin arms the change. `check_team_proofs` can also require approval. A person's unit key cannot change the node. |
| Remove several things together | `unit_versions.rs` `judge` and `removed_this_hour` use the agent verdict's removal count. Exceeding either the per-version or rolling hourly limit requires approval. Equality alone does not. No corresponding threshold for the other keys. |
| Change the delegated unit's own name or head | `proto/unit_keys.rs` `residual` and agent checks `reach` and `masked` keep the unit itself fixed. Neither unit key may do this. The root can edit it through `reorganize.rs` `apply_units`. |

### Run the org

| Action | Decision today and scope to show |
| --- | --- |
| Change permissions | No general check. Split a member role in a root draft (`draft_approvals.rs` `weigh` and the root checks above) from changing a delegation (`unit_delegations.rs` `set_delegation`, `set_agent_delegation`, `remove_delegation`). Omit a general right to change permissions. |
| Approve changes | Split root signing (`pending_root.rs` `sign_held`), approval of a held change (`held_approvals.rs` `approve_held`, `proto/held_approval.rs` `rank_needed` and `check_held_approval`) and approval of a draft (`draft_approvals.rs` `weigh`, `approving_device`, `proto/root_approval.rs` `check_root_approval`). Device approval of a held unit change or new KPI is refused even with hardware. |
| Manage the org's KPIs | `kpis.rs` `add`, `change`, `remove` use the root path. `kpi_changes.rs` `request` can hold a new KPI. Setting a target conveys no authority over the KPI. |
| Change visibility | No function sets readers of a private unit. Omit, as for seeing it. |
| Manage the recovery key | `recovery.rs` `add` allows the root to set the first key. Replacement goes through `start`, `sign_with_recovery` and `finish` with the recovery key and a wait. Omit who can replace it. The node cannot tell which person holds the words. |

A device signs the specific approval. For a draft that binds the org,
root, base version and digest, draft digest and digest of the node's
words. For a held change it binds the handle and change digest to the
org, root and current version. `proto/root_approval/custody.rs`
`approval_custody_needed` assesses the whole successor. Device custody
must satisfy every applicable requirement. Presence, expiry, revocation,
replay checks and the root signature remain required wherever they apply.

## One decision for the line and the refusal

Use the same production functions on both paths. Where a function
interleaves its decision with a signature, a write or a runtime call,
factor out its read-only decision and have **both** paths call it.
For example, take the arming and removal decision out of `judge` with
the same counts and limits. The read can describe the ranges it
returns. The writer still computes the verdict for the actual signed
change, checks those ranges under the lock and alone spends a mark.
No second table from roles to levels belongs in the handler or client.

For a given state, subject and action, each reported scope must cover
only calls with the same authority outcome. Split mixed scopes. Omit
one that would require a concrete payload or evidence the node lacks
to distinguish outcomes. A single favourable example never establishes
the whole scope. In particular, no synthetic successor is signed or
submitted to find out what the node would take.

**Property to test.** Generated input compares the read with the real handler
for messages by custody and team owner, and for the removal ranges of an agent's
unit key. Single cases in `crates/agency-node/tests/org_permissions.rs` and
its folder cover other lines. The whole property is not tested yet:
generate valid orgs and well-formed
calls spanning every supported line. Freeze the definition, clock,
runtime view, grants, custody, suspension, counters and held changes.
On one copy read the route. On another send the corresponding properly
signed call to the real handler, with unrelated preconditions met.
Compare what the handler actually does with the returned line for the
same action and scope.

| Level | Required observation |
| --- | --- |
| `can` | The read returns the permitted projection or the operation passes the authority gate and reaches the expected effect without another person's approval. |
| `needsApproval` | The owner receives a held change. No mark, new definition or runtime write yet. |
| `cannot` | The corresponding authority check refuses. No hold, mark, publication or runtime write. |

Check both directions for supported scopes, including the expected scope
set so that an empty reply cannot pass. Require exactly one matching
level and compare the scope boundaries, too. Unsupported lines must
be absent. The read alone must leave the state of each operation intact.

Vary the head independently of the team owner and the root. Exercise
taken and empty seats, relays, option versus text, custody, a revoked
grant, missing targets, named reach, nested expiry, suspension, recovery,
a mixed change that arms, and each count or budget just below, at and
above its limit. Keep a favourable answer, revoke the authority and
send the call again. The refusal must stand even with a forged display.
Check that every excluded reader gets the same response for an existing
and a missing subject.

For a bounded proof alongside the [protocol proofs](proto-proofs.md),
give the production projection every possible decision, including an
unknown scope. Assert that only a pass maps to `can`, only a hold maps
to `needsApproval`, only a refusal maps to `cannot`, and unknown
produces no line. This covers the translation. The handler property
above checks that the right inputs reached it. The unit tests of
`crates/agency-proto/src/org_permissions.rs` go through every decision.
There is no Kani harness.

## Compatibility

The additive feature capability `orgPermissions` is in
`GET /api/about`. It announces the read and grants no access. Keep
`clientApi`, the signed definition, signed texts, federation and
existing responses unchanged. Follow [compatibility.md](compatibility.md).

Test an earlier client against a new node. It ignores the unknown
capability, makes no new call and still reads its usual chart and
members. With an earlier node a new client makes no call unless the
capability is listed. Keep the existing page without the new groups.
A missing route after a downgrade, a refusal or a failed read clears
the answer. Never fill it in from roles, a saved answer or another
subject. Ignore unfamiliar lines and levels.
