//! Device keys (docs/protocol.md, "Devices"). A new device asks to be added; the person compares pairing
//! codes, and an existing device (or, for the first device, the node's terminal with the account key)
//! signs the change. The home node relays it to the org's root node, which writes the next version.
use crate::device_clients::{self, KnownClients};
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use crate::orgs::{is_root, load, publish, sign};
use crate::outbox::{enqueue, outcome_of, settle, Outcome, Parcel, ParcelBody};
use crate::pending_root::{hold, must_hold, RootChange};
use crate::push_devices::keep_org;
use crate::routes;
use crate::unseen;
use agency_proto::client::{
    DeviceChangeOutcome, DeviceChangeResult, DeviceList, DeviceRequest, DeviceRequestInput,
    GuestRef, OrgDevices, RequestVia,
};
use agency_proto::client_version::Platform;
use agency_proto::clock::OffsetDateTime;
use agency_proto::clock::{self, Duration};
use agency_proto::device::{check_device_change, custody_needs_presence, device_change_key};
use agency_proto::org::{verify_root_successor, SignedOrg};
use agency_proto::refusal::RefusalCode;
use agency_proto::root_change::RootAnswer;
use agency_proto::{
    AccountKey, Device, DeviceChange, DeviceOp, Id, Kind, OrgDefinition, PublicKey, Signed,
    Timestamp,
};
use serde::{Deserialize, Serialize};

pub mod change_log;
mod first_device;
pub use first_device::{
    approval_digest, approve_first_device, FirstDeviceCheck, Refused as FirstDeviceRefused,
};

/// How long a device request waits to be added.
pub const REQUEST_SECONDS: i64 = 60 * 60;
/// The most device requests kept; older ones are dropped.
pub const MAX_REQUESTS: usize = 10;

/// A device waiting to be added, as this node keeps it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceRequestRecord {
    pub label: String,
    pub public_key: PublicKey,
    pub requested_at: String,
    /// The hosted member the device asks to be added for, and its org; left out for the node's own account.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guest: Option<GuestRef>,
    /// Where the asking device says it keeps its key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custody: Option<agency_proto::Custody>,
    /// How the request reached this node, as it admitted the caller.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub via: Option<RequestVia>,
}

/// The orgs this node's account belongs to, or the error when the node's orgs cannot all be read: an answer made from the
/// orgs of the account must never be made from a shorter list.
fn my_orgs(node: &Node) -> Result<Vec<SignedOrg>> {
    let account = node.account();
    Ok(node
        .store()
        .read_orgs()?
        .into_iter()
        .filter(|doc| doc.body.member(&account).is_some())
        .collect())
}

/// The ids of the devices the account has now: those of its entry in any org it belongs to.
pub(crate) fn current_device_ids(node: &Node) -> Result<Vec<Id>> {
    let account = node.account();
    Ok(my_orgs(node)?
        .iter()
        .flat_map(|doc| my_devices(&doc.body, &account))
        .map(|device| device.id.clone())
        .collect())
}

pub(crate) fn my_devices<'a>(definition: &'a OrgDefinition, account: &Id) -> &'a [Device] {
    definition
        .member(account)
        .map_or(&[], |person| person.devices.as_slice())
}

/// Whether the key is already one of the account's devices in every org it belongs to.
fn is_added_everywhere(orgs: &[SignedOrg], account: &Id, key: &PublicKey) -> bool {
    orgs.iter().all(|doc| {
        my_devices(&doc.body, account)
            .iter()
            .any(|device| &device.public_key == key)
    })
}

/// Whether a request has not expired and its device is not yet added: in every org of the node's account
/// for the owner's, and in its org for a guest's hosted member.
fn is_waiting(node: &Node, record: &DeviceRequestRecord) -> Result<bool> {
    let is_recent = clock::parse(&record.requested_at)
        .is_some_and(|at| node.now() - at <= Duration::seconds(REQUEST_SECONDS));
    if !is_recent {
        return Ok(false);
    }
    let is_added = match &record.guest {
        None => is_added_everywhere(&my_orgs(node)?, &node.account(), &record.public_key),
        Some(guest) => node
            .store()
            .load_org(&guest.org)?
            .is_some_and(|doc| is_added_everywhere(&[doc], &guest.member, &record.public_key)),
    };
    Ok(!is_added)
}

