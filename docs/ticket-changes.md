# Changing a task's status and assignee from the app

Design for agency#5607. The node takes the two decisions and hands them to the team's runtime, as `docs/protocol.md` says. The harness's two ops and the app's screens are not built yet.

The owner of a team changes a task's status and assignee from the app (the agent's page of agency#3931), as they set its priority today: a signed decision that the team's node checks and the team's runtime applies to the board. This page says the decisions, who may make them, how the board is changed, and what happens when a task is taken from the agent that holds it.

## The decisions

Two new envelope kinds, one for each field, signed and carried as `prioritize` is (the signed text `agency/v1/envelope`, a device signature, expiry, replay check, outbox, decision log, audit line).

| Kind | `target` | `payload.choice` |
| --- | --- | --- |
| `setStatus` | the ticket's `statusWith` | `backlog`, `next`, `inProgress`, `release` or `done` |
| `assign` | the ticket's `assignWith` | a name from the team's `assignees`, or left out for no one |

`payload.text` is empty in both. A name is 1 to 200 characters with no character `is_hidden_char` names; the runtime refuses one it did not list. `assignees` holds at most 100 names, and `Tickets::check` refuses more, or a name that breaks this rule.

Both also carry `payload.seen`, the task as the signer saw it: `{ "status": <WorkStatus>, "assignee"?: <name> }`. A decision is applied only while the board still says that. This is what keeps taking a task from its holder from happening unseen: an app that shows "Next, alice" cannot, by a decision that arrives an hour later, take a task that alice has started meanwhile. A decision that asks for what the board already says is applied as it is, and a retry of a decision that stopped between its two writes finishes it (see below); otherwise a board that differs from `seen` refuses it, and the owner looks again and decides again.

A runtime keeps the `id` of each `setStatus` and `assign` it completed for 7 days and 5 minutes, as with `createTicket`: the same `id` again answers `{}` and writes nothing, so that a decision that was applied and whose answer was lost does not show as refused after the board has moved on. One case still does: when a newer decision of the same kind was applied before the first is sent again, the node refuses the first as it refuses any older decision, and the board is right.

The team's node also keeps the order rule of `prioritize`, for each team, `target` and kind: a decision whose `at` is not later than the last applied one is refused. `seen` alone would let an old decision through after the task went from one state to another and back.

One decision changes one field. Giving an In Progress task to another agent is one `assign`; the status follows by the rule below, not by a second decision.

## Who may

Only the team's owner, the member the team's node names as `owner`, as for `prioritize` and `createTicket`. Anyone else is refused (403) with the same words whoever they are and nothing about the task. The check is on the team's node; a client offers the change only where the ticket has `statusWith` or `assignWith`.

An agent that the root delegated the team's unit keeps `moveTicket` as it is (agency#4632). It does not sign these decisions, and they give it nothing. Who heads a unit decides nothing (agency#674).

A task of another team that the agent's page shows (a parent, say) is changed by that team's owner: the decision goes to the task's team.

## The protocol

- `tickets`: a ticket has `statusWith` and `assignWith` under the rule of `prioritizeWith`: the runtime gives each only while it lists the op and can write that field for that ticket, and a client never derives it. The answer has `assignees`, the names the board can take and the team may give work to. A ticket session's agent is not one of them: a task goes to a ticket session by having no assignee and being ready, as today.
- `about`: the capabilities `setStatus` and `assign`, used as `prioritize` is, so that no client signs for a node that cannot take the kind. For a team on another node that does not list one, the home node leaves out that `statusWith` or `assignWith` and names the team in `statusUnavailable` or `assignUnavailable`, as `prioritizeUnavailable` does for priority.
- `agency-runtime/1`: two optional ops. A new name, not a change of `moveTicket`, so that a runtime without the hand-over rule below is never asked.

| op | input | result |
| --- | --- | --- |
| `setStatus` | `"id"`, `"target"`, `"status"`, `"seen"`, `"by"`, `"byParticipant"?` | `{}` |
| `assign` | `"id"`, `"target"`, `"assignee"?`, `"seen"`, `"by"`, `"byParticipant"?` | `{}` |

- Both join the calls that carry the node's proof (`nodeProof`): they change a team's work.
- A runtime refuses with 400 and one line that says why (the board differs from `seen`, a guard of the board, a name it did not list). A 400 is not retried, and the decision log shows it with the reason.
- After the runtime answers or fails, the node drops the tickets and the view it kept and reads both again, so that the tickets answer and the work answer show the change.

## How the harness applies them

The harness reads the board at that moment (its copy may be minutes old), compares the item with `seen`, and writes with its own login, then patches the copies, as `prioritize` does. It keeps the board's own rules:

- A task in no one's hands cannot be In Progress (`setStatus` to `inProgress` with no assignee is refused).
- `inProgress` also passes the guard that `scrum board take` passes (the In Progress limit, a blocked task).
- Assigning an In Progress task to another agent, or to no one, sets it to Next first. In Progress says that the assignee is working on it, which the new one has not begun; the new one takes it as any task in Next. The status is written first, so that a stop between the two writes leaves the old holder with a task in Next. A retry knows that it had begun by a record the runtime keeps under the decision's `id` from before the first write, apart from the notice below, which a task that no agent of the team holds does not have. It writes the assignee only while the board says what the first write left: Next, with the old holder still its assignee. If the board says anything else than that or what the decision asks, the retry is refused like any other decision that differs from `seen`, so that no one who got the task in between loses it unseen.

