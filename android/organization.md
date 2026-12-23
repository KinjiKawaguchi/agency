# Organization tree

## Organization tree reads

`NodeClient.organizations()` checks discovery and the admitted account, then returns
an `OrganizationClient` scoped to that session. Call it and its blocking `chart(org)`
reads on the I/O dispatcher; recreate it when admission changes. It lists every
organization from `/api/me` and reads only the selected organization's home-node
`/api/orgs/<org>/chart`. Team node addresses are metadata, never fetch destinations.
Guests and unlisted organizations send no chart request. `orgChart` is required.

Only shape 2 is drawable. `ChartRead` distinguishes a ready chart (including a real
empty tree), unsupported shape/capability, denied access, and a failed read. A 403
or 404 stops further reads of that organization for this reader's session; another
organization remains readable. Other failures can be retried explicitly and carry
only a fixed failure kind, never the node's response text. Admission failures from
initial discovery/account reads follow the existing `NodeFailure` boundary.

The reader preserves parent-first unit and member order, optional counts and roles,
and the node's references; it does not infer membership, permissions or totals.
Missing optional values stay absent. Malformed tree fields or unresolved references
reject the entire chart. Counts must be exact nonnegative signed 64-bit integers;
version and shape must be positive. Display labels use the shared printable-label
boundary. Unknown fields are ignored. The chart also carries the KPIs that a target
names (`kpis`) and each unit's own targets (`units[].targets`): a target is a decimal text in
its one form and a real calendar day, it names a KPI the chart lists, and a unit has one per
KPI, or the whole chart is rejected. Both are absent when there is none, and a node older
than the fields says none. The KPIs' numbers are not in the chart. KPI numbers, unit tabs, screen
loading states and navigation belong to their own slices.

## Organization tree pane

`OrganizationTreeRoute` reads through the session-scoped organization reader and
supplies `OrganizationTreeScreen`. Its injected `load: () -> Organizations` keeps
app admission out of the presentation module. It resets on a new session identity;
disposal or an account change cancels its scope. A discovery exception, including one bad org id
in `/api/me`, is a failed screen, never an empty list of organizations. Charts load
independently under their organization names; retry reads only a failed branch.
Denied branches are hidden and are not retried. The host owns navigation and must
replace the route's session identity when admission changes.

The app's optional `OrganizationHomeNode` interface supplies an admitted reader.
Its `organizationSession` changes on successful delegate installation or restore,
even when the credential lease and home handle stay the same. `HostOrganizations`
collects this key and recreates the tree route so a cached source or denial cannot
outlive the sign-in that read it. The host state offers this source only for a
non-guest connection and drops it on disconnect. The shell must use this host
route, not key a raw tree route by the stable home handle or credential lease.
`AdmittedHomeNode` verifies the account and excludes guests before exposing it.
It retains one reader per delegate, preserving per-org denial caching until that
delegate changes. Metadata and chart calls check the credential lease and delegate
before dispatch and after completion. Old responses cannot expire replacement
admission. A sign-in-required answer expires only its own delegate; ordinary
transport failures remain retryable. The lifecycle model and its limits are in
[`spec/android-organization-reads`](../spec/android-organization-reads/README.md).
The shell remains responsible for disposing the route on disconnect; this adapter
does not add a navigation entry or launch sign-in itself.

Every organization is a root in one tree, without a selector. Unit order, folding,
20-child pages, the nearest three ancestors and the deep-tree horizontal shift
follow the web tree. Folding and page limits stay in this pane's composition and
are keyed by organization and unit. No presentation state is written to disk.
Phone rows use the pane's width; from 720 dp the tree occupies 360 dp, ready for the
unit page beside it. Selection passes the actual org and unit to the host.

This slice contains unit rows only. Member rows, their states and talk actions,
unit pages/tabs, and the shell are subsequent slices; no empty tab is drawn. The
tree walks unit parents, never member `reportsTo`. Any later member view that
walks `reportsTo` must stop at an already seen member. The tree's structural tests
cover 100 levels, 300 children, and 100 generated trees of up to 100 units.
The shared-word check includes the organization catalog.


