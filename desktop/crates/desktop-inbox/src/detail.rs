//! An opened item, as the web's open request says it (`web/src/pages/inbox/ui/request/InboxItem.tsx`, `Feed.tsx` and
//! `SignDetail.tsx`). Read-only: the box that decides comes with deciding.
use crate::{Content, Explanation, InboxData, ItemKey, Row};
use desktop_client::inbox::{Request, RootChange};

/// How many of the newest posts show before the older ones fold (the web's `SHOWN`).
pub const SHOWN_POSTS: usize = 6;

#[derive(Debug)]
pub enum Detail<'a> {
    Request(RequestDetail<'a>),
    RootChange(ChangeDetail<'a>),
}

/// Who wrote a post, as the open request names them.
#[derive(Debug, Eq, PartialEq)]
pub enum Poster {
    /// The owner's own post, known by `by` and never by the runtime's name for them.
    Viewer,
    /// The person's label in the request's team, or the name the post carries when the team has no such person.
    Named(String),
}

#[derive(Debug)]
pub struct PostLine<'a> {
    pub poster: Poster,
    /// The text of the option the post chose, or its key when the request has no such option.
    pub choice: Option<&'a str>,
    pub at: &'a str,
    pub text: &'a str,
}

#[derive(Debug)]
pub struct RequestDetail<'a> {
    pub row: &'a Row,
    pub request: &'a Request,
    /// The place tag: the team, with its org when the account has several.
    pub place: String,
    /// The people of the team the request keeps from going on.
    pub blocked: usize,
    /// The posts after the first explanation, the newest first.
    pub posts: Vec<PostLine<'a>>,
    /// What is drawn of the request's structured explanation; none when it has nothing to draw.
    pub explanation: Option<Box<Explanation>>,
}

#[derive(Debug)]
pub struct ChangeDetail<'a> {
    pub row: &'a Row,
    pub change: &'a RootChange,
}

impl RequestDetail<'_> {
    /// The posts to show and how many older ones are folded: the newest six, or all of them once unfolded.
    pub fn shown_posts(&self, is_unfolded: bool) -> (&[PostLine<'_>], usize) {
        let shown = if is_unfolded {
            self.posts.len()
        } else {
            self.posts.len().min(SHOWN_POSTS)
        };
        (&self.posts[..shown], self.posts.len() - shown)
    }

    /// Whether there are more posts than show at once, so that the way to the first explanation is offered.
    pub fn is_long(&self) -> bool {
        self.posts.len() > SHOWN_POSTS
    }
}

impl InboxData {
    /// What the item with this key says when opened, or `None` when this answer does not list it.
    pub fn detail(&self, key: &ItemKey) -> Option<Detail<'_>> {
        let row = self.rows().iter().find(|row| &row.key == key)?;
        Some(match &row.content {
            Content::Request(request) => Detail::Request(self.request_detail(row, request)?),
            Content::RootChange(change) => Detail::RootChange(ChangeDetail { row, change }),
        })
    }

    fn request_detail<'a>(
        &'a self,
        row: &'a Row,
        request: &'a Request,
    ) -> Option<RequestDetail<'a>> {
        let ItemKey::Request { team, .. } = &row.key else {
            return None;
        };
        let view = &self
            .snapshot()
            .teams()
            .iter()
            .find(|source| source.view.org == team.org.org && source.view.team == team.team)?
            .view;
        let label_of = |name: &str| {
            view.people
                .iter()
                .find(|person| person.id == name)
                .map(|person| person.label.as_str())
        };
        let viewer = team.org.account.id();
        let posts = request
            .thread
            .iter()
            .flatten()
            .rev()
            .map(|post| PostLine {
                poster: if post.by.as_deref() == Some(viewer) {
                    Poster::Viewer
                } else {
                    Poster::Named(label_of(&post.from).unwrap_or(&post.from).to_owned())
                },
                choice: post.choice.as_deref().map(|choice| {
                    request
                        .options
                        .iter()
                        .find(|option| option.key == choice)
                        .map_or(choice, |option| option.text.as_str())
                }),
                at: &post.at,
                text: &post.text,
            })
            .collect();
        let team_label = row.team_label.as_deref().unwrap_or_default();
        Some(RequestDetail {
            row,
            request,
            place: if self.snapshot().me().orgs.len() > 1 {
                format!("{} / {team_label}", row.org_label)
            } else {
                team_label.to_owned()
            },
            blocked: request
                .blocks
                .iter()
                .filter(|name| label_of(name).is_some())
                .count(),
            posts,
            explanation: request
                .explanation
                .as_ref()
                .and_then(Explanation::of)
                .map(Box::new),
        })
    }
}
