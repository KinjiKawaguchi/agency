//! P2 and P8 of #2138: a key is accepted only from the hardware provider, generated there, neither exportable nor
//! archivable and asking for presence on every use; and the custody the app asks for or signs is never raised.
//! Every combination of the facts is tried, which is the whole domain of the function.
use agency_proto::Custody;
use desktop_decide::{KeyPolicy, ProviderKind, Refusal, approved_custody, qualify};

const KINDS: [ProviderKind; 3] = [
    ProviderKind::Hardware,
    ProviderKind::Software,
    ProviderKind::Unknown,
];

fn every_policy() -> Vec<KeyPolicy> {
    let mut all = Vec::new();
    for provider in KINDS {
        for bits in 0..16_u8 {
            all.push(KeyPolicy {
                provider,
                is_generated_in_provider: bits & 1 != 0,
                is_exportable: bits & 2 != 0,
                is_archivable: bits & 4 != 0,
                asks_presence_each_use: bits & 8 != 0,
            });
        }
    }
    all
}

#[test]
fn a_key_is_accepted_only_when_every_fact_of_its_policy_allows_it() {
    for policy in every_policy() {
        let is_allowed = policy.provider == ProviderKind::Hardware
            && policy.is_generated_in_provider
            && !policy.is_exportable
            && !policy.is_archivable
            && policy.asks_presence_each_use;
        assert_eq!(qualify(&policy).is_ok(), is_allowed, "{policy:?}");
    }
}

#[test]
fn each_fact_that_refuses_a_key_is_named_in_its_own_order() {
    let good = KeyPolicy {
        provider: ProviderKind::Hardware,
        is_generated_in_provider: true,
        is_exportable: false,
        is_archivable: false,
        asks_presence_each_use: true,
    };
    assert!(qualify(&good).is_ok());
    let cases = [
        (
            KeyPolicy {
                provider: ProviderKind::Software,
                ..good
            },
            Refusal::NotHardware,
        ),
        (
            KeyPolicy {
                provider: ProviderKind::Unknown,
                ..good
            },
            Refusal::NotHardware,
        ),
        (
            KeyPolicy {
                is_generated_in_provider: false,
                ..good
            },
            Refusal::NotGeneratedInProvider,
        ),
        (
            KeyPolicy {
                is_exportable: true,
                ..good
            },
            Refusal::Exportable,
        ),
        (
            KeyPolicy {
                is_archivable: true,
                ..good
            },
            Refusal::Archivable,
        ),
        (
            KeyPolicy {
                asks_presence_each_use: false,
                ..good
            },
            Refusal::NoPresencePolicy,
        ),
    ];
    for (policy, refusal) in cases {
        assert_eq!(qualify(&policy).unwrap_err(), refusal, "{policy:?}");
    }
}

#[test]
fn only_a_qualified_key_asks_for_hardware_custody() {
    let policy = KeyPolicy {
        provider: ProviderKind::Hardware,
        is_generated_in_provider: true,
        is_exportable: false,
        is_archivable: false,
        asks_presence_each_use: true,
    };
    assert_eq!(
        qualify(&policy).unwrap().requested_custody(),
        Custody::Hardware
    );
}

#[test]
fn an_approval_signs_the_custody_the_request_asked_for_and_never_a_higher_one() {
    let every = [
        None,
        Some(Custody::File),
        Some(Custody::Browser),
        Some(Custody::Hardware),
    ];
    for requested in every {
        let approved = approved_custody(requested);
        let asked = requested.unwrap_or(Custody::File);
        assert_eq!(approved, asked, "{requested:?}");
        assert!(approved.rank() <= asked.rank());
    }
    assert_eq!(
        approved_custody(None),
        Custody::File,
        "a request that says nothing is a file key"
    );
}