## Who may write to a team's agents

The State tab of a team has the card 「エージェントに書けるブラウザやアプリ」 (the web's; `docs/protocol.md`,
"Who may write, from the owner's client"), above the agents and the flow.

- **Who is offered it.** Only the owner's session toward a node that lists `talkCustodyChanges`, only for an
  org that node holds the root key of, and only on a unit that is a team. A guest, another org, another node and
  a node that says no get no card.
- **What it draws.** What the chart says the org says: nothing yet, hardware only, or browsers too; a custody of
  a later release is left out. With browsers not let in, the caution of a browser on an agent's machine and
  「ブラウザからも書けるようにする」; with them let in, 「ハードウェアだけにする」. The setting is the chart's
  until a signed version is read, never the one asked for.
- **What waits.** While a change of this team is held for the root key there is no button: the card says what it
  does once signed and that it is under 「署名が必要」 in the inbox. When it stops waiting, and when the root key
  signed at once, the org chart is read again.
- **Reads and refusals.** What waits is read only while the tab is shown. A read that fails says so with a way to
  try again; a later one that fails keeps what was answered. A busy node (503) is said to be busy; a 403 or a
  404 locks the button.

The request is `POST /api/orgs/<org>/teams/<team>/talk-custody`, a line of the write routes. What is common to
the owner's org changes (who may ask, what an answer comes to, and that a request whose admission ended on the
way is not known) is in `organization/changes` of the client and `admittedChange` of the app.

## Project progress reads

`ProjectProgressReads` reads how far each project of one org moved in the last 24 hours
(`GET /api/orgs/<org>/progress/projects`, docs/protocol.md "Progress by project"), from the
admitted home node only, for the owner. A guest, a node that does not list `projectProgress`
and an org the account does not have are `Denied` without a request. A 403 or 404 is `Denied`
too and is not asked again for that org in this session; another org is still read. Other
failures carry only a fixed failure kind, never the node's text, and may be read again.

The answer is checked whole before any of it is drawn, as the web checks it: rising windows
of at most a week, one count for each window from 0 to 5,000 and at least one item for each
listed project, each project once, wire timestamps, team ids and a printable epic reference,
which is kept as the node wrote it so that it joins with the tickets. Anything else fails the
read. A project the answer does not list moved in no window. `unavailable` and `cut` keep the
team ids; the node's reasons are not kept, since no screen says them.

## Funding reads

`FundingReads` reads the owner's funding for the Budget tab from the admitted home node only
(docs/protocol.md "The owner's view: `GET /api/funding`" and "Progress"): the funding overview
and the home node's thresholds of `GET /api/orgs/<org>/progress?days=7` (capability
`orgProgress`). The route is the owner's alone (the node answers anyone else 403), so its refusal
is also the answer to whether there is funding to show, and no other route is asked for that. A
guest is not asked, nor is an org the account does not have; a 403 or 404 is `Denied` and the org
is not asked again in this session. Other failures carry only a fixed failure kind and may be read
again. The read goes through the admission boundary (`AdmittedFunding`,
spec/android-organization-reads).

Each answer is checked whole before any of it is drawn, as the web's `readBudgetFunding` checks
it: every node is listed once by origin and exactly one is the home node; a node is `read` with
its sources, `notShown`, `notOffered` with the release it names, or `unreachable` with a reason
(not kept: no screen says it); each source is listed once, of kind `subscription` or `apiKey`,
with at most one window of each name and that name's length; a use is a whole percent up to 1000,
a forecast the node's own status, and a time a wire timestamp; a threshold is a whole percent from
1 to 100, once for each source. Labels, ids and the sources another node reports the same account
as are kept as the node gave them; a screen makes them printable. Anything else fails the read.

## Budget reads

