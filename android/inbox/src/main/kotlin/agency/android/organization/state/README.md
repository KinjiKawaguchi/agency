# Unit State page

The unit name opens this page in the same change that supplies its State tab.
The fold control remains separate. Phones return to the tree with the Units
button or Android Back; wide windows keep the tree beside the page. Unbuilt tabs do not exist in
the tab row. The page and State words come from the web catalogs, checked by
`android/tools/org-words.mjs`.

`UnitStates` reads team snapshots and activity from the admitted home node. The
node's `agentParties` map, scoped to the member's team, joins runtime names to org
agent ids. Names and labels never decide the join. Only teams in the selected
unit's subtree are read. A bounded visit set also protects direct chart callers
from cyclic or duplicate units.

The first activity window is one hour. Reads repeat every ten seconds while the
page is visible and the app is started. The next window overlaps by one second;
event ids deduplicate per team. Each round takes at most five pages; the newest
1,000 events per team are retained, with the newest 40 drawn across teams. Unknown
event kinds are omitted but still advance the cursor. An unsupported activity
route is checked every minute; a refused route stops for the session. A transient
failure keeps the events already read and names the unread team. Neither a
pending nor an unreadable feed claims that nothing happened.

The host wraps both reads in the same admission boundary as the organization
chart. Replacing the delegate, even under the same lease, rejects old reads and
starts a new source. Leaving the page or replacing the source cancels publication
of in-flight results. None of the state or activity data is stored on disk.

Agent rows are read-only. The conversation control is added with its agent
destination, so this page never offers a control that cannot open its screen.