/// The waiting requests of one scope: the owner's (`None`), or one guest's.
fn open_requests(node: &Node, scope: &Option<GuestRef>) -> Result<Vec<DeviceRequestRecord>> {
    waiting_among(
        node,
        node.store()
            .device_requests()?
            .into_iter()
            .filter(|record| &record.guest == scope),
    )
}

/// Of `records`, the ones still waiting to be added.
fn waiting_among(
    node: &Node,
    records: impl Iterator<Item = DeviceRequestRecord>,
) -> Result<Vec<DeviceRequestRecord>> {
    let mut waiting = vec![];
    for record in records {
        if is_waiting(node, &record)? {
            waiting.push(record);
        }
    }
    Ok(waiting)
}

fn to_request(record: DeviceRequestRecord) -> Result<DeviceRequest> {
    let requested_at = Timestamp::parse(&record.requested_at)
        .map_err(|_| Error::internal("a device request's time is malformed"))?;
    Ok(DeviceRequest {
        device_id: record.public_key.device_id(),
        pairing_code: record.public_key.pairing_code(),
        label: record.label,
        public_key: record.public_key,
        requested_at,
        custody: record.custody,
        via: record.via,
    })
}

/// The lower of two stated custodies: none (a request that states none is a file key) below `File`, below
/// `Browser`, below `Hardware`, so the result does not depend on which request came first.
fn lower_custody(
    waiting: Option<agency_proto::Custody>,
    new: Option<agency_proto::Custody>,
) -> Option<agency_proto::Custody> {
    let rank = |custody: Option<agency_proto::Custody>| custody.map_or(0, |one| one.rank() + 1);
    if rank(new) < rank(waiting) {
        new
    } else {
        waiting
    }
}

fn is_label(label: &str) -> bool {
    agency_proto::org::label_ok_to_write(label)
}

/// What a writer of the device requests answers while another holds their lock.
fn requests_busy() -> Error {
    Error::new(
        ErrorKind::Unavailable,
        "the device requests are being changed by a command on this node; try again in a moment",
    )
}

/// The orgs a device request is for: every org of the node's account for the owner, and the hosted member's own org
/// for a guest.
fn orgs_asked(node: &Node, caller: &crate::guests::Caller) -> Result<Vec<SignedOrg>> {
    match caller {
        crate::guests::Caller::Owner => my_orgs(node),
        crate::guests::Caller::Guest(guest) => {
            Ok(node.store().load_org(&guest.org)?.into_iter().collect())
        }
    }
}

/// The refusal of a device that asks to be added with a key the orgs `revoked_in` have revoked. A removal is per org,
/// and a removed device's key never comes back there (`validate_devices` refuses the approval), so the request is
/// refused before anyone is shown a pairing code for it, and the device is told which orgs removed it and to make a
/// new key.
fn revoked_key_refused(revoked_in: &[Id]) -> Error {
    let orgs: Vec<&str> = revoked_in.iter().map(Id::as_str).collect();
    Error::new(
        ErrorKind::Conflict,
        format!(
            "this device's key was removed from {}, so it cannot be added again: make a new key on the device and ask with that",
            orgs.join(", ")
        ),
    )
    .with_code(RefusalCode::DeviceKeyRevoked)
}

/// Records a device that asks to be added, and answers with its pairing code.
pub fn request_device(node: &Node, input: DeviceRequestInput) -> Result<DeviceRequest> {
    // The node's own terminal asks directly on its machine.
    request_device_as(
        node,
        &crate::guests::Caller::Owner,
        input,
        Some(RequestVia::Local),
        None,
    )
}

