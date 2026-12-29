//! Runs the qualification of the platform key provider on this machine and writes the public record.
//! Usage: `qualify [record.json]`. The run makes a key of its own and checks it step by step, with the person at the
//! keyboard, then checks the app's key store under a name of its own. The exit status is 0 only when every check
//! passed.
//!
//! The record is also kept where the app reads it on this machine, in place of the one of an earlier run, which is removed
//! before anything is checked: a run that does not finish leaves the machine not qualified.
#[cfg(windows)]
fn main() {
    use agency_proto::Id;
    use desktop_cng::{CngStore, Operator, Qualifying};
    use desktop_decide::KeyScope;
    use std::io::{BufRead, Write};

    struct Terminal;
    impl Operator for Terminal {
        fn instruct(&mut self, text: &str) {
            println!("{text}");
        }
        fn confirm(&mut self, question: &str) -> bool {
            print!("{question} [y/N] ");
            std::io::stdout().flush().ok();
            let mut line = String::new();
            std::io::stdin().lock().read_line(&mut line).ok();
            line.trim().eq_ignore_ascii_case("y")
        }
    }

    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "qualification-record.json".into());
    let Some(machine) = desktop_decide::machine_record_path(|name| std::env::var_os(name)) else {
        eprintln!("LOCALAPPDATA names no folder, so the app would not find the record");
        std::process::exit(2);
    };
    if let Err(failure) = desktop_decide::forget_machine_record(&machine) {
        eprintln!(
            "could not remove the earlier record {}: {failure}",
            machine.display()
        );
        std::process::exit(2);
    }
    let mut key = match Qualifying::create("AgencyDesktopQualification", Terminal) {
        Ok(key) => key,
        Err(failure) => {
            eprintln!(
                "could not make the key: {} (status {:#x})",
                failure.step, failure.status
            );
            std::process::exit(2);
        }
    };
    println!("Each signature asks for your presence; answer what you see.");
    let record = desktop_decide::run_qualification(&mut key);
    // The key store's checks: the same provider, the app's own steps, one name that no account has, and no prompt.
    println!("Now the key store is checked; no prompt is expected.");
    let scope = KeyScope::new(
        "qualification.invalid",
        Id::parse("qualification").expect("the name of the qualification account is an id"),
    );
    let mut store = CngStore::for_qualification();
    let record = record.with_checks(desktop_decide::run_store_checks(&mut store, &scope));
    if let Err(failure) = desktop_decide::write_record(std::path::Path::new(&path), &record) {
        eprintln!("could not write {path}: {failure}");
        std::process::exit(2);
    }
    if let Err(failure) = desktop_decide::keep_machine_record(&machine, &record) {
        eprintln!("could not write {}: {failure}", machine.display());
        std::process::exit(2);
    }
    println!(
        "record written to {path}: {}",
        if record.is_qualified() {
            "qualified"
        } else {
            "NOT qualified"
        }
    );
    std::process::exit(i32::from(!record.is_qualified()));
}

#[cfg(not(windows))]
fn main() {
    eprintln!("qualify runs on Windows only");
    std::process::exit(2);
}
