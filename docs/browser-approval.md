# A browser approves changes to teams and agents: the design

**Not built yet.** This is the rule for which changes of an org's teams and agents the owner may approve with a browser's key (agency#4220). [protocol.md](protocol.md), "An approval from the owner's device", describes what a node does today, and the table below moves there in the pull request that builds it.

The owner edits the org in an app as a draft, and approves it with a device; the root key stays on the root's node. Today a browser approves only aims, targets, a weekly budget made lower, taking browsers out of who may write, and ending a delegation. Every change to a team or an agent needs a device whose key the hardware keeps.

## What the owner decided

On 2026-12-25 the owner chose that **a browser may approve changes to teams and agents too**, over keeping the draft on the root's node for a phone, and over an editor in each app. The question said what this weakens: a program that runs as the same operating-system user as the browser can use the browser's key, and could then approve a team's move or a new agent.

The choice names teams and agents. It names no person, no device, no delegation and no setting of who may write, so those stay as they are.

## What is signed, and who may do it

Nothing new is signed. The device signs the same `Signed<RootApproval>`, over the same draft and the same words of the node, and it is taken by the same checks, once, within ten minutes. Only the owner's own devices approve. What changes is one function, `approval_custody_needed`: the least custody a draft needs.

## The rule

In an org written in units, `browser` or better is enough when every difference between the newest version and the draft is in this table, and none of the exceptions below holds:

| The draft changes | Today | Proposed |
| --- | --- | --- |
| A unit or a team: added, removed, relabeled, moved under another unit; its head | `hardware` | `browser` |
| The node a team runs on, when that node already runs a team of the org in the newest version | `hardware` | `browser` |
| A team's owner and participants (`team.owner`, `team.participants`) | `hardware` | `browser` |
| An agent: added, removed, relabeled, moved to another unit; its `job` | `hardware` | `browser` |

These stay `hardware`:

| The draft changes | Why |
| --- | --- |
| A person, or a person's place; a device added, or changed beyond its label | A stolen browser key could list a better key for itself, and outlive its own removal. The owner's choice names no person |
| Who may write to a team's agents, when it lets browsers write | It widens what the browser's own key may do |
| An agent's `brief` and `runsOn`, a team's `practices` and `workingSettings`, on an added agent or team too | The agents work by them, so changing them writes to agents around `talk.custody` |
| A team on a node that runs no team of the org | It brings a new machine into the org. An agent's unit key may not do it either |
| A delegation made or changed | It gives another key the right to sign versions (agency#5611) |
| A weekly budget raised, given or taken away | Decided on agency#4612 |
| `nodes`, `retiredAgents`, seats, external parties, KPIs, the org's label and head, and any field the first table does not name | The rule stays an allow-list, so a field a later release adds needs the hardware |

A change of the root's account or keys is still approved by no device, and removing or renaming a device keeps its own rule. An org written with departments and teams is judged as it is today.

## Changes that would do by a move what the table refuses

A move, or a list of participants, can have the effect of a change in the second table. So a draft needs the hardware when any of these holds, whatever else it changes. *Above* a unit are the units it is in; above an agent, its unit and the units that one is in.

1. **A delegation reaches more than it did.** Some unit or agent of the newest version has, in the draft, a delegated unit above it that was not above it before. A delegation of the whole subtree reaches what is moved into it, so the move gives the holder's key that unit or agent, as a wider delegation would. An entry the draft adds below a delegated unit is not one of these: nothing the org had is handed over.
2. **A browser writes to more agents.** A team that takes messages from browsers in the draft has another `owner` than it had, or a participant (a name and its id) that it did not have. The team's owner writes to its agents, so a new participant there is an agent the browser's key can write to, and a new owner is a person who can write from a browser. Taking a participant out is not one of these.
3. **A team leaves its node's proof.** The newest version asks the team for a proof of its node, and the draft asks it for another or for none, or takes the team away. This is the rule an agent's unit key has (`check_team_proofs`), and for the same reason: a team taken away could be added again elsewhere by a later version.
4. **A budget is avoided.** A unit that has a weekly budget (its own or its plan's) is removed; or some unit or agent that stays had a unit with a budget above it that is not above it in the draft. `is_any_budget_raised` compares a unit with the unit of the same id, which was enough while a browser could move nothing.

## What a node checks before it applies it

The root's node works the custody out itself, from the newest version it keeps and the draft, when it answers a draft's terms, and again under the lock of the org's versions just before it signs. It never takes the kind of a change from a client. A device below the custody is refused with 403, and nothing is signed.

A **held change** is asked the same rule over the version it would sign, and the higher of that and its own table counts, so no held change needs less than it does today: `addMember`, `claimSeat` and `addDevice` stay `hardware` by their table.

## What this does not stop

A program that has the browser's key can, within the rule:

- remove teams and agents, or move a team between the nodes the org already has, where the node it moves to receives the team's requests from then on. A later version puts the team back, and not what a node received meanwhile;
- add agents, in a unit with no budget too. They have no brief, and work by the practices of their team;
- write a label or a `job`: one printable line of at most 80 characters each, which a team's runtime may show its agents;
- name another person of the org as the owner of a team that takes no message from browsers. That person then decides its requests, and writes to its agents from a device whose key the hardware keeps;
- remove a team or an agent in one version and add it again in another, without the settings it had. It cannot give it others.

Every version is in the org's history with the node's words, the approval is limited to six a minute for an org, and removing the browser's device ends all of it.

## Compatibility

Nothing on the wire changes, so there is no capability. Only the root's node reads the rule. A client already reads the custody a draft needs from the node's answer (`DraftApprovalTerms`): with an earlier node, a browser is told `hardware` and offers no approval; an earlier client on a later node is told `browser`.

## Property and proof

**The property.** When the rule answers `browser`, the draft differs from the newest version only in rows a browser approves, and for the units and agents both versions have: no delegated unit is above one that was not above it before, and every unit with a budget that was above one still is. No team is on a node outside the org, none leaves its proof, no team that takes messages from browsers gained an owner or a participant, and no `brief`, `runsOn`, `practices` or `workingSettings` appears or changes on an entry that is there.

- **A property test** generates pairs of definitions, one made from the other by random changes, and checks the property against a second, plain statement of it, not against the rule's own helpers.
- **A test for each row** of both tables and for each of the four exceptions. Each deciding line is broken by hand, and a test must fail.
- The model of the owner's changes in `spec/` does not read which fields a draft changes, so it does not change.

## Open points for the review

1. **A team's owner.** The table lets a browser name another one where the team takes no message from browsers. Is that right, given what a team's owner decides, or should it need the hardware?
2. **`job`.** It is a line an agent may read. `brief` stays `hardware` for that reason; is 80 characters a difference in kind?
3. **A person's place.** agency#5889 asks for a person to be added to a team on the chart. This design keeps it `hardware`, since the owner's choice does not name people. Whether a browser may move a person is the owner's to say.

## Work

1. This document, read before any code.
2. The routes that take a draft and sign it on an approval (agency#5289), which do not depend on it.
3. The rule in `approval_custody_needed`, with its proof, the table of `protocol.md` and the glossary's entry of "Approve a draft".
4. The screens: the settings of a team (agency#5890) and the change on the chart (agency#5889). A screen says before the approval when a draft needs a device whose key the hardware keeps, by the custody the node answered.