/// `request_device` for the account the caller acts as: the node's own, or the hosted member a guest is.
/// Each has its own requests, at most `MAX_REQUESTS` for an hour, and never sees another's. A new request
/// for a key that already waits in the same scope keeps the first request's via and the lower of the two
/// custodies (`lower_custody`). `platform` is what the asking app said it runs on: kept for the icon in the lists of
/// devices (`device_clients`), and no part of the request.
pub fn request_device_as(
    node: &Node,
    caller: &crate::guests::Caller,
    input: DeviceRequestInput,
    via: Option<RequestVia>,
    platform: Option<Platform>,
) -> Result<DeviceRequest> {
    let scope = caller.guest_of();
    let label = input.label.trim().to_owned();
    if !is_label(&label) {
        return Err(Error::bad_request("the device label is 1 to 80 characters"));
    }
    if input.public_key == node.key().public() {
        return Err(Error::bad_request("the account key cannot be a device key"));
    }
    let revoked_in: Vec<Id> = orgs_asked(node, caller)?
        .into_iter()
        .filter(|doc| doc.body.revoked.contains(&input.public_key))
        .map(|doc| doc.body.org)
        .collect();
    if !revoked_in.is_empty() {
        return Err(revoked_key_refused(&revoked_in));
    }
    // From reading the requests to writing them back: a command of the CLI waits for another one, and the node that
    // serves never stalls on a holder that is alive.
    let Some(_requests) = node.store().lock_device_requests(!node.is_serving())? else {
        return Err(requests_busy());
    };
    let own = open_requests(node, &scope)?;
    let first = own.iter().find(|one| one.public_key == input.public_key);
    let record = DeviceRequestRecord {
        label,
        public_key: input.public_key,
        requested_at: node.now_text(),
        guest: scope.clone(),
        custody: first.map_or(input.custody, |first| {
            lower_custody(first.custody, input.custody)
        }),
        via: first.map_or(via, |first| first.via.clone()),
    };
    let elsewhere = waiting_among(
        node,
        node.store()
            .device_requests()?
            .into_iter()
            .filter(|one| one.guest != scope),
    )?;
    let own = own
        .into_iter()
        .filter(|one| one.public_key != record.public_key);
    let mut mine: Vec<DeviceRequestRecord> = own.collect();
    mine.push(record.clone());
    let start = mine.len().saturating_sub(MAX_REQUESTS);
    let kept: Vec<DeviceRequestRecord> = elsewhere.into_iter().chain(mine.drain(start..)).collect();
    node.store().save_device_requests(&kept)?;
    if let Some(platform) = platform {
        device_clients::note(node, &record.public_key, scope, platform);
    }
    to_request(record)
}

/// The account's devices in each of its orgs, and the devices waiting to be added. `node` is left for the
/// Client API to add, because it depends on who asks and on the running program. It covers every org of the node or
/// fails: the orgs that cannot be read are an error, never a list that leaves one out.
pub fn device_list(node: &Node) -> Result<DeviceList> {
    let account = node.account();
    let orgs: Vec<OrgDevices> = my_orgs(node)?
        .into_iter()
        .map(|doc| OrgDevices {
            devices: my_devices(&doc.body, &account).to_vec(),
            org: doc.body.org,
        })
        .collect();
    let clients = KnownClients::read(node).of_all(orgs.iter().flat_map(|one| &one.devices));
    let requests = open_requests(node, &None)?
        .into_iter()
        .map(to_request)
        .collect::<Result<_>>()?;
    Ok(DeviceList {
        orgs,
        requests,
        clients,
        node: None,
    })
}

/// The org's current definition, when `signed` is a device change that one of its keys signed; else the refusal that tells
/// a caller nothing (see `unseen`). `asker` says how a stored definition this node cannot read is taken.
fn signed_device_change(
    node: &Node,
    org: &Id,
    signed: &Signed<DeviceChange>,
    asker: unseen::Asker,
) -> Result<SignedOrg> {
    let current = unseen::definition_for(node, org, asker)?.map(|doc| (*doc).clone());
    let key = current
        .as_ref()
        .and_then(|current| device_change_key(&current.body, signed));
    let is_valid = unseen::check(signed, Kind::Device, key);
    let (account, signer) = (&signed.body.account, &signed.signer);
    match current {
        None => Err(unseen::refused(format!(
            "a device change for {account} in {org}, an org this node does not have"
        ))),
        Some(current) if key.is_none() && current.body.member(account).is_none() => {
            Err(unseen::refused(format!(
                "a device change for {account}, who is not a member of {org}"
            )))
        }
        Some(_) if key.is_none() => Err(unseen::refused(format!(
            "a device change for {account} signed as {signer}, which is not the key it needs"
        ))),
        Some(_) if !is_valid => Err(unseen::refused(format!(
            "a device change for {account} whose signature does not match {signer}"
        ))),
        Some(current) => Ok(current),
    }
}

/// The words of a change held because the org's root key asks for the owner's presence for every change.
const ROOT_ASKS: &str = "the org's root key asks for the owner's presence";