## Taking a task from its holder

A task is **taken** from an agent when a change that is not its own gives the task to someone else or to no one, or moves it out of In Progress. It is the same rule whether the change is the owner's decision or a `moveTicket` of a delegated agent. A change made on the board itself is not covered: the harness does not learn who made it. Where the board shows one assignee for all of a team's ticket sessions, the old holder is the ticket session on record for the task.

**What the harness does**, in the order that survives a stop at any point (the decision's `id` names the notice, so a retry completes what is missing and tells no one twice of one taking, except as said below of a decision that was not completed; where the board says `seen` again the task is being taken anew, and the notice is held again; a `moveTicket` has no `id`, so the harness names its notice anew for each call):

1. Writes the notice, held back. A refusal of a retry releases one that an earlier try held to the old holder and the lead, with what the board says now. A name the board did not keep, for a task that nothing had moved, drops it.
2. Writes the board.
3. Releases the notice to the old holder, the new holder and the team's lead.

A change that stops halfway and is not tried again still tells: a refresh looks at each held notice on a read of the board made 10 minutes or more after it was held (later than a call can still be writing), drops it while the board still says `seen` (nothing was changed), and otherwise releases it to the old holder and the lead, with what the board says now, or that the task left the board. It leaves the notice of a decision that is being tried. A retry that comes later still finishes the change, under the rule above, and tells the new holder. Whoever was told that the decision was not completed is told again when it is completed, or when the board says something else: the old holder, then, to stop.

**How the agent learns it.** The notice goes to the harness's mailbox, which a member's session reads at its start, at each prompt and after each tool call, and which the member's watch reads while the member is idle. It says the task, its status and assignee now, that the owner decided it (or which agent moved it), and no words of the task or of the decision. Where the decision was not completed, so that what the board says may be another's work, it says so instead, and a holder whose name is still on the task is asked to check it rather than to stop. A notice of this kind does not expire: a member whose session is off reads it when it next starts. The mailbox today serves the team's members and needs its `mergeNotice` section; these notices need none, and reach a ticket session by its name as well.

To the old holder it says: stop work on the task, commit what is worth keeping, push the branch, and leave a comment on the task that names the branch and what is left. To the new holder it says to read the task's comments and branch before starting.

**Partial work is never removed by the harness**, whatever the holder does. A worktree with work that is not pushed is kept and named, as today.

**A ticket session** that loses its task is told in the same way. A refresh asks it to exit (a new end reason, `taken`) 15 minutes after it read the notice, or an hour after the release when it never did. Its worktree is kept or removed by the rule every ended session follows, and M-TICKET-WORKTREE tells the lead of one with work left in it.

**A holder that does not answer** (no session, or a notice unread after 30 minutes): the lead gets a finding that names the task and the old holder, and, for a ticket session, its worktree. The lead decides who saves the work. The harness does not know which worktree of a member holds a task's work, so for a member it names none.

## When the new holder gets the task

At once: the board changes when the decision arrives, the old holder is told, and it saves its own work. The owner chose this.

What it costs: a new holder that starts before the old one has pushed may redo some of the work, and a holder that never reads the notice leaves its work on its machine until the lead picks it up.

Also considered:

| | What happens | Why not |
| --- | --- | --- |
| After the holder lets go | The harness records the change as pending, tells the holder, and writes the board when the holder has pushed and released the task, or after 30 minutes. | A new state that the runtime keeps and every app shows, a second decision can arrive while one is pending, and the owner's change is not seen on the board for up to 30 minutes. In return no two agents would hold the task at once. |
| The harness saves the work | Before the board changes, the harness commits the holder's worktree and pushes it. | Publishes files that no one looked at, a secret or a private note included, which on a public repository cannot be taken back. It commits under an identity that did not write them, and it must guess which worktree belongs to the task. |

## What the app shows

Before signing, the confirmation says what is signed, and, when the task is In Progress, who holds it and that they will be told to stop. The words and the screens are agreed with the owner on a mock before the clients are built (agency#3931).

The agent's page offers a change for each task that the org's tickets answer has, with its `statusWith`, `assignWith` and `prioritizeWith`. A parent that is not in that answer is shown and not changed. agency#5606 gives parents their status, priority and assignee for showing; it needs no target for this design.

## Proof and tests

- `agency-proto`: the shape of each kind, with a property test over `choice` and `seen`, and vectors for one envelope of each kind.
- Node: each decision over the client API changes the board of the memory runtime; a completed `id` sent again writes nothing; one from a member who is not the owner is refused; a copy, an older `at`, and a board that differs from `seen` are refused. Each check is verified by removing its line.
- Harness: the old holder, the new holder and the lead are told when an In Progress task is given to another; a stop between each two steps, then a retry, ends with one notice each; a retry after the task went to a third agent is refused and leaves it there; a change that stops after its first write and is never retried still tells the old holder and the lead; a worktree with unpushed work survives the end of its ticket session.

## Order of work

1. `agency`: the kinds, the fields of `tickets`, the node, the protocol, `docs/data.md` (the node keeps the order rule in a file) and the memory runtime.
2. `scrum-harness`: the two ops and the notice.
3. `scrum-harness`: the end of a ticket session that lost its task.
4. Web, iOS and Mac, and Android, after the mock.
