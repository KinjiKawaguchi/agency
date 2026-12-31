//! The KPIs that take their numbers from a plugin ("A KPI's numbers from a plugin" in docs/protocol.md). The owner
//! links a KPI to an output of an attached plugin; after each good read the node enters the numbers of the days that
//! are over, as a connector does: a day that already has a number, entered by hand or not, is never written over. The
//! links are the owner's own node's, like the attachments: never signed, never in the org definition.
use super::panels::{gap, shown, Gap};
use super::reads::{kept, AttachmentOf};
use super::{is_of, names_unit};
use crate::delivery::Period;
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use crate::outcomes::record_linked;
use agency_proto::observation::ObservationInput;
use agency_proto::org::OrgDefinition;
use agency_proto::plugin::{
    KpiSource, KpiSourceInput, KpiSourceList, OutputSpec, PluginAttachment, PluginNumber,
    ReadAnswer,
};
use agency_proto::{Date, Id};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

#[cfg(test)]
mod day_properties;

/// What the node keeps (`kpi-sources.json`): at most one link for each KPI of each org.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct KpiSources {
    pub sources: Vec<KeptSource>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct KeptSource {
    pub org: Id,
    pub kpi: Id,
    pub unit: Id,
    pub plugin: Id,
    pub output: Id,
}

impl KeptSource {
    fn is_from(&self, org: &Id, unit: &Id, plugin: &Id) -> bool {
        &self.org == org && &self.unit == unit && &self.plugin == plugin
    }

    fn shown(&self) -> KpiSource {
        KpiSource {
            kpi: self.kpi.clone(),
            unit: self.unit.clone(),
            plugin: self.plugin.clone(),
            output: self.output.clone(),
        }
    }
}

impl KpiSources {
    /// The link of the KPI, none when it has none.
    pub(crate) fn link_of(&self, org: &Id, kpi: &Id) -> Option<&KeptSource> {
        self.sources
            .iter()
            .find(|one| &one.org == org && &one.kpi == kpi)
    }

    fn without_kpi(self, org: &Id, kpi: &Id) -> Self {
        self.keeping(|one| &one.org != org || &one.kpi != kpi)
    }

    fn keeping(self, is_kept: impl Fn(&KeptSource) -> bool) -> Self {
        Self {
            sources: self
                .sources
                .into_iter()
                .filter(|one| is_kept(one))
                .collect(),
        }
    }
}

fn definition(node: &Node, org: &Id) -> Result<OrgDefinition> {
    node.store()
        .load_org_shared(org)?
        .map(|current| current.body.clone())
        .ok_or_else(|| Error::not_found(format!("no org {org}")))
}

/// `GET /api/orgs/<org>/kpi-sources`.
pub fn list(node: &Node, org: &Id) -> Result<KpiSourceList> {
    let doc = definition(node, org)?;
    let mut sources: Vec<KpiSource> = node
        .store()
        .kpi_sources()?
        .sources
        .iter()
        .filter(|one| &one.org == org)
        .filter(|one| doc.kpis.iter().any(|kpi| kpi.id == one.kpi))
        .filter(|one| names_unit(&doc, &one.unit))
        .map(KeptSource::shown)
        .collect();
    sources.sort_by(|a, b| a.kpi.as_str().cmp(b.kpi.as_str()));
    Ok(KpiSourceList { sources })
}

/// Why each KPI of `org` whose linked plugin has no number to give has none. A plugin that is off or not attached has
/// no panel, and says nothing here either.
pub(crate) fn kpi_gaps(node: &Node, org: &Id, doc: &OrgDefinition) -> Result<HashMap<Id, Gap>> {
    let state = node.store().plugin_state()?;
    let shown = shown(node, org, &state, doc);
    // `shown` holds the attachments of `org` alone, so a link of another org matches none.
    let gap_of = |link: &KeptSource| {
        let (attachment, _) = shown
            .iter()
            .find(|(attachment, _)| is_of(attachment, &link.org, &link.unit, &link.plugin))?;
        gap(node, attachment, &link.output)
    };
    let links = node.store().kpi_sources()?.sources.into_iter();
    Ok(links
        .filter_map(|link| gap_of(&link).map(|gap| (link.kpi, gap)))
        .collect())
}