/// On the root key's node: checks a device change and writes it into the next version. A refused or held change is
/// written to the node's journal (`change_log`). `asker` says whether another node or the owner sent it.
pub async fn accept_device_change(
    node: &Node,
    org: &Id,
    signed: Signed<DeviceChange>,
    asker: unseen::Asker,
) -> Result<RootAnswer> {
    let named = change_log::named(&signed);
    let (answer, held) = decide_device_change(node, org, signed, asker)
        .await
        .inspect_err(|error| change_log::note_refused(node, &named, error))?;
    if let Some(why) = held {
        change_log::note_held(node, &named, why);
    }
    Ok(answer)
}

/// `accept_device_change`'s answer, with why the change is held when it is.
async fn decide_device_change(
    node: &Node,
    org: &Id,
    signed: Signed<DeviceChange>,
    asker: unseen::Asker,
) -> Result<(RootAnswer, Option<&'static str>)> {
    // Anyone can send a device change, so the signature is checked before the write lock, which only a
    // change a key of the org signed waits for. The org is read again under the lock.
    signed_device_change(node, org, &signed, asker)?;
    let _versions = crate::orgs::hold_versions(node, org)?;
    let _guard = node.write_lock().lock().await;
    let current = signed_device_change(node, org, &signed, asker)?;
    if !is_root(node, &current) {
        return Err(Error::new(
            ErrorKind::Forbidden,
            format!("this node does not hold the root key of org {org}"),
        ));
    }
    let body = changed_body(node, &current, &signed, node.now())?;
    // A change the root key would sign without presence is still held when it adds or removes a key kept better than
    // the one that signed it (key custody, docs/protocol.md "Devices"): only the root's presence may approve that.
    let held = if must_hold(node, &current) {
        Some(ROOT_ASKS)
    } else {
        custody_needs_presence(&current.body, &signed)
    };
    if let Some(why) = held {
        let change = Box::new(signed);
        return Ok((hold(node, org, RootChange::Device { change })?, Some(why)));
    }
    let doc = sign(node, body)?;
    publish(node, &doc)?;
    Ok((RootAnswer::Signed(Box::new(doc)), None))
}

/// The next version with the device change applied, checked as it was when it was `received`.
pub(crate) fn changed_body(
    node: &Node,
    current: &SignedOrg,
    signed: &Signed<DeviceChange>,
    received: OffsetDateTime,
) -> Result<OrgDefinition> {
    let changed =
        check_device_change(&current.body, signed, received).map_err(Error::bad_request)?;
    let mut body = OrgDefinition::successor_of(current, node.now_text());
    body.people = changed.people;
    body.revoked = changed.revoked;
    Ok(body)
}

/// Keeps the version the root's node wrote. If this node is more than one version behind, it first
/// takes the versions in between from the root's node.
async fn keep_returned(node: &Node, root_node: &str, returned: SignedOrg) -> Result<()> {
    let org = &returned.body.org;
    if returned.body.version > load(node, org)?.body.version + 1 {
        crate::orgs::catch_up(node, root_node, org, returned.body.version).await?;
    }
    let _guard = node.write_lock().lock().await;
    let current = load(node, &returned.body.org)?;
    if returned.body.version > current.body.version {
        verify_root_successor(&current, &returned).map_err(Error::bad_request)?;
        keep_org(node, &returned)?;
    }
    Ok(())
}

/// Sends a change to the root's node. A node that cannot be reached gets it later from the outbox.
async fn relay(
    node: &Node,
    root_node: String,
    signed: Signed<DeviceChange>,
) -> Result<DeviceChangeResult> {
    let path = routes::devices(&signed.body.org);
    let parcel = Parcel::new(
        root_node.clone(),
        ParcelBody::Device(Box::new(signed.clone())),
        &node.now_text(),
    );
    enqueue(node, &parcel)?;
    let sent = node
        .peers()
        .post_device_change(&root_node, &path, &signed)
        .await;
    let returned = sent.as_ref().ok().cloned();
    let outcome = outcome_of(sent);
    settle(node, &parcel, &outcome)?;
    match outcome {
        Outcome::Delivered => match returned {
            Some(RootAnswer::Pending(pending)) => Ok(DeviceChangeResult {
                outcome: DeviceChangeOutcome::Pending,
                message: Some(pending.message),
            }),
            Some(RootAnswer::Signed(doc)) => {
                keep_returned(node, &root_node, *doc).await?;
                Ok(DeviceChangeResult {
                    outcome: DeviceChangeOutcome::Delivered,
                    message: None,
                })
            }
            None => Ok(DeviceChangeResult {
                outcome: DeviceChangeOutcome::Delivered,
                message: None,
            }),
        },
        Outcome::Unreachable(message) => Ok(DeviceChangeResult {
            outcome: DeviceChangeOutcome::Queued,
            message: Some(message),
        }),
        Outcome::Refused(refused) => Err(Error::new(
            ErrorKind::Conflict,
            format!("the root's node refused: {}", refused.message),
        )),
    }
}

