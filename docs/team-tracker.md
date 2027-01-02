# Where a team's tasks are kept: the design

Design for agency#5890. Nothing of it is built. It says what is signed, who may do it, and what a node checks before it applies it, and is agreed before the code.

A team's tasks are on a board of a service such as GitHub (its *tracker*, [glossary.md](glossary.md)). Which one is set on the machine that runs the team, in the files of its runtime. The app can say it, since a team's tickets carry `tracker`, and cannot change it. This design puts the choice into the org's definition, so that the owner sees it and changes it in the settings of a team, as the agreed sample shows: the service, or that of the unit above, and the words the team uses for its projects, milestones and iterations.

## What is signed

A new optional field of the definition, `tracker`, on the org and on each of its units:

```json
{ "tracker": { "service": "github" },
  "units": [{ "id": "product", "label": "Product", "tracker": { "service": "jira" } },
            { "id": "app", "label": "App", "parent": "product", "team": { "node": "https://host.example" } },
            { "id": "site", "label": "Site", "parent": "product", "team": { "node": "https://host.example" },
              "tracker": { "service": "linear", "words": { "iteration": "Round" } } }] }
```

- `service` is a word of `Tracker`: `github`, `gitlab`, `linear` or `jira`.
- `words` (optional) has at least one of `project`, `milestone` and `iteration`, each a word of the team's own in place of the service's: one printable line of 1 to 40 characters, with none that `is_hidden_char` names.
- **A unit without the field goes by the nearest unit above it that has one, then by the org.** The nearest entry counts whole: words are not mixed from two entries. In the example `app` is on Jira and `site` on Linear. This one rule is a pure function in `agency-proto`, `tracker_of(definition, unit)`, which everyone who asks uses.
- **Where nobody says one, nothing changes**: the runtime goes by its own files, as today, and a version signed before keeps its bytes.

**The definition names a service and nothing of the machine.** Which board of that service the team has, its address and its login stay in the runtime's files, which the node's owner writes. The definition chooses among the boards the machine is set up for and never adds one, as `nodes[].runtime` chooses among the commands the node's owner wrote. Every member reads the definition, so it holds no address of a board.

The sample also offers Agency itself as a place. Agency keeps no board, so the app does not offer it until there is one.

## Who may do it

What the choice decides is more than a look:

- Agents work by what the board says, so another board is other text that reaches them.
- What they write goes to it, so a change from a private board to one that others read publishes the team's work.

So a browser may not change it, as it may not change `workingSettings`, and an agent's key may do less than it may there. What counts is a team's **effective** service, the one `tracker_of` gives, since a move changes it without a word of the field.

| Who | What they may do |
| --- | --- |
| The root key, and the owner's approval of a draft with a key the hardware keeps | Set, change and take away any `tracker` |
| The owner's approval in a browser | Nothing of the field, and no draft in which a team that both versions have gets another effective service. A team it adds goes by the units above it |
| A person's unit key | Nothing of the field, on any unit, and no version that gives a team below another effective service: it moves no team to where another service counts |
| An agent's unit key | In its reach, but a version is *arming*, so it waits for the owner, when a team that both versions have gets another effective service, or when a team it adds has one from an entry that the version itself writes. Words alone are signed at once, as a label is |
| Everyone else | Nothing. Heading a unit decides nothing |

What each rule needs in the code that is there:

- **A browser.** The rows of what a browser approves are an allow-list, so the field itself needs the hardware with no new line. A move does not: a browser may move a team. That is a new exception beside the seven of [browser-approval.md](browser-approval.md).
- **A person's unit key.** `residual` leaves a unit below that is not a team free in every field. A `tracker` there would count for the teams below it, so without a check of its own this key could change it. The check stands beside those for targets and weekly budgets.
- **An agent's unit key.** A new kind of `Arming`.

## What is checked before it is applied

**The definition** (by every node, or the version is invalid): the service is one of the four, and the words are as above. An org written with departments and teams has no `tracker`.

**The root's node, before it signs:**

1. Every node of the org lists the capability `teamTracker`. An older node refuses a field it does not know, and would stop at the version before.
2. The key or the approval may do it, by the table. The node works this out itself, from the newest version and the draft, and again under the lock of the org's versions just before it signs. It takes nothing of it from a client.

It does not ask whether the team's machine has a board of that service. The answer can change between the question and the signature, and the machine can be off. An app offers only what the runtime said it has (below).

