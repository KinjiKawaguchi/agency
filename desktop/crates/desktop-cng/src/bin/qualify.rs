//! Runs the qualification of the platform key provider on this machine and writes the public record.
//! Usage: `qualify [record.json]`. The exit status is 0 only when every check passed.
#[cfg(windows)]
fn main() {
    use desktop_cng::{Operator, Qualifying};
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
    if let Err(failure) = desktop_decide::write_record(std::path::Path::new(&path), &record) {
        eprintln!("could not write {path}: {failure}");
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