/// An approver may sign a lower custody than the device asked to be added with, never a higher one: the request is the
/// device's own word of where it keeps its key, and an approver cannot know better (RED-72). An add of a key that no
/// open request names (the CLI adding itself, a device added at the terminal) is not compared.
fn check_not_raised(
    node: &Node,
    caller: &crate::guests::Caller,
    signed: &Signed<DeviceChange>,
) -> Result<()> {
    let DeviceOp::Add { device } = &signed.body.op else {
        return Ok(());
    };
    let asked = open_requests(node, &caller.guest_of())?
        .into_iter()
        .find(|record| record.public_key == device.public_key);
    let Some(asked) = asked else {
        return Ok(());
    };
    let asked = asked.custody.unwrap_or(agency_proto::Custody::File);
    if device.custody().rank() <= asked.rank() {
        return Ok(());
    }
    Err(Error::bad_request(
        "the device asked to be added with a key kept less well than this change says; an approver may not raise it",
    ))
}

/// Takes a change to one of this node's account's devices, signed by the person, and has the org's root
/// node write it. Checked here first, so a change the root would refuse never enters the outbox.
pub async fn submit_device_change(
    node: &Node,
    signed: Signed<DeviceChange>,
) -> Result<DeviceChangeResult> {
    submit_device_change_as(node, &crate::guests::Caller::Owner, signed).await
}

/// `submit_device_change` for the account the caller acts as: the node's own, or the hosted member a guest is,
/// whose org is the only one it reaches.
pub async fn submit_device_change_as(
    node: &Node,
    caller: &crate::guests::Caller,
    signed: Signed<DeviceChange>,
) -> Result<DeviceChangeResult> {
    let org = signed.body.org.clone();
    let current = checked_here(node, caller, &signed)
        .inspect_err(|error| change_log::note_refused(node, &change_log::named(&signed), error))?;
    if is_root(node, &current) {
        return Ok(
            match accept_device_change(node, &org, signed, unseen::Asker::Owner).await? {
                RootAnswer::Signed(_) => DeviceChangeResult {
                    outcome: DeviceChangeOutcome::Applied,
                    message: None,
                },
                RootAnswer::Pending(pending) => DeviceChangeResult {
                    outcome: DeviceChangeOutcome::Pending,
                    message: Some(pending.message),
                },
            },
        );
    }
    let root_node = node
        .config()
        .root_node(&org)
        .map(str::to_owned)
        .ok_or_else(|| {
            Error::new(
                ErrorKind::Unavailable,
                format!("this node does not know where the root of org {org} runs"),
            )
        })?;
    relay(node, root_node, signed).await
}

/// The org's current definition, once this node checked a device change its client sent: the caller's own account,
/// in an org it is a member of, and a change `check_device_change` and `check_not_raised` take.
fn checked_here(
    node: &Node,
    caller: &crate::guests::Caller,
    signed: &Signed<DeviceChange>,
) -> Result<SignedOrg> {
    if signed.body.account != caller.account(node) || !caller.is_in(&signed.body.org) {
        return Err(Error::new(
            ErrorKind::Forbidden,
            "this node relays only its own account's device changes",
        ));
    }
    let current = node
        .store()
        .load_org(&signed.body.org)?
        .filter(|doc| doc.body.member(&caller.account(node)).is_some())
        .ok_or_else(|| Error::not_found("not found"))?;
    check_device_change(&current.body, signed, node.now()).map_err(Error::bad_request)?;
    check_not_raised(node, caller, signed)?;
    Ok(current)
}

/// A device's key and its id, as the node's terminal holds them for the CLI device.
pub struct DeviceSigner<'a> {
    pub id: &'a Id,
    pub key: &'a AccountKey,
}

