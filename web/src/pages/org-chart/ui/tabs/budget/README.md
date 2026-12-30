# Unit budget tab

`BudgetTab` accepts `{ org, chart, unit }`. The chart is already read by the unit
page. `useBudgetAccess({ org, chart, unit })` keeps the tab when any part is
readable, hides it when every part is refused, and preserves a failed read's retry.
The unit shell can use this hook in its access slot. Spend and breakdown follow
the team-budget read for org readers; subscriptions follow the owner-only
`/api/funding` probe and the selected org's progress read. The parts use separate
failure regions, so an outage or refusal of one does not hide the other.
The tab's teams are the unit itself and every descendant with a team, using the
chart unit id as the team id. The lazy `TAB_VIEWS` entry opens it at
`/org/<org>/<unit>?tab=budget`; child breakdown links retain the budget tab.
The component quietly hides each refused part even after an earlier good read.

Each team's budget answer supplies the week and spend. Partial readings are
unknown, not zero. Known amounts may be added only within the same week; unread
teams stay named. Answers for different weeks have a separate notice naming the
teams; they are neither added nor described as unread. The child breakdown uses
that same total as every bar's frame.
The unit frame and allocation come from `GET /api/orgs/<org>/budget` when the node
lists `unitBudgets`. This route is available to org readers independently of
subscriptions. The answer reader loads after a successful read, keeping unused or refused
unit budgets out of the tab's initial download. Its checked reader preserves the node's week, spend state, partial
flag, given sum and excess flag. The chart selects direct children; a missing row
fails the region instead of becoming zero. A missing cap is distinct from $0.
The weekly heading's information button gives the start of the week when known.
The sum shows spend and cap together above one bar. Each child shows its own
spend against its own cap. The bars have no printed scale. A screen reader gets
both amounts and the meter value. An unset child has an empty track.
The node's spend state controls the bar colour. The breakdown shows the
unallocated amount beside its heading or a single warning for the excess.
Each part
has its own loading, failure and quiet 403/404 handling, with no further polling
after refusal. That no budget is set stands under the spend, on one line with the
button that sets one. Partial unit spend is
marked incomplete and never has an exact remaining amount. The node's `over`
state always shows a warning. It includes the excess only for a complete reading
and a positive difference that the formatter can display as nonzero. Unit amounts keep
fractional dollars, so $100.4 against $100 shows an excess of $0.4.

Subscriptions come from the owner-only progress answer's funding overview. Only
nodes running teams in this subtree are shown. Thresholds belong only to the home
node, even when another node has a source with the same id. Other nodes have no
threshold line. No tool name is inferred. A 403 or 404 hides the owner-only funding
region and stops its automatic reads;
known spend stays visible. A reported zero spend hides subscriptions; unavailable
spend does not stand in for zero or hide otherwise readable subscriptions. A denied team budget hides the budget region and stops
its polls too. Other funding failures offer retry; unread nodes and missing usage
never become empty usage or zero.
The funding call and answer validator belong to the lazy tab, outside the initial
script. `api.calls` binds them to the existing authenticated transport; they do
not register in the shared client's feature list.

The component tests cover loading, unknown spend, zero, capability gates, partial
reads, refusal and retry. An app routing test opens the registered tab and follows
a child breakdown while keeping the selected tab. These captures show the app and
unit-page shell with fictional data, at 1600, 1000 and 390 pixels:

- [Very wide, light](../../../../review/unit-budget/very-wide-light.png) / [dark](../../../../review/unit-budget/very-wide-dark.png)
- [Wide, light](../../../../review/unit-budget/wide-light.png) / [dark](../../../../review/unit-budget/wide-dark.png)
- [Phone, light](../../../../review/unit-budget/phone-light.png) / [dark](../../../../review/unit-budget/phone-dark.png)

- [Different weeks, phone, light](../../../../review/unit-budget/different-weeks-phone-light.png) / [dark](../../../../review/unit-budget/different-weeks-phone-dark.png)

Access examples in the same shell, with the permitted part only (the shared tab
visibility slot consumes `useBudgetAccess`):

- Org reader, wide [light](../../../../review/unit-budget-access/member-wide-light.png) / [dark](../../../../review/unit-budget-access/member-wide-dark.png), phone [light](../../../../review/unit-budget-access/member-phone-light.png) / [dark](../../../../review/unit-budget-access/member-phone-dark.png).
- Subscriptions only, wide [light](../../../../review/unit-budget-access/funding-wide-light.png) / [dark](../../../../review/unit-budget-access/funding-wide-dark.png), phone [light](../../../../review/unit-budget-access/funding-phone-light.png) / [dark](../../../../review/unit-budget-access/funding-phone-dark.png).

Allocation captures of the four states at phone and wide widths, in light and
dark themes, are attached to PR #1689.

The owner on the org's root node can ask to set, edit or remove a unit's budget
when the node advertises `unitBudgetChanges`. The editor and its words load only
for that reader. The sheet and write reader load when opened. Edit includes a
separate button to remove an existing budget. It sends only the clear request,
even when the amount field has changed. Both writes share the same pending and
refusal checks. The sheet validates
whole nonnegative dollars, shows the parent's current budget and the other
children's allocation, and permits an over-allocation. A refusal stays in the
sheet with the entered value. A 403 or 404 disables further submission there.
The writes use the shared transport's sign-in and write token, with no automatic
mutation retry. The response reader checks the org, unit, version and held handle.

A held answer changes no displayed budget: the card names the requested change
and current value, and reads `me.rootChanges` for completion (including after
reopening the page). These budget kinds appear in the inbox's Needs a signature
group using the node's description. When the held change leaves the list, or the
key signs at once, the budget and chart are read again. No notice claims a change
was made before the node answers it.

The accepted answer's `exceeded` units have a separate warning, including when
signed immediately. Its amounts describe the submitted value against the budget
snapshot used for that change; the current budget above remains unchanged while
waiting. The node chooses the units named in the warning. An unread unit or child
keeps its warning without invented amounts. These words match the allocation
notice, but load with the editor to avoid pulling the whole tab into its chunk.
