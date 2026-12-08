use crate::Access;

/// The places the app's rail leads to.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Page {
    Inbox,
    Talk,
}

/// The entries of the rail, in their order. The inbox is always there. Talk is there once the node has said it has talk
/// for the account, and also while the first read failed (the node did not answer): a node that is down does not take the
/// page from the owner, and the page is where the failure is told and the read is made again. While the first read has
/// not answered, and for a node that has none (or does not take the account for its owner), it is not drawn, so that the
/// rail never says that talk exists where the node has said it does not.
pub fn pages(access: &Access<'_>) -> Vec<Page> {
    match access {
        Access::Available(_) | Access::Unknown(_) => vec![Page::Inbox, Page::Talk],
        Access::Loading | Access::None => vec![Page::Inbox],
    }
}
