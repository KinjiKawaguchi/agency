# Unit tasks

The Tasks tab follows State in the unit page, matching the web's `UNIT_TABS`.
The home node's owner-only org tickets read is exposed as a separate `UnitTasks`
port. A guest, absent capability or a remembered org-specific 403/404 has no tab.
A failed read keeps the tab and offers the shared retry words. It does not show
an empty board or the node's raw error text.

Teams are the selected unit's subtree. A missing team is named, including a team
that is absent from both answer lists. A successful empty board and a unit with
no team use separate web words. Task groups follow the web's state order, then
its stable effective-priority ordering. The client never inherits priority from
a project. Projects count their actual children. Finished groups start folded;
each group adds 50 rows at a time. Filters use the answer's priority, assignee and
team-qualified project identities.

Rows are plain text until their destinations exist. This slice has no task or
project detail, board layout, create-task action, priority write or agent link.
There is no disabled control standing in for any of these destinations.

An admitted session and org own each read. The page makes one access read, then
only the selected Tasks tab refreshes at 30-second intervals while STARTED.
Refusal and sign-in failure stop that loop. Closing the page, backgrounding the
app or changing the session cancels publication of its in-flight result. Nothing
is stored. The shared org read TLA model covers the before/after admission guards;
Compose tests cover cancellation and tab access.

`android/tools/org-words.mjs` binds all displayed words to the web catalog.
Captures cover phone and wide, light and dark, ready, partial, pending, failed,
empty and projects. Tests pin the read boundary, admission, subtree selection,
filters, paging, missing states and absence of controls for unbuilt destinations.
