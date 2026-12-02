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
`/units/<unit>?org=<org>&tab=budget`; child breakdown links retain the budget tab.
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
Allocation bars share max(cap, given), or given when uncapped; percentages use
the parent's cap. A zero cap has no defined percentage. An all-unset split shows
no numeric scale. A left-line excess notice tells without blocking. Each part
has its own loading, failure and quiet 403/404 handling, with no further polling
after refusal. The unset-budget sentence precedes spend. Partial unit spend is
marked incomplete and never has an exact remaining amount.
Set/edit actions follow the held, root-signed change API (#1679) in a later slice;
this read-only component never creates or signs a budget change.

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

Allocation captures use the real app and unit shell with fictional API answers:

- within: [phone light](../../../../review/unit-budget-allocation/within-phone-light.png), [phone dark](../../../../review/unit-budget-allocation/within-phone-dark.png), [wide light](../../../../review/unit-budget-allocation/within-wide-light.png), [wide dark](../../../../review/unit-budget-allocation/within-wide-dark.png).

- over: [phone light](../../../../review/unit-budget-allocation/over-phone-light.png), [phone dark](../../../../review/unit-budget-allocation/over-phone-dark.png), [wide light](../../../../review/unit-budget-allocation/over-wide-light.png), [wide dark](../../../../review/unit-budget-allocation/over-wide-dark.png).

- empty: [phone light](../../../../review/unit-budget-allocation/empty-phone-light.png), [phone dark](../../../../review/unit-budget-allocation/empty-phone-dark.png), [wide light](../../../../review/unit-budget-allocation/empty-wide-light.png), [wide dark](../../../../review/unit-budget-allocation/empty-wide-dark.png).

- uncapped: [phone light](../../../../review/unit-budget-allocation/uncapped-phone-light.png), [phone dark](../../../../review/unit-budget-allocation/uncapped-phone-dark.png), [wide light](../../../../review/unit-budget-allocation/uncapped-wide-light.png), [wide dark](../../../../review/unit-budget-allocation/uncapped-wide-dark.png).
