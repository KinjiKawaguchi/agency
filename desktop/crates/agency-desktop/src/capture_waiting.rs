//! The start of hosted captures that shows the page that asks to be added while its request waits: `--capture-waiting one|two`,
//! for one org waited for and for two.
//!
//! It is in the build of the `capture-fixtures` feature alone, as `capture_ended` is: the keys are made at the start and are
//! only in memory, the orgs are made up, no node is asked, and nothing is written.
use crate::capture_ended::{ACCOUNT, NODE};
use crate::capture_fixtures::throwaway;
use crate::launch::{Options, USAGE};
use crate::pair::{PairView, capture::NoNode};
use agency_proto::{Id, PublicKey};
use desktop_decide::{Awaited, KeyScope, ListedOrg, Listing, Pairing};
use desktop_inbox::AccountKey;
use desktop_pairing::Screen;
use desktop_words::{PairingSystem, Words};
use gpui::{App, Entity, Window, prelude::*};
use std::{ffi::OsString, process::ExitCode};

pub const FLAG: &str = "--capture-waiting";

/// How many orgs the page waits for.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Orgs {
    One,
    Two,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Start {
    orgs: Orgs,
    words: Words,
    is_dark: Option<bool>,
}

/// What `args` ask for when they begin with the flag, and nothing when they do not.
pub fn start_of(args: &[OsString]) -> Result<Option<Start>, &'static str> {
    let Some((_, rest)) = args.split_first().filter(|(flag, _)| *flag == FLAG) else {
        return Ok(None);
    };
    let [orgs, options @ ..] = rest else {
        return Err(USAGE);
    };
    let orgs = match orgs.to_str() {
        Some("one") => Orgs::One,
        Some("two") => Orgs::Two,
        _ => return Err(USAGE),
    };
    let chosen = Options::read(options, false)?;
    Ok(Some(Start {
        orgs,
        words: chosen.words.unwrap_or(Words::English),
        is_dark: chosen.is_dark,
    }))
}

/// Opens the window with the page of `start`, or ends the process with status 1 when it cannot.
pub fn run(start: Start) -> ExitCode {
    crate::capture_ended::open(start.is_dark, move |window, cx| {
        page(&start, window, cx).map(Into::into)
    })
}

/// What the node's list says and what is waited for, where the account's orgs list the key `old`. With one org the app signs
/// with no key, so that org would do; with two it signs as `old`, which each of them has to replace.
fn listed(orgs: Orgs, old: &PublicKey) -> Option<(Listing, Awaited)> {
    let org = |name: &str| {
        Id::parse(name).ok().map(|org| ListedOrg {
            org,
            keys: vec![old.clone()],
            labels: vec!["Laptop".to_owned()],
        })
    };
    let (names, awaited): (&[&str], _) = match orgs {
        Orgs::One => (&["acme"], Awaited::AnyOrg),
        Orgs::Two => (
            &["acme", "lab"],
            Awaited::Replacing {
                signing: old.device_id(),
            },
        ),
    };
    let listing = Listing {
        orgs: names.iter().map(|name| org(name)).collect::<Option<_>>()?,
        ..Listing::default()
    };
    Some((listing, awaited))
}

/// The page that asks to be added, while its request waits; none when the system gives no randomness for a key.
fn page(start: &Start, window: &mut Window, cx: &mut App) -> Option<Entity<PairView>> {
    let account = AccountKey::new(NODE, ACCOUNT).ok()?;
    let ((signer, _), (old, _)) = (throwaway(&account)?, throwaway(&account)?);
    let (listing, awaited) = listed(start.orgs, &old.key)?;
    let scope = KeyScope::of_sign_in(NODE, ACCOUNT).ok()?;
    let waiting = Screen::Waiting {
        pairing: Box::new(Pairing::waiting_for_captures(scope, signer.key, listing)),
    };
    let words = start.words;
    let view = cx.new(|cx| {
        let new_backend = Box::new(|| Box::new(NoNode) as Box<dyn crate::pair::Backend>);
        PairView::new(new_backend, PairingSystem::Linux, words, window, cx)
    });
    view.update(cx, |view, cx| view.show_waiting(waiting, awaited, cx));
    Some(view)
}

#[cfg(test)]
#[path = "capture_waiting_tests.rs"]
mod tests;
