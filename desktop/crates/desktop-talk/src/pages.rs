use crate::Access;

/// The places the app's rail leads to.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Page {
    Inbox,
    Talk,
}

/// The entries of the rail, in their order. The inbox is always there. Talk is there only when the node has said it
/// has talk for the account: while that is not known, and for a node that has none, it is not drawn, so that a
/// rail never gains or loses an entry the person had begun to use, and never says that talk exists where it does not.
pub fn pages(access: &Access<'_>) -> Vec<Page> {
    match access {
        Access::Available(_) => vec![Page::Inbox, Page::Talk],
        Access::Loading | Access::None | Access::Unknown(_) => vec![Page::Inbox],
    }
}
