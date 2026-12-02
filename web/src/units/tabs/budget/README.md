# Unit budget tab

`BudgetTab` accepts `{ org, chart, unit }`. The chart is already read by the unit
page. `useBudgetAccess({ org, chart, unit })` keeps the tab when any part is
readable, hides it when both are refused, and preserves a failed read's retry.
The unit shell can use this hook in its access slot. Spend and breakdown follow
the team-budget read for org readers; subscriptions follow the owner-only
`/api/funding` probe and the selected org's progress read. The parts use separate
failure regions, so an outage or refusal of one does not hide the other.
The tab's teams are the unit itself and every descendant with a team, using the
chart unit id as the team id. The lazy `TAB_VIEWS` entry opens it at
`/units/<unit>?org=<org>&tab=budget`; child breakdown links retain the budget tab.
The component quietly hides each refused part even after an earlier good read.

Each team's budget answer supplies the week and spend. Partial readings are
unknown, not zero. Known amounts may be added only within the same week; unread
teams stay named. Answers for different weeks have a separate notice naming the
teams; they are neither added nor described as unread. The child breakdown uses
that same total as every bar's frame.
A team's plan is not a budget assigned to a unit: unit budgets and allocation
remain outside this component until the node supplies them.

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