`BudgetReads` reads this week's spend against the weekly budgets from the admitted home node
only (docs/protocol.md "Budget" and "Units' budgets"): one team's (`team`, `GET
/api/orgs/<org>/teams/<team>/budget`, capability `budget`) and every unit's (`units`, `GET
/api/orgs/<org>/budget`, capability `unitBudgets`). Both are org readers' reads, not the owner's
alone. A guest, a node without the route's capability and an org the account does not have are
`Denied` without a request. A 403 or 404 is `Denied` and that route is not asked again for that
org (and team) in this session; the other route, org and team are still read. Other failures
carry only a fixed failure kind and may be read again. Both go through the admission boundary
(`AdmittedBudgets`, spec/android-organization-reads).

Each answer is checked whole before any of it is drawn, as the web checks it. The node works out
the week, the states, the sums and the exceeded split, and the reader keeps them as given: a
spend is a finite number of at least 0, a budget a whole number up to 2^53 - 1, a week a real
`YYYY-MM-DD` date, a state one of `ok`, `warning`, `over`, and `partial` and `exceeded` only
ever `true`. A missing budget stays missing, never $0. A unit row has a state exactly when it has
a budget, `exceeded` exactly when the node gave more than the budget, and the org's row names no
unit and gives nothing. Each unit is listed once, under the asked org. Anything else fails the
read.

## Budget tab

A unit page's 予算 tab draws the budget reads as the web's does, in four parts.

- **This week's spend.** Where the node reads units' budgets, the unit's own row: the spend since
  the week's first day, the weekly budget on a bar with its 100% mark, and what is left, or by how
  much it is over, with the over notice when the node says `over`. A partial spend says so and has
  no exact remainder. Without units' budgets, the spend of the unit's teams added up: only
  answers for one week are added, and a team whose spend was not read or is partial is named
  instead of being counted as $0. When the teams answered for different weeks there is no total:
  the teams named are those whose week differs from the week most teams answered for, or every
  team that answered when no week has more teams than another.
- **Allocation.** For a unit with units below it: each one's weekly budget within the unit's own,
  as a share of it, or not set. Budget given beyond the unit's budget is said, and nothing is
  stopped.
- **Breakdown.** What each unit below spent, and the unit's own team when it spent anything, as a
  share of the whole. There is no breakdown when the teams answered for different weeks.
- **Subscriptions.** For the nodes the unit's teams run on, in the order the node gives them (its
  own first, as "This node"): each node's state, and the weekly window of each of its
  subscriptions. On the home node's cards, the line to watch the node set, when the pace so far
  reaches it, and the time left to the reset. Another node's cards show usage and the reset only.
  A node that was not reached says so with a way to read again, never with an empty card; a node
  that does not share its usage, or whose release cannot share it, says that instead. Two cards of
  one account say each other's name. A reading taken before its window was reset shows no pace.
  A unit known to have spent nothing this week has no subscriptions part, as on the web.

Each part has its own loading place (no number in it), its own failure with a way to read again,
and its own quiet refusal: a refused part is left out and the others stay. The tab is there
unless the node refuses every part it would show (the teams' spend, the units' budgets or a
unit with nothing below it, and the owner's funding). The reads start when the unit page opens, so that the tab can
appear, and are read again every 30 seconds while the tab is the open one and the app is
started. A refusal or a sign-in failure ends that read.

## Project progress bars

The Projects view of a unit's Tasks tab draws the read as the web's bars: one bar per project
of its progress items over the windows, the oldest on the left, each as long as its share of
the longest bar, with the time of its last move, its waiting pull requests and an amber ring
once nothing moved for 3 hours. Touching a part of a bar picks that window and a ring picks
the stalled projects; the line above the bars says what the pick holds, and nothing is hidden.

The read goes through the same admission boundary as the other organization reads
(`AdmittedProjectProgress`, spec/android-organization-reads). It starts when the Projects view
is drawn, while the app is started, and is read again every 30 seconds. A refusal or a sign-in
failure ends the reads and the view shows the project rows as they are without progress. Until
the first answer the project names wait above a bar's place; a failed first read says so and
offers to read again, and is not read again until asked. A later failure keeps the bars the node
gave. A project of a team the node could not read says so instead of a bar, and the cut note
appears only when a cut team is one of the unit's.

## Goal tab

A unit page's 目標 tab (the web's Targets tab) draws the targets the chart carries, so its targets need no
read of their own: they have no loading place and no failure, and it is a tab of every unit page. For
each KPI that the unit or a unit above it has a target for, in the order the chart lists the KPIs,
a card gives the KPI's label, the unit's own target (the value in the KPI's unit and the deadline
as a day with its year) or that it has none, and, as a reference, the nearest target for that KPI
among the units above, with that unit's name. A unit does not inherit a target: a KPI that only a
unit above states a target for is listed with none of its own. A unit with no target of its own and
none above says it has none.

A value is written as the web writes it: money in its own currency with that currency's decimals
and never converted, a percent as a number of percent (41.5 is 41.5%, and 120 or -3 are shown as
they are), a ratio as a multiple, seconds as a span, and a count, or a unit this app does not know,
as a plain number. A currency code that is not one is shown as a plain number with the code beside it.

For the owner, whose numbers they are, each card also carries the latest number of its KPI and the
course of its last 90 days, from the read the Results tab makes (see Outcomes reads): the page reads
the numbers once and both tabs take them. A card says "Whole org" over the number (the numbers are the
org's, not the unit's), the number written as the Results tab writes it, the day it was entered, and
the same trend. While the numbers are read the cards hold bars and no number; a KPI with no number
says so; a KPI the answer carries no series for draws nothing. A node that refuses the numbers (not the
owner, or the org not its own) and a page with no source draw nothing and say nothing; a failed read is
said once above the cards and the cards hold no number. For the owner, whose numbers these are,
each card also ends with the two buttons of "Entering the owner's numbers" below.

### Setting a target

The owner sets, changes and takes out a unit's target from the tab (`docs/protocol.md`, "A target, from
the owner's client"). The app asks; it signs nothing. The node that holds the org's root key holds the
change (202) until the root key signs it, at `agency root-sign` or from the app's approval of a held
change, or signs it at once (200) when the root key asks for no presence.

- **Who is offered it.** Only the owner's session toward a node that lists `targetChanges`, and only for an
  org whose `isRoot` is true in `/api/me`. Nothing is offered until the tab's read has answered: `/api/me`
  read again (the owner of the root, and the held changes) and the org's definition (`GET /api/orgs/<org>`,
  for its KPIs, since the chart lists only the KPIs a target names). A guest, another org, a node that says
  no (403, 404) or an identity that no longer says the owner of the root get no button and no sentence; a
  first read that fails offers nothing, and a later one that fails keeps what the earlier one answered.
  The read is made again every 15 seconds while the tab is in front.
- **What it draws.** 「目標を決める」 beside the heading, while a KPI of the definition has no target on
  the unit and no change of it waits; 「編集」 on each card with the unit's own target, off while a change
  of that KPI waits. Either opens the sheet on the tab under the heading (not a window: back closes it):
  the KPI (chosen among those, or the card's), the value in its one form with the KPI's unit beside it, the
  deadline as `YYYY-MM-DD`, and 「変更を送る」, 「やめる」, and, for the own target, 「目標を外す」. A value
  that ends in 0 after the dot, a value in another form and a day the calendar does not have are said
  under their field, and the request is sent only for a complete draft that changes something.
- **What waits.** One line for each change of this unit's targets that the node holds, ruled at its left
  like a budget notice: what it asks, what the target stays until it is signed (the chart's target, or
  none), and that it is under 「署名が必要」 in the inbox. The change just asked for has its line at once,
  until a read lists it. The asked target is never drawn as made. When a change stops waiting (signed,
  refused, lapsed), and when the root key signed at once, the org chart is read again, and the old chart
  stays on screen until the new one is read.
- **A request that did not end in a change.** It is said in the sheet in the plugin writes' words, after
  「目標は変更されませんでした。」: the node's reason for a 400 or 409, its word for a 403, 404, 413 or 429,
  "not known" for one whose answer did not come (it may have been taken), and nothing is drawn as waiting.
  A 403 or 404 leaves the sheet's controls off.

The requests are two lines of the write routes (`POST /api/orgs/<org>/units/<unit>/targets` and
`…/targets/clear`), and each is checked before it is sent: the ids as path parts, the KPI id, the value
in the definition's one form and the day. A 202 is held by the handle it names and is never read as a
change made; a 200 is a change only for the org and the unit asked, with a version.

The words are the web's (`unitGoal` and `unitTargetEditor`), read by `android/tools/org-words.mjs`.

### Adding the first KPI

A target is set for a KPI, and KPIs are the org's. Where the definition, as the owner's read above answers
it, lists none, the tab says what a KPI and a target are, and the owner adds the first one there
(`docs/protocol.md`, "A KPI, from the owner's client"). It is held for the root key or signed at once, as a
target is.

- **Who is offered it.** As for a target, toward a node that lists `kpiChanges`. 「組織の KPI を足す」 is
  drawn once `/api/me` has answered who waits and the owner of the root; a unit whose plugins show rules
  draws the rules alone.
- **The sheet.** The name (at most 80 characters), what it is measured in (%, 件, ドル, 秒; dollars are money
  in USD) and which way is better. The route also takes an id and a kind, which the owner is not asked for.
  The id is `kpi-` and 12 hex digits of a SHA-256 of the unit, the direction and the name, so the same KPI
  asked for twice is one held change, and one the definition already states is refused (409) instead of
  stated twice. The kind is `business` for dollars and `product` otherwise; no client shows it.
- **What waits.** One line for each new KPI that the node holds, by name, read every 15 seconds while the
  tab shows that the org has none. Once one is signed, the definition lists it and the tab offers a target.

The request is `POST /api/orgs/<org>/kpis`, a line of the write routes. A 200 is a change only for the org
and the KPI asked, with a version. These words are the app's own, after the approved mock.

## Outcomes reads

`Organizations.outcomes` reads the org's KPI numbers (`GET /api/orgs/<org>/outcomes?days=<days>`,
docs/protocol.md "Outcomes"), for 1 to 90 days. They are the owner's alone and stay on the owner's
node, so no capability is asked for: the node answers 403 (not the owner) or 404 (not the org's) and
the read says `Denied`, which is not asked again for that org in the session. A guest, an org of no
account and a days count outside 1 to 90 are not sent. The answer is checked whole as the web's
`readOutcomes` does: a number that is not a finite number, a list that is not a list, a day that is
not a day of the calendar, an answer for another org, or a KPI with no id or label refuses it; a
unit or a `goodWhen` the app does not know is kept as unknown, and a key that is null is absent.
Nothing is filled in: a day with no number stays a gap, never 0. `AdmittedOutcomes` puts it under
the same boundary as the other organization reads (`spec/android-organization-reads`).

## Entering the owner's numbers

`UnitPageReads.outcomeNumbers` (`OutcomeNumbers`) lists and enters the numbers of a KPI. The owner's
alone, as the reads above are: the node answers anyone else 403 and a guest or an org of no account is
not sent. The buttons of a card (「履歴を見る」, 「数値を入れる」) are there only when the numbers' own
reading answered with that KPI, so a refusal, a failure and a reading still going show none.

- **The write** is `POST /api/orgs/<org>/outcomes/observations`, the account's session write (the
  write token read first, asked again once for the node's refusal of a stale one), not a decision a
  device signs. Its body is the KPI, the day and the number and no other member: the node sets who
  entered it and when, and a note and a connector are not sent. The number is written as the decimal
  that was typed, never through a floating-point number (`1.0E7`). The route is in `WRITE_ROUTES`.
- **An entry is not repeatable**: a second one for the day is another entry (it wins in every
  reading, and the first stays in the history). So a write whose answer did not come, or came as
  another KPI, day or number than was asked, is `NotKnown`, never a failure and never done, and the
  app never sends it again by itself. One entry is under way at a time; the save button is disabled
  while it is, so a double tap makes one entry. After an entry that may have gone out (saved or not
  known) the page reads the numbers again, and the history, when it is open.
- **What is typed** is checked as the node checks it before it is sent (`checkNumber`): a day not
  more than one day ahead of the node's today (the `until` of its numbers, never the phone's clock)
  and not older than ten years, which is also all the date picker offers; a number of digits, a sign
  and a point, at most 1e15 in size. The node still decides. Nothing typed is kept when the form is
  left, and the number is cleared once the node has saved it.
- **The history** (`GET …/outcomes/observations?kpi=<id>&limit=100`) is read once it is unfolded:
  newest first, an entry a later one for its day replaced is greyed and marked, not hidden. Each
  entry must be of the KPI asked for, and a list longer than the limit refuses the answer.
- **What is said** is the web's words (`outcomes.enter`, `outcomes.history`): a full measure (409) and
  a non-owner (403) in the form's own words, the node's reason for a 400, the status's sentence for
  any other refusal, and that it is not known whether it took effect.

## Results tab

A unit page's 成果 tab (the web's Results tab) draws the org's KPI numbers: they are the org's, and a
unit does not filter them. The tab is there from the start of the page and goes when the node
refuses the numbers (403, 404) or there is no source; a read that is still going or failed keeps it,
with bars in the place of the numbers while it goes, and the failure with a retry. The numbers are read when the
page starts and again each time the app comes to the front, not polled.

Each KPI has a card: its label, which way is better when the node says so, its latest number in the
KPI's unit with its day, how it moved from the baseline (the number before the period) as the web
words it (rose or fell by a change in the unit, better or worse by `goodWhen`, or unchanged; a change
that is written as 0 in the unit is no movement), and its trend over the days of the period: a line
with a zero floor, a gap for a day with no number, a marker on each day that has a number (the last one larger), and the number of a
day read out by touching or dragging over the plot. A KPI with a number below zero is listed instead
of drawn, as on the web. A KPI with no number says so, with its last baseline when it has one, and an
org with no KPI says that. The words are the web's (`unitResults`, `outcomes`).

Not drawn: the outlook to the deadline that the mock shows. The web has neither it nor its words.
The figures are written as the targets' are, so a KPI's currency is its own in every language; a
change in a percent KPI is in points, the word of the language the app is in.

## Member page

A person's or an agent's page (the web's `PersonPage`) opens from the unit page: from an agent's row
on the 状態 tab and from the unit's head line. It has a way back to the unit it was opened from
(the web's `‹ unit`), and a member the chart does not have says so. It says the kind (a person or an
agent), the units they are in (their own, which is the main one when they are in more than one, and
every unit they head, with 兼務 for the others and 責任者 for a head; each opens that unit's page),
and what the protocol lets them do today, from the chart alone: an agent decides nothing, signs
nothing (it holds no key) and reads its own team; a person decides the requests addressed to them,
and the viewer's own page adds the org changes of the root key where the viewer's node holds it
(`isRoot` of the org in `/api/me`; a node that does not say it is not taken to hold it). Nothing in
the permissions is a setting. The words are the web's (`unitPerson`).

What an agent is doing now (the web's 「いまやっていること」): the state its team gives, as the kind line says it (a state is
drawn only when the team knows it, with since when unless the agent is not running), the team's one line about it, and its recent
activity: the messages it sent or was sent and what was added for it, under the name its team gives it (`AgentState.name`,
which the node joins through `agentParties`, never a match on labels), in the last 6 hours, newest first, at most 8. The
reads are the unit page's own, taken from the same `UnitPageReads.states`: the agent's team (`ChartMember.team`) is read every 10
seconds while the page is shown, and its activity from 6 hours back, and none of it runs while the app is in the background.
A team that has not answered shows a bar, never "nothing happened"; a team that cannot be read says so, for its state and for
its activity; a team that does not name the agent gives no state and no claim of an empty feed. The words are the web's (`unitPerson`).

A person's page says the same of a person, from the team of the person's unit (`ChartMember.team`): `UnitStates.people` reads the same
view as `agents` and joins a participant to a person only through the node's `personParties`, by exact name (a label, a lookalike name or a
participant called like a person is never matched). The one exception is the viewer: the team addresses them by a name of its own (`viewer` of
the answer), and that participant is the viewer's person when no entry names that participant and none names the viewer's person by another
participant; an answer with no `viewer`, or a read with no viewer person, has no exception. The viewer's own page says 「いまやっていること」 in the
second person. `personParties` and `viewer` are the node's word for a team it owns and the team node's word for a team on another node (the home
node filters `personParties` to persons the definition places in the team's unit, and does not filter `viewer`): the page shows what the team's
node says, not a fact the home node checked. A page of a person no team names says that the state is shown only when the team gives it, and a person under no
team reads nothing.

The tasks a member holds (the web's `HeldTasks`) come from the tickets of the org, the owner's alone (`UnitPageReads.tasks`, the read the
タスク tab uses; no new read): a task is the member's when its assignee is exactly the name their team gives them (`AgentState.name`, the node's join),
in that team's board and no other, so a name that differs in case or in a space is another name and the same name in another team is another member.
They are listed by project (in the order the node gave them, the tasks in no project last) in the states In progress, Waiting for release and Next, with the
count of the backlog as one line. A task and that line open the team's page on its タスク tab narrowed to that name. Where the node does not give the
tickets there is no section at all; until the tickets and the team are read there is a bar; a member no team names is said to have no tasks found, and a team
that could not be read, or whose board the tickets lack, is not said to hold nothing. The page knows one team of the member (`ChartMember.team`), so
what the web shows for a member named in several teams is the one team's here.

The viewer's own page also says what waits for their answer (the web's `WaitingOnYou`, 「あなた宛てのリクエスト」): `UnitStates.waiting` reads a
team's view, the same route as `agents`, and counts the requests the node lists as the viewer's to decide (`mine`) whose turn is the viewer's, the set the
inbox lists. The page asks each team of the org that has a node once when it opens and every 30 seconds while it is shown (four at a time, none in
the background), and says the count by team. A team that could not be read is named and what was read is said by team, never as a total; none is
said only once every team has answered. The view of the member's own team is also read by the state of the member (every 10 seconds); sharing one read of a
team's view across the pages is #3746. There is no link to the inbox yet: the shell gives the organization screen no way to open it.

Not here yet: the moves of those tasks and the pull requests of the member in the recent activity, the request that holds a member up on another
member's page, and a row of a member in the tree.

## Plugin reads and panels

`UnitPageReads.plugins` reads `GET /api/orgs/{org}/units/{unit}/plugins?lang=` through the admission, as the other owner-only reads. `lang` is `ja` or `en` (what the screen
speaks): a plugin built into the node words its parts for it, and any other word is refused before the network. A viewer who is not the owner (403) ends the asks for that
org for the session; a 404 (a node without plugins, or a unit its definition does not have) is the answer for that unit only; both hide the panels. A guest, or an org
the account does not list, is not asked.

The reader keeps what a screen draws and checks the rest: the org and unit are the ones asked, a plugin and a rule appear once, every text a plugin wrote is made printable,
and a state word this client does not know is a panel that cannot be read and a rule that is not known, never the good one. Only a current answer's parts are kept (the
same catalog as an explanation, at most 20 and 30,000 characters, without `mock`); parts that do not parse make that panel one that cannot be read and leave the
others. A text's `tone` and the `tones` of a table's cells are read for these parts only.

The 状態 tab draws, under the agents and the flow, one panel for each plugin, nearest attachment first: its name, 「プラグイン」, what it reads and how often, and for one
attached above the unit where it is attached; the rules it keeps in one line; and its body (the parts of a current answer, drawn as text with no link, `warn` amber and bold
and `good` green; a bar while the first read has not ended; "cannot be read" for any other state, a last good answer included). Nothing is drawn while the read is asked or for
a viewer who has none, as on the web; a read that failed says it cannot be read, and an answer that cannot be refreshed is replaced by that. The page asks when the tab is
shown and every 30 seconds while it is (the web's query polls every 30 seconds, `POLL_MS`), never in the background, and not again once the node says the sign-in
ended.

Not here yet: the plugin's own typed settings, the rules on the 目標 tab and the mark in the tree.

### Adding, setting and detaching a plugin

The owner has 「＋ プラグインを足す」 under the panels (the plugins the node lists that are on and need no typed setting, `GET /api/plugins`; one attached to the unit already cannot be
chosen), and on a panel attached to the unit itself 「設定」 (how often it is read, one hour or one day or the current value, and whether a broken rule marks the unit in the tree) and
「外す」. A panel attached above, and one whose attachment the node did not give back whole (`onBroken`, `limits` and `settings`), has neither.

These are the first PUT and DELETE of the Android client: `PUT|DELETE /api/orgs/{org}/units/{unit}/plugins/{plugin}`, plain writes of the account session (the write token of
`/api/session`, asked for again once for the node's own refusal of a stale one, and for no other 403), not signed envelopes. The transport sends a PUT or a DELETE to that one path
form only (three ids that are path parts, no query, no extra segment, no escape; the list of the writes it sends is `WRITE_ROUTES`), a PUT with a body and a DELETE with none, to the admitted origin, and follows no redirect: a 3xx is the
sign-in ending. A PUT attaches again, so what it does not send goes back to its default: an add sends `{}` and only for a plugin that is not attached to the unit, by the panels shown, by
the panels read again just before sending and by the node's list; a save sends the interval and the mark with the rest of the attachment exactly as the panel gave it, and only if a read
just before sending still has all of that as the sheet was opened on it. A write is one at a time, and a write whose answer did not come (a cut connection, a timeout, an admission that
changed while it was out, a 5xx, a DELETE answered by anything but 204) is said to be not known, never failed and never done, and the panels are read again at once. A failure says the
screen's sentence and then, in the web's words, what the node answered; the node's reason is quoted with its quotation marks taken out and cut at 200 characters.

## Rules to keep and the mark in the tree

The 目標 tab, under the unit's targets, has 「守る決まり」: the rules of the unit's plugin panels (the nearest attachment first, each plugin's rules as it lists them), each with its label,
its plugin, where the plugin is attached when that is above the unit, the figures the node gave (「いま」 for the measure, 「上限」 for the limit of a maximum and 「下限」 for that of a minimum, none for a kind this client does not know, and that
there is no limit for a rule that is off), where it stands as the node says (kept, not kept, no limit set, not read: a word this client does not know is not read, never kept), and for a broken rule the first names that break it
with how many there are in all. The page reads the same panels as the 状態 tab (when either tab is shown, every 30 seconds, never in the background); nothing is drawn while they are asked, for a
viewer who has none or when the read failed. A figure is the node's decimal text in its unit and is never turned into another number, except that a span of 60 seconds or more is written in the unit
that reads best. A rule whose figures are not decimals, or whose names are more than ten or more than the count says, makes its panel one that cannot be read; the names are printable. A rule that is
not kept has a thin amber rule at its left and its word, so that it is not told by colour alone. What a save of a plugin's attachment sends back is the panel's `limits` (the owner's own caps) and never a
rule's `limit` (the one in force, a plugin's default included).

The org tree has an amber 「!」 beside a unit that has a rule that is not kept when the node says to mark it: `GET /api/orgs/{org}/plugins` (`UnitPageReads.marks`, through the admission, the owner's
alone), whose `marked` is the one thing that marks a unit: a count of broken rules marks nothing, and any word of `marked` but `true` is not a mark. The tree reads each org when it is shown and every 30
seconds while it is (never in the background). Marks are kept for the org they were read for, so the same unit id in another org is another unit; a later failure, refusal or end of the sign-in clears the
marks (an old 「!」 is never left as the current state); a refusal (403, 404) stops that org only and the end of the sign-in stops every org for good; an answer with more than 100 attachments is not an
answer and none of it marks a unit; and what is read under a source that was replaced is never shown. Nothing opens from the mark.

