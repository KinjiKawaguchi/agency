//! `agency device-add` and the CLI device. The account key adds only a person's first device, and only
//! here, on the node's terminal, after the person compares pairing codes. Later devices are added by
//! one of the person's devices: from a client, or here with the CLI device once it is added.
use agency_adapters::files::DataDir;
use agency_core::devices::{
    add_device_kept, pending_requests, request_device, Added, DeviceSigner,
};
use agency_core::Node;
use agency_proto::client::{DeviceChangeOutcome, DeviceRequest, DeviceRequestInput};
use agency_proto::org::printable;
use agency_proto::{AccountKey, Id};
use anyhow::{bail, Result};
use clap::Args;

/// Adds a device that asked through the web client, after you compare its pairing code. With --cli,
/// adds this terminal's own device, which `decide` signs with. The account key adds only your first
/// device; later ones are added from one of your devices.
#[derive(Args)]
pub struct DeviceAdd {
    /// Adds the CLI device (its key stays in the data directory)
    #[arg(long)]
    cli: bool,
}

/// The CLI device's key and id. Without one, the CLI cannot decide.
pub struct CliDevice {
    pub id: Id,
    pub key: AccountKey,
}

impl CliDevice {
    fn of(key: AccountKey) -> Self {
        Self {
            id: key.public().device_id(),
            key,
        }
    }

    pub fn load(data: &DataDir) -> Result<Self> {
        let Some(key) = data.load_device_key()? else {
            bail!("this node has no CLI device, and only devices sign decisions; run `agency device-add --cli` first");
        };
        Ok(Self::of(key))
    }

    pub fn signer(&self) -> DeviceSigner<'_> {
        DeviceSigner {
            id: &self.id,
            key: &self.key,
        }
    }
}

fn describe(label: &str, outcome: DeviceChangeOutcome, message: Option<String>) -> String {
    match outcome {
        DeviceChangeOutcome::Applied => format!("{label} added (this node holds the root key)"),
        DeviceChangeOutcome::Delivered => format!("{label} added by the root's node"),
        DeviceChangeOutcome::Pending => format!(
            "{label} waits for the owner of the root key ({})",
            printable(&message.unwrap_or_default())
        ),
        DeviceChangeOutcome::Queued => format!(
            "{label} waits in the outbox for the root's node ({})",
            printable(&message.unwrap_or_default())
        ),
    }
}

/// Says what adding the device `label` did in each org. Returns whether some org needs one of the account's other
/// devices to add it.
fn report(label: &str, added: Vec<(Id, Added)>) -> bool {
    let mut needs_device = false;
    for (org, outcome) in added {
        match outcome {
            Added::Done(result) => {
                println!(
                    "Org {org}: {}",
                    describe(label, result.outcome, result.message)
                );
            }
            Added::NeedsDevice => {
                needs_device = true;
                println!(
                    "Org {org}: you already have a device there; add {label} from one of them"
                );
            }
            Added::Failed(error) => println!(
                "Org {org}: {label} not added: {}",
                printable(&error.to_string())
            ),
        }
    }
    needs_device
}

/// Refuses an answer for the CLI device's request that does not say its key is in a file, so that the person
/// is never asked to approve the CLI device under another custody.
fn check_file_custody(request: &DeviceRequest) -> Result<()> {
    if request.custody == Some(agency_proto::Custody::File) {
        return Ok(());
    }
    bail!(
        "the request for the CLI device (pairing code {}) does not say its key is in a file; do not approve it",
        request.pairing_code
    )
}

/// `agency device-add --cli`: makes the CLI device's key if needed and adds it.
async fn add_cli_device(node: &Node, data: &DataDir) -> Result<()> {
    let key = match data.load_device_key()? {
        Some(key) => key,
        None => data.create_device_key()?,
    };
    let public = key.public();
    println!(
        "CLI device {} with pairing code {}",
        public.device_id(),
        public.pairing_code()
    );
    // The CLI keeps its key in a file, and says so.
    let added = add_device_kept(
        node,
        "CLI",
        &public,
        Some(agency_proto::Custody::File),
        None,
    )
    .await?;
    if report("CLI", added) {
        let input = DeviceRequestInput {
            label: "CLI".into(),
            public_key: public.clone(),
            custody: Some(agency_proto::Custody::File),
        };
        let request = request_device(node, input)?;
        check_file_custody(&request)?;
        println!(
            "Asked to be added: approve the CLI device (pairing code {}) from one of your devices",
            public.pairing_code()
        );
    }
    Ok(())
}

/// `agency device-add`: adds a device that asked through the Client API, after the person checks that
/// it shows the same pairing code. Signed with the account key for a first device, otherwise with the
/// CLI device if it was added.
async fn add_requested_device(node: &Node, data: &DataDir) -> Result<()> {
    let requests = pending_requests(node)?;
    if requests.is_empty() {
        bail!("no device is waiting to be added; on the new device, open the web client and ask to add it, then run this again");
    }
    let cli = data.load_device_key()?.map(CliDevice::of);
    let signer = cli.as_ref().map(CliDevice::signer);
    for request in requests.iter().rev() {
        let question = format!(
            "Add \"{}\" with pairing code {}? Check that the device shows the same code.",
            agency_proto::org::printable(&request.label),
            request.pairing_code
        );
        if crate::prompt::confirm(&question) {
            report(
                &request.label,
                agency_core::devices::add_requested_device(node, request, signer.as_ref()).await?,
            );
        }
    }
    Ok(())
}

/// Says which node and data directory this run read, so a person with several can tell whether it is
/// the one the device asked.
fn say_which_node(node: &Node, data: &DataDir) {
    let dir = std::path::absolute(data.root()).unwrap_or_else(|_| data.root().to_owned());
    println!(
        "Node {} (data directory {})",
        node.config().url,
        dir.display()
    );
}

pub async fn device_add(node: &Node, data: &DataDir, args: DeviceAdd) -> Result<()> {
    say_which_node(node, data);
    if args.cli {
        add_cli_device(node, data).await
    } else {
        add_requested_device(node, data).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use agency_proto::{Custody, Timestamp};

    fn answered(custody: Option<Custody>) -> DeviceRequest {
        let public_key = AccountKey::generate().public();
        DeviceRequest {
            device_id: public_key.device_id(),
            pairing_code: public_key.pairing_code(),
            label: "CLI".into(),
            public_key,
            requested_at: Timestamp::parse("2026-01-01T00:00:00Z").unwrap(),
            custody,
            via: None,
        }
    }

    #[test]
    fn the_cli_device_is_asked_for_only_as_a_file_key() {
        assert!(check_file_custody(&answered(Some(Custody::File))).is_ok());
        for other in [None, Some(Custody::Browser), Some(Custody::Hardware)] {
            let refused = check_file_custody(&answered(other)).unwrap_err();
            assert!(
                refused.to_string().contains("do not approve it"),
                "{other:?}"
            );
        }
    }
}
