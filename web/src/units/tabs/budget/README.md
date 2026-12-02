# Unit budget tab

`BudgetTab` accepts `{ org, chart, unit }`. The chart is already read by the unit
page. Its teams are the unit itself and every descendant with a team, using the
chart unit id as the team id. The tab registration follows the unit-page shell.

Each team's budget answer supplies the week and spend. Partial readings are
unknown, not zero. Known amounts may be added only within the same week; unread
teams stay named. The child breakdown uses that same total as every bar's frame.
A team's plan is not a budget assigned to a unit: unit budgets and allocation
remain outside this component until the node supplies them.

Subscriptions come from the owner-only progress answer's funding overview. Only
nodes running teams in this subtree are shown. Thresholds belong only to the home
node, even when another node has a source with the same id. Other nodes have no
threshold line. No tool name is inferred. A refused funding read leaves the known
spend visible; unread nodes and missing usage never become empty usage or zero.
The funding call and answer validator belong to the lazy tab, outside the initial
script. `api.calls` binds them to the existing authenticated transport; they do
not register in the shared client's feature list.

The component tests cover loading, unknown spend, zero, capability gates, partial
reads, refusal and retry. These captures use fictional data in a standalone host;
they do not claim to show the unit-page shell:

- [Very wide, light](../../../../review/unit-budget/very-wide-light.png) / [dark](../../../../review/unit-budget/very-wide-dark.png)
- [Wide, light](../../../../review/unit-budget/wide-light.png) / [dark](../../../../review/unit-budget/wide-dark.png)
- [Phone, light](../../../../review/unit-budget/phone-light.png) / [dark](../../../../review/unit-budget/phone-dark.png)
