# A browser approves changes to teams and agents: the design

**Not built yet.** This is the rule for which changes of an org's teams and agents the owner may approve with a browser's key (agency#4220). [protocol.md](protocol.md), "An approval from the owner's device", describes what a node does today, and the table below moves there in the pull request that builds it.

The owner edits the org in an app as a draft, and approves it with a device; the root key stays on the root's node. Today a browser approves only aims, targets, a weekly budget made lower, taking browsers out of who may write, and ending a delegation. Every change to a team or an agent needs a device whose key the hardware keeps.

## What the owner decided

On 2026-12-25 the owner chose that **a browser may approve changes to teams and agents too**, over keeping the draft on the root's node for a phone, and over an editor in each app. The question said what this weakens: a program that runs as the same operating-system user as the browser can use the browser's key, and could then approve a team's move or a new agent.

The choice names teams and agents. It names no person, no device, no delegation and no setting of who may write, so those stay as they are, with two points of 2026-12-29:

- **A seat**, a place that nobody has taken yet, may be added in the browser with its name and its unit, and a seat may be renamed there. Nothing else about a seat may.
- **Delegations:** the owner chose that they too are made and changed in the browser. That rule is designed in agency#5611, with what it opens. Until it is built, a delegation needs the hardware, and the exceptions below that speak of one hold.

## What is signed, and who may do it

Nothing new is signed. The device signs the same `Signed<RootApproval>`, over the same draft and the same words of the node, and it is taken by the same checks, once, within ten minutes. Only the owner's own devices approve. What changes is one function, `approval_custody_needed`: the least custody a draft needs.

## The rule

In an org written in units, `browser` or better is enough when every difference between the newest version and the draft is in the first table, and none of the exceptions below holds. Units, teams, agents and seats are compared by id.

| The draft changes | Today | Proposed |
| --- | --- | --- |
| A unit or a team the org has: removed, relabeled, moved under another unit; its head | `hardware` | `browser` |
| The node a team runs on, when that node already runs a team of the org in the newest version | `hardware` | `browser` |
| The participants of a team the org has, where a participant stands for an agent | `hardware` | `browser` |
| An agent the org has: removed, relabeled, moved to another unit; its `job` | `hardware` | `browser` |
| A unit or a team added under a new id, with no field but `id`, `label`, `parent`, `head`, `team.node`, `team.owner` and `team.participants` | `hardware` | `browser` |
| An agent added under a new id, with no field but `id`, `label`, `unit` and `job` | `hardware` | `browser` |
| The label of a seat the org has | `hardware` | `browser` |
| A seat added under a new id, with no field but `id`, `label` and `unit` | `hardware` | `browser` |

**A new id** is one that no version of the org, the newest among them, had for a unit, a team, an agent, a person, a seat (one that was taken too) or an external party. The kind does not matter: a seat added under the id of an agent that left would be what the agent's old records and participant names point to. A version that the root's node did not keep, or cannot read, counts as one that had it. A unit the org has that is given a team has a team added: it needs the hardware when an earlier version ran a team there, and its owner and participants are those of a team the org has.

These stay `hardware`:

| The draft changes | Why |
| --- | --- |
| A unit, a team, an agent or a seat added under an id that is not new | Removed in one version and added in the next, it would lose its settings or its place with no draft that says so |
| A person, or a person's place; a device added, or changed beyond its label | A stolen browser key could list a better key for itself, and outlive its own removal. The owner's choice names no person |
| Who decides in a team the org has: its owner named, changed or cleared; a participant that stands for a person, a seat or an external party added, changed or taken out | The team's owner decides its requests and writes to its agents |
| Of a seat: who takes it, its unit when the org has it already (whoever takes it is a person, and comes into that unit), its removal, what it is asked about (`askAbout`) and who answers for it (`relays`); the last two on an added seat too | They decide who comes into the org, and who answers in the name of another |
| Who may write to a team's agents, when it lets browsers write | It widens what the browser's own key may do |
| An agent's `brief` and `runsOn`, a team's `practices` and `workingSettings` | The agents work by them, so changing them writes to agents around `talk.custody` |
| A team on a node that runs no team of the org | It brings a new machine into the org. An agent's unit key may not do it either |
| A delegation made or changed | It gives another key the right to sign versions (agency#5611) |
| A weekly budget raised, given or taken away | Decided on agency#4612 |
| The order of a list: two entries that both versions have, the other way round | No screen says it, so no one would know what they approve |
| `nodes`, `retiredAgents`, external parties, KPIs, the org's label and head, and any field the first table does not name, on an added entry too | The rule stays an allow-list, so a field a later release adds needs the hardware |

A change of the root's account or keys is still approved by no device. The changes a browser approves today, and the rule for removing or renaming a device, stay as they are. An org written with departments and teams is judged as it is today.

**An agent's `job`** is in the first table on one condition: the pull request that builds the rule writes into [protocol.md](protocol.md) that a runtime shows a `job` as data about an agent, and never puts it into what an agent is started with or told to do. Without that sentence a `job` needs the hardware.

## Changes that would do by a move what the table refuses

A move, or a list of participants, can have the effect of a change in the second table. So a draft needs the hardware when any of these holds, whatever else it changes. *Above* a unit are the units it is in; above an agent, its unit and the units that one is in.

1. **A delegation reaches more than it did.** Some unit or agent of the newest version has, in the draft, a delegated unit above it that was not above it before. A delegation of the whole subtree reaches what is moved into it, so the move gives the holder's key that unit or agent, as a wider delegation would. An entry the draft adds below a delegated unit is not one of these: nothing the org had is handed over.
2. **A browser writes to more agents.** A team that the org has, and that takes messages from browsers in the draft, has a participant (a name and its id) that it did not have: an agent the browser's key could then write to. Taking a participant out is not one of these.
3. **A team leaves its node's proof.** The newest version asks the team for a proof of its node, and the draft asks it for another or for none, or takes the team away. This is the rule an agent's unit key has (`check_team_proofs`).
4. **A budget is avoided.** A unit that has a weekly budget (its own or its plan's) is removed; or some unit or agent that stays had a unit with a budget above it that is not above it in the draft. `is_any_budget_raised` compares a unit with the unit of the same id, which was enough while a browser could move nothing.
5. **An agent that holds a delegation comes into a team.** An agent that holds a delegation in the draft is in a team it was not in, or a participant name comes to stand for it. An agent is in a team when the team's unit is its unit or above it, or when the team's participants name it. The team's practices and its other agents would then reach the holder of a key.
6. **A name passes for another's.** A label that the draft writes on a seat or an agent, or the id of one it adds, is one that an agent's unit key may not write (`is_label_ok`): after folding it is the label or the id of another person, seat, external party or agent, or a reserved word. The label of an agent and an added id are in it for the sake of a run: checked on seats alone, a second draft could give an agent the name that the first gave a seat.
7. **A seat is renamed while someone is on the way to it.** A link for the seat is open, or a claim of it waits. A link is a claim link or a join invite that names the seat, and it is open while it is not used, not withdrawn and not expired. The person was invited to one name, and the owner would confirm another.

## What a node checks before it applies it

The root's node works the custody out itself, from the newest version it keeps, the draft, and the ids the org has had, when it answers a draft's terms, and again under the lock of the org's versions just before it signs. It never takes the kind of a change from a client. A device below the custody is refused with 403, and nothing is signed.

`approval_custody_needed` stays a pure function: the node reads the versions it keeps and hands it the set of ids they had, of every kind that "a new id" names. Where a version is missing or cannot be read, the node hands over that the set is not known, and every added unit, team, agent and seat then needs the hardware.

Which seats have an open link (a claim link or a join invite that names the seat) or a waiting claim is handed over in the same way, read under the lock of the org's versions and the node's write lock as the version is made, so that no link is made between the check and the signature.

**Confirming who takes a seat.** A browser may add a seat, so the confirmation is what keeps a browser's key from bringing a person in. Today a client's confirmation is held for the owner only where the root key asks for presence or a passphrase (`must_hold`), and is signed at once where it does not. A draft is approved only on a node of the second kind (`signable_org` refuses the first). So the pull request that builds the rule also changes this: **while approvals are on for the org, a confirmation that comes from a client is held too**, as the change `claimSeat`, which a device approves only with a key the hardware keeps, or the owner signs with `agency root-sign`. The terminal's `agency claim-confirm` signs at once, as today. The words of a held confirmation, and of the root key's prompt, name the unit that the person comes into. They are made from the version it will be signed over, not from the one at which it was held, so a unit renamed meanwhile is named as it is now.

A **held change** is asked the same rule over the version it would sign, and the higher of that and its own table counts, so no held change needs less than it does today: `addMember`, `claimSeat` and `addDevice` stay `hardware` by their table.

## What this does not stop

A program that has the browser's key can, within the rule:

- remove teams and agents, or move a team between the nodes the org already has, where the node it moves to receives the team's requests from then on. A later version puts the team back, and not what a node received meanwhile;
- add teams and agents, in a unit with no budget too. An added agent has no brief, and works by the practices of its team;
- write a label or a `job`: one printable line of at most 80 characters each, which a screen or a runtime shows as data;
- name the owner of a team it adds, who is a person of the org;
- add seats, and give a seat another name, also one whose earlier link was withdrawn or has expired. It brings nobody in: see "Confirming who takes a seat".

Turning approvals off leaves the seats that a browser added, and a client's confirmation is signed at once again, for those seats too. So whoever turns approvals off because of a browser removes that browser's device and looks at the seats first.

Every version is in the org's history with the node's words, the approval is limited to six a minute for an org, and removing the browser's device ends all of it.

## Compatibility

Nothing on the wire changes, so there is no capability. A client that confirms a claim is answered `202` with a handle in one more case, which it reads today from a node whose root key asks for presence. Only the root's node reads the rule. A client already reads the custody a draft needs from the node's answer (`DraftApprovalTerms`): with an earlier node, a browser is told `hardware` and offers no approval; an earlier client on a later node is told `browser`.

## Property and proof

**The property of one approval.** When the rule answers `browser`, the draft differs from the newest version only in rows a browser approves, and for the units and agents both versions have: no delegated unit is above one that was not above it before, and every unit with a budget that was above one still is. No team is on a node outside the org, none leaves its proof, no team the org has changed who decides in it, no team that takes messages from browsers gained a participant, no holder of a delegation came into a team, no seat the org has changed but in its label, no label or id written on a seat or an agent passes for another's, and no added entry has an id the org had for anything or a field its row does not name.

**The property of a run.** For any run of versions that a browser approved one after the other, the rule asked over the first and the last, with the ids of every kind that the org had had at the first and the same seats with an open link or a waiting claim, answers `browser` too. So a browser reaches by several approvals nothing that one approval would refuse.

- **Property tests** generate the versions, each made from the one before by random changes, and check the first property against a second, plain statement of it, not against the rule's own helpers. The run is of three approvals to begin with. The run's test must fail when the check of an id that comes back is taken out.
- **A test for each row** of both tables and for each of the seven exceptions. Each deciding line is broken by hand, and a test must fail.
- **One test of the whole way**, on a node with approvals on: a seat approved in a browser, its link, its claim, a client's confirmation that is held and that a browser's key cannot approve, and the approval by a key the hardware keeps. Beside it: with approvals off the same confirmation is signed at once, and the words of a held one have the unit's new name when the unit was renamed while it waited.
- **A rename refused for each of the two kinds of link**, a claim link and a join invite that names the seat.
- `spec/claims/ClaimLifecycle.tla` has the confirmation that is held. The pull request that builds the rule adds that approvals are on as a reason to hold it, and a break that signs it at once.
- The model of the owner's changes in `spec/` does not read which fields a draft changes, so it does not change.

## Left to the owner

One change stays `hardware` until the owner says otherwise, since the choice of 2026-12-25 names teams and agents: moving a person to another unit, which agency#5889 asks for on the chart.

## Work

1. This document, read before any code.
2. The routes that take a draft and sign it on an approval (agency#5289), which do not depend on it.
3. The rule in `approval_custody_needed` and the held confirmation of a claim, with their proofs, the table of `protocol.md` and its sentence on what a runtime does with a `job`, and the glossary's entry of "Approve a draft".
4. The screens: the settings of a team (agency#5890) and the change on the chart (agency#5889). A screen says before the approval when a draft needs a device whose key the hardware keeps, by the custody the node answered.
