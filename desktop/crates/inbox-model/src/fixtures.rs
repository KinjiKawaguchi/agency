use crate::{Kind, Request};

pub fn requests() -> Vec<Request> {
    (0..60).map(request).collect()
}

fn request(index: usize) -> Request {
    let (org, team, author) = match index % 3 {
        0 => ("Acme", "Research", "Alice"),
        1 => ("Acme", "Operations", "Bob"),
        _ => ("Example", "Studio", "Charlie"),
    };
    let title = match index {
        0 => "Choose the next accessibility study",
        1 => "Which date works for the delivery review?",
        2 => "Add a signing app for the studio",
        3 => {
            "Choose how to compare the renewal proposals while keeping the current service available to every team through the transition"
        }
        _ => "Review the next step for the project",
    };
    Request {
        id: format!("request-{index}"),
        kind: Kind::ALL[index % 3],
        title: if index < 4 { title.into() } else { format!("{title} {}", index + 1) },
        body: "The team has compared the available choices. Please read the proposed next step before deciding.".into(),
        org: org.into(), team: team.into(), author: author.into(),
        posts: if index == 0 {
            (0..36).map(|i| if i == 35 { "The revised estimate includes captioning and 日本語 input checks.".into() }
                else { format!("Reply {}: the study schedule remains open for comments.", i + 1) }).collect()
        } else { vec!["The team has added a reply with the comparison.".into()] },
        new_reply: index.is_multiple_of(4),
    }
}