**The team's node** hands the runtime the effective service with the other settings (`applySettings`), only when the runtime's `describe` lists the feature `tracker`. An older runtime is handed the settings without it, byte for byte as before. The words are never handed over: they are for screens, so they reach no prompt.

**The team's runtime:**

1. works the service out from `definition`, which it verified, by the same rule, and refuses (400) settings that say another one, so that a node cannot move a team's work by its own word;
2. takes only a service it has a board and a login for;
3. goes over only while no task of the team is in progress, whoever holds it: another team may work on one.

When 2 or 3 does not hold it keeps its board, applies the other settings, and tries again at its next refresh. Refusing the settings as a whole would also hold back who is in the team and who may write to its agents.

## What happens to the tasks

Nothing is copied, closed or deleted. The tasks of the board before stay there, and the app shows those of the new one. The app says so before the owner signs.

The runtime waits for the tasks in progress because their holders could no longer write to them. Until then the team works on as before, and its lead is told that the change waits.

A decision about a task (`prioritize`, `setStatus`, `assign`, `createTicket`) that was signed before the change names a target on the board before. The runtime refuses (400) a target of a board it no longer uses, and never looks for a task of the same number on the new one.

## What the app shows

- `tickets` gets `trackers`, the services the runtime has a board for, in the order of its files. The app offers these and the choice of the unit above. For a team whose runtime does not say it, the app shows the place and offers no change.
- The definition says what is wanted, and `tracker` of the team's tickets says what is so. When the two differ the app says that the change is not applied yet, and does not show the wanted one as done.
- A project, a milestone and an iteration are said in `words` where they are given, else in the service's own words.
- The owner alone is offered the change. A browser shows it with the mark for changes that the hardware approves.

## Compatibility

| | What happens |
| --- | --- |
| An earlier node | The version is not signed until every node lists `teamTracker`, and the refusal names the nodes that do not |
| An earlier runtime | Lists no feature `tracker`, is handed nothing new, and goes by its files |
| An earlier client | Reads the chart and the tickets as before. It makes a draft from the newest version, so a test holds that the draft keeps a `tracker` the client does not know |
| A later client on an earlier node | Sees no capability and offers no change |

## Property and proof

**One version.** When a browser's approval, a person's unit key, or an agent's unit key with nothing held is enough for a version, every team that both versions have has the same effective service in both.

**A run.** The same holds between the first and the last of any run of such versions, for a team that every one of them has. It follows from the first, since each step keeps the service. A team that is taken away and added again counts as a new one: a browser may not add it, since its id is not new, and an agent's key adds it only where the entries above it already say its service, or the version waits for the owner.

- A property test generates orgs with nested units and random changes (set, change, take away, move, remove a unit between two others) and compares the three checks with a second, plain statement of the rule that walks up the tree by itself. Each check is broken by hand, and a test must fail.
- A test for each row of the table and for each refusal: of the root's node, of the definition, and of settings that differ from `definition`.
- Vectors: a version with a choice on the org, on a unit and on a team, with the effective service of each team, for the runtime's own copy of the rule; and versions that every node refuses.

There is no new state with concurrent steps on a node, so no model in `spec/`. That the runtime waits for the tasks in progress is the runtime's, with its own tests.

## What else was considered

| | Why not |
| --- | --- |
| A section of `workingSettings` | The node does not read inside a section, so it could not hold a change for the owner. A section also belongs to a team alone: a unit above could not have one |
| The board's address in the definition | Every member would read it, and an agent's key could point a team at any board its login reaches |
| Going over at once | A task in progress would be left on a board its holder can no longer write to |
| Copying the tasks | It writes much to another service at once, cannot be taken back, and loses what the two services do not share |

## Order of work

1. The protocol, the definition, the three checks, the vectors and the property tests, with [data.md](data.md).
2. The node: the capability, the handing over, `trackers`.
3. The runtime: the feature `tracker`, and the wait.
4. The web client, by the agreed sample, and then the other apps.

## To be agreed

1. **An agent's key**: a change waits for the owner (proposed), or is refused outright.
2. **Tasks in progress**: the runtime waits for them (proposed). The change can then wait long in a team that is always busy, and the app shows that it does.
3. **The words**: signed with the service (proposed), so every member and every app says the same, and in a browser every change of them needs the hardware. Kept by each app instead, they would need no signature and could differ from app to app.