/// What the plugin's last describe says it can give, none when the node has none.
fn outputs(node: &Node, plugin: &Id) -> Vec<OutputSpec> {
    node.config()
        .plugin(plugin)
        .and_then(|one| node.plugin_descriptions().of(one))
        .map(|described| described.outputs)
        .unwrap_or_default()
}

/// Whether `output` can give `kpi` its numbers: the KPI is listed and counts in the output's unit.
fn check_output(doc: &OrgDefinition, outputs: &[OutputSpec], kpi: &Id, output: &Id) -> Result<()> {
    let kpi = doc
        .kpis
        .iter()
        .find(|one| &one.id == kpi)
        .ok_or_else(|| Error::not_found(format!("no KPI {kpi} in the org")))?;
    let output = outputs
        .iter()
        .find(|one| &one.id == output)
        .ok_or_else(|| Error::bad_request(format!("the plugin gives no output {output}")))?;
    if output.unit != kpi.unit {
        return Err(Error::bad_request(format!(
            "the output {} does not count in the unit of the KPI {}",
            output.id, kpi.id
        )));
    }
    Ok(())
}

/// Keeps the link if it can give the KPI its numbers, and answers it with its attachment. The attachment is read under
/// the lock that detaching holds, so that no link is kept for an attachment taken away meanwhile.
async fn save_link(
    node: &Node,
    doc: &OrgDefinition,
    org: &Id,
    kpi: &Id,
    input: KpiSourceInput,
) -> Result<(PluginAttachment, KeptSource)> {
    let _guard = node.write_lock().lock().await;
    let attachment = node
        .store()
        .plugin_state()?
        .attachments
        .into_iter()
        .find(|one| is_of(one, org, &input.unit, &input.plugin))
        .filter(|_| names_unit(doc, &input.unit))
        .ok_or_else(|| {
            Error::not_found(format!(
                "plugin {} is not attached to unit {}",
                input.plugin, input.unit
            ))
        })?;
    check_output(doc, &outputs(node, &input.plugin), kpi, &input.output)?;
    let made = KeptSource {
        org: org.clone(),
        kpi: kpi.clone(),
        unit: input.unit,
        plugin: input.plugin,
        output: input.output,
    };
    let current = node.store().kpi_sources()?;
    keep_starts(node, current.link_of(org, kpi), Some(&made))?;
    let rest = current.without_kpi(org, kpi);
    let sources = rest.sources.into_iter().chain([made.clone()]).collect();
    node.store().save_kpi_sources(&KpiSources { sources })?;
    Ok((attachment, made))
}

/// `PUT /api/orgs/<org>/kpis/<kpi>/source`: links the KPI, or replaces its link, and enters the finished days of the
/// answer the node keeps of the attachment, so that the owner does not wait for the next read.
pub async fn link(node: &Node, org: &Id, kpi: &Id, input: KpiSourceInput) -> Result<KpiSource> {
    let doc = definition(node, org)?;
    let (attachment, made) = save_link(node, &doc, org, kpi, input).await?;
    let which = AttachmentOf::of(&attachment);
    if let Some(kept) = kept(node, &which) {
        enter(node, &attachment, None, &kept.answer).await?;
    }
    Ok(made.shown())
}

/// `DELETE` on the same path: the numbers already entered stay, and an unlinked KPI is no error.
pub async fn unlink(node: &Node, org: &Id, kpi: &Id) -> Result<()> {
    definition(node, org)?;
    let _guard = node.write_lock().lock().await;
    let current = node.store().kpi_sources()?;
    keep_starts(node, current.link_of(org, kpi), None)?;
    node.store()
        .save_kpi_sources(&current.without_kpi(org, kpi))
}

