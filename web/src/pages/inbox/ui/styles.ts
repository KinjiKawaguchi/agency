// The inbox's styles are part of the first stylesheet, though its script is fetched later. Its skeleton needs them before the page is here, and other screens
// use some of their rules. A stylesheet that came with the page would also come after the theme and so win over rules of the theme that it now gives way to.
// The order is the order of the rules in the first stylesheet, so this is the first import of the page's entry.
import '@/shared/sheet/sheet.css'
import '@/recovery/recovery.css'
import './request/item.css'
import '@/shared/skeleton.css'
import '@/shared/orgChip.css'
import '@/shared/teamFailed.css'
import './frame.css'
import './inbox.css'
import '@/shared/sidebar/sidebar.css'
import './desk.css'
import './layout.css'
