//! The page where the app asks to be added, as the app opens it: the key in the platform's store, the book in a folder of the
//! app's own directory, and the node of the kept sign-in. Making the page opens and writes none of them: the store and the
//! book are first touched by the person's first press that asks (`StartsOnAsk`), and the sign-in is read then too.
//!
//! The app signs only with a provider whose qualification on the machine is recorded (`docs/desktop-signing.md`): the record is
//! read when the page would be made, and without one there is no store and no page. No machine is qualified yet, so the Windows
//! store is part of a build only with the `windows-device-key` feature, which no release turns on. With no page, the decide
//! box and the talk box say this app cannot sign.
use super::{
    Backend, NewBackend, PairView, Posts,
    starting::{NodeOf, StartsOnAsk},
};
use desktop_client::{
    ClientIdentity, NodeOrigin, ReadClient,
    signin::{KeptFor, StoredTransport, TokenKey, TokenStore},
};
use desktop_decide::{DeviceNode, Holds, KeyStore, QualifiedMachine, RawKey, read_machine_record};
use desktop_keybook::FileKeyBook;
use desktop_pairing::HttpDeviceNode;
use desktop_words::Words;
use gpui::{AppContext, Context, Entity, Window};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The folder of the key book, in the app's own directory.
const BOOK_FOLDER: &str = "keys";

/// The folder of the key book in `app_directory`.
pub fn book_folder(app_directory: &Path) -> PathBuf {
    app_directory.join(BOOK_FOLDER)
}

/// The node of the sign-in kept under `key`, made each time it is asked for: a sign-in that is no longer kept, or a store that
/// cannot be read, gives none, and the page says the person is signed out.
pub fn node_of_sign_in(
    origin: &NodeOrigin,
    store: &Arc<dyn TokenStore>,
    key: &TokenKey,
) -> NodeOf<HttpDeviceNode<StoredTransport>> {
    let (origin, store, key) = (origin.clone(), store.clone(), key.clone());
    Box::new(move || {
        let transport = StoredTransport::open(&origin, store.clone(), key.clone()).ok()??;
        let identity = ClientIdentity::current(env!("CARGO_PKG_VERSION"), None).ok()?;
        HttpDeviceNode::new(ReadClient::new(transport, identity)).ok()
    })
}

/// The backend of the page: the key of the pair is opened or made in `store`, named in the book in `book_folder`, at the first
/// press that asks. Nothing is opened or written here.
pub fn starting_backend<S, N>(
    store: S,
    book_folder: PathBuf,
    node_of: NodeOf<N>,
    holds: Holds,
) -> Box<dyn Backend>
where
    S: KeyStore + Send + 'static,
    S::Key: RawKey + Send + 'static,
    N: DeviceNode + KeptFor + Posts + Send + 'static,
{
    Box::new(StartsOnAsk::new(
        store,
        FileKeyBook::at(book_folder),
        node_of,
        holds,
    ))
}

/// The backends of a machine whose record at `record` says that `provider` is qualified on it, and none on any other: with no
/// record, one that cannot be read, or one with a check that did not pass, `backends` is not called and no store is made,
/// whatever the key itself would report.
pub fn on_qualified_machine(
    record: Option<&Path>,
    provider: &str,
    backends: impl FnOnce(QualifiedMachine) -> NewBackend,
) -> Option<NewBackend> {
    let machine = read_machine_record(record?, provider).ok()?;
    Some(backends(machine))
}

/// The page of the sign-in kept under `key`, on a build and a machine that may sign; none on any other.
pub fn pairing_page<V: 'static>(
    origin: &NodeOrigin,
    store: &Arc<dyn TokenStore>,
    key: &TokenKey,
    holds: &Holds,
    words: Words,
    window: &mut Window,
    cx: &mut Context<V>,
) -> Option<Entity<PairView>> {
    let (new_backend, system) = platform_backend(origin, store, key, holds)?;
    Some(cx.new(|cx| PairView::new(new_backend, system, words, window, cx)))
}

/// The Windows key store and the book in the app's directory, on a build with `windows-device-key` and a machine whose
/// qualification is recorded.
#[cfg(all(windows, feature = "windows-device-key"))]
fn platform_backend(
    origin: &NodeOrigin,
    store: &Arc<dyn TokenStore>,
    key: &TokenKey,
    holds: &Holds,
) -> Option<(NewBackend, desktop_words::PairingSystem)> {
    let book = book_folder(&crate::preferences::app_directory_of_this_machine()?);
    let (origin, store, key, holds) = (origin.clone(), store.clone(), key.clone(), holds.clone());
    let record = desktop_decide::machine_record_path(|name| std::env::var_os(name));
    let new_backend =
        on_qualified_machine(record.as_deref(), desktop_cng::PROVIDER_NAME, |machine| {
            Box::new(move || {
                starting_backend(
                    desktop_cng::CngStore::on(machine),
                    book.clone(),
                    node_of_sign_in(&origin, &store, &key),
                    holds.clone(),
                )
            })
        })?;
    Some((new_backend, desktop_words::PairingSystem::Windows))
}

/// No store this build may sign with: no page.
#[cfg(not(all(windows, feature = "windows-device-key")))]
fn platform_backend(
    _: &NodeOrigin,
    _: &Arc<dyn TokenStore>,
    _: &TokenKey,
    _: &Holds,
) -> Option<(NewBackend, desktop_words::PairingSystem)> {
    None
}