/// Keeps whose the KPI's numbers are, before the link itself is written (`kpi_starts`). The caller holds the node's
/// write lock, which every number a plugin gives is entered under.
fn keep_starts(node: &Node, before: Option<&KeptSource>, after: Option<&KeptSource>) -> Result<()> {
    let Some(link) = after.or(before) else {
        return Ok(());
    };
    let numbers = node.store().observations(&link.org)?;
    let entries = numbers.iter().filter(|one| one.kpi == link.kpi).count();
    let kept = node.store().kpi_link_starts()?;
    let next = kept.clone().relinked(before, after, entries);
    if next == kept {
        return Ok(());
    }
    node.store().save_kpi_link_starts(&next)
}

/// Takes away the links to a plugin that is detached from a unit. The caller holds the node's write lock.
pub(super) fn forget(node: &Node, org: &Id, unit: &Id, plugin: &Id) -> Result<()> {
    let kept = node.store().kpi_sources()?;
    let rest = kept.clone().keeping(|one| !one.is_from(org, unit, plugin));
    if rest == kept {
        return Ok(());
    }
    let gone = kept
        .sources
        .iter()
        .filter(|one| one.is_from(org, unit, plugin));
    for link in gone {
        keep_starts(node, Some(link), None)?;
    }
    node.store().save_kpi_sources(&rest)
}

/// The number of `output` for each day before `today` that either answer has: `latest`'s where both do. `earlier` is
/// the answer `latest` took the place of, so that the last number a plugin gave for a day is entered once the day is
/// over, also by a plugin that answers only the current day's.
fn finished_days<'a>(
    earlier: &'a [PluginNumber],
    latest: &'a [PluginNumber],
    output: &Id,
    today: &Date,
) -> BTreeMap<&'a str, &'a PluginNumber> {
    earlier
        .iter()
        .chain(latest)
        .filter(|one| &one.output == output && one.date.as_str() < today.as_str())
        .map(|one| (one.date.as_str(), one))
        .collect()
}

/// Enters the numbers of the finished days that the answers hold, for each KPI linked to an output of `attachment`.
/// A link whose output the plugin no longer gives in the KPI's unit enters nothing.
pub(super) async fn enter(
    node: &Node,
    attachment: &PluginAttachment,
    earlier: Option<&ReadAnswer>,
    latest: &ReadAnswer,
) -> Result<()> {
    let org = &attachment.org;
    let linked: Vec<KeptSource> = node
        .store()
        .kpi_sources()?
        .sources
        .into_iter()
        .filter(|one| one.is_from(org, &attachment.unit, &attachment.plugin))
        .collect();
    if linked.is_empty() {
        return Ok(());
    }
    let doc = definition(node, org)?;
    let outputs = outputs(node, &attachment.plugin);
    let today = Period::new(node.now(), node.utc_offset(), 1).last();
    let entered: HashSet<(Id, Date)> = node
        .store()
        .observations(org)?
        .into_iter()
        .map(|one| (one.kpi, one.date))
        .collect();
    let earlier = earlier.map_or(&[][..], |answer| &answer.numbers);
    for source in linked {
        if check_output(&doc, &outputs, &source.kpi, &source.output).is_err() {
            continue;
        }
        for number in finished_days(earlier, &latest.numbers, &source.output, &today).values() {
            // Spares a call for a day already numbered; `record_linked` is what never writes over a number.
            if entered.contains(&(source.kpi.clone(), number.date.clone())) {
                continue;
            }
            let Ok(value) = number.value.as_str().parse() else {
                continue;
            };
            let input = ObservationInput {
                kpi: source.kpi.clone(),
                date: number.date.clone(),
                value,
                note: None,
                connector: Some(source.plugin.as_str().to_owned()),
            };
            match record_linked(node, org, input, &source).await {
                Ok(_) => {}
                // A value or a day the node does not take is left out, and the others are entered.
                Err(error) if error.kind == ErrorKind::BadRequest => {}
                // The KPI holds as many numbers as it may.
                Err(error) if error.kind == ErrorKind::Conflict => break,
                Err(error) => return Err(error),
            }
        }
    }
    Ok(())
}
