//! A platform with a store in memory, so that what crosses the bridge can be seen, and the addresses it was asked
//! to open.
use super::bridge::{Platform, Stored};
use gpui::{App, Task};
use std::{cell::RefCell, collections::HashMap, rc::Rc};

/// Entries by name: the user name and the secret.
type Entries = HashMap<String, (String, Vec<u8>)>;

#[derive(Clone, Default)]
pub struct Fake {
    pub kept: Rc<RefCell<Entries>>,
    pub opened: Rc<RefCell<Vec<String>>>,
    pub is_failing: Rc<RefCell<bool>>,
}

impl Fake {
    /// What a sign-in as `account` on the node leaves in the store.
    pub fn keeping(origin: &str, account: &str, token: &str) -> Self {
        let fake = Self::default();
        let mut kept = fake.kept.borrow_mut();
        kept.insert(
            format!("agency-desktop-token:{origin}#{account}"),
            (account.to_owned(), token.as_bytes().to_vec()),
        );
        kept.insert(
            format!("agency-desktop-account:{origin}"),
            ("agency-desktop".to_owned(), account.as_bytes().to_vec()),
        );
        drop(kept);
        fake
    }
}

impl Platform for Fake {
    fn read(&self, _: &mut App, name: &str) -> Task<Stored> {
        if *self.is_failing.borrow() {
            return Task::ready(Err(anyhow::anyhow!("the store failed")));
        }
        Task::ready(Ok(self.kept.borrow().get(name).cloned()))
    }

    fn write(
        &self,
        _: &mut App,
        name: &str,
        user: &str,
        secret: &[u8],
    ) -> Task<anyhow::Result<()>> {
        if *self.is_failing.borrow() {
            return Task::ready(Err(anyhow::anyhow!("the store failed")));
        }
        self.kept
            .borrow_mut()
            .insert(name.to_owned(), (user.to_owned(), secret.to_vec()));
        Task::ready(Ok(()))
    }

    fn delete(&self, _: &mut App, name: &str) -> Task<anyhow::Result<()>> {
        self.kept.borrow_mut().remove(name);
        Task::ready(Ok(()))
    }

    fn open(&self, _: &mut App, url: &str) {
        self.opened.borrow_mut().push(url.to_owned());
    }
}