/// What happened to a device added from the terminal, in one org.
#[derive(Debug)]
pub enum Added {
    Done(DeviceChangeResult),
    /// The account already has devices there, and the CLI device is not one of them: one of them must
    /// add this device.
    NeedsDevice,
    Failed(Error),
}

/// Who signs an add in this org: the account key while the account has no device there, then the CLI
/// device if it is one of the account's devices there.
fn add_signer<'a>(
    node: &'a Node,
    definition: &OrgDefinition,
    cli: Option<&DeviceSigner<'a>>,
) -> Option<(Id, &'a AccountKey)> {
    let devices = my_devices(definition, &node.account());
    if devices.is_empty() {
        return Some((node.account(), node.key()));
    }
    let cli = cli?;
    let is_added = devices
        .iter()
        .any(|device| device.id == *cli.id && device.public_key == cli.key.public());
    is_added.then(|| (cli.id.clone(), cli.key))
}

/// Adds a device from the node's terminal (`agency device-add`), in every org the account belongs to.
/// The account key signs only a first device; after that, the CLI device signs, if it was added. The one
/// Client API route that has the account key sign is a first device approved from a hardware device of the
/// account in an org whose root key is on this node (`approve_first_device`); none signs with the CLI device.
pub async fn add_device(
    node: &Node,
    label: &str,
    public_key: &PublicKey,
    cli: Option<&DeviceSigner<'_>>,
) -> Result<Vec<(Id, Added)>> {
    add_device_kept(node, label, public_key, None, cli).await
}

/// `add_device`, for a device that says where it keeps its key (`custody`): it is signed into the change, and the
/// root's node holds the change when the signer's custody ranks below it.
pub async fn add_device_kept(
    node: &Node,
    label: &str,
    public_key: &PublicKey,
    custody: Option<agency_proto::Custody>,
    cli: Option<&DeviceSigner<'_>>,
) -> Result<Vec<(Id, Added)>> {
    let mut results = vec![];
    for doc in my_orgs(node)? {
        let org = doc.body.org.clone();
        let Some((signer, key)) = add_signer(node, &doc.body, cli) else {
            results.push((org, Added::NeedsDevice));
            continue;
        };
        let outcome = match add_change(node, &org, label, public_key, custody, signer, key) {
            Ok(signed) => match submit_device_change(node, signed).await {
                Ok(result) => Added::Done(result),
                Err(error) => Added::Failed(error),
            },
            Err(error) => Added::Failed(error),
        };
        results.push((org, outcome));
    }
    Ok(results)
}

/// Adds a device that asked to be added (`request`), as it asked: its label, its key and the custody it stated, which
/// the signer may not raise and the root holds when the signer ranks below it.
pub async fn add_requested_device(
    node: &Node,
    request: &DeviceRequest,
    cli: Option<&DeviceSigner<'_>>,
) -> Result<Vec<(Id, Added)>> {
    add_device_kept(
        node,
        &request.label,
        &request.public_key,
        request.custody,
        cli,
    )
    .await
}

fn add_change(
    node: &Node,
    org: &Id,
    label: &str,
    public_key: &PublicKey,
    custody: Option<agency_proto::Custody>,
    signer: Id,
    key: &AccountKey,
) -> Result<Signed<DeviceChange>> {
    let at =
        Timestamp::parse(&node.now_text()).map_err(|error| Error::internal(error.to_string()))?;
    let device = Device::new(
        public_key.device_id(),
        label.to_owned(),
        public_key.clone(),
        at.clone(),
    );
    let device = match custody {
        Some(custody) => device.with_custody(custody),
        None => device,
    };
    let change = DeviceChange {
        org: org.clone(),
        account: node.account(),
        op: DeviceOp::Add {
            device: Box::new(device),
        },
        at,
    };
    Signed::sign(Kind::Device, change, signer, key)
        .map_err(|error| Error::internal(error.to_string()))
}

/// Open requests, for the terminal to list.
pub fn pending_requests(node: &Node) -> Result<Vec<DeviceRequest>> {
    open_requests(node, &None)?
        .into_iter()
        .map(to_request)
        .collect()
}

/// The devices of a guest's hosted member that wait to be added: its own requests, never the owner's.
pub fn guest_requests(node: &Node, guest: &GuestRef) -> Result<Vec<DeviceRequest>> {
    open_requests(node, &Some(guest.clone()))?
        .into_iter()
        .map(to_request)
        .collect()
}
