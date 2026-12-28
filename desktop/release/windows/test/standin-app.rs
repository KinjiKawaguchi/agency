// A stand-in for agency-desktop.exe, for the check of the installer on a Windows runner (.github/workflows/
// desktop-windows-installer.yml): it answers --smoke as the app does when it starts (exit 0), and refuses the development
// signer's flag and the capture's as the app of a release does, unknown arguments that print its usage and exit 2
// (smoke-windows.sh runs it with each, and requires the 2). Any other call is an error.
fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    if arguments.first().map(String::as_str) == Some("--smoke") {
        println!("stand-in app: smoke");
        return;
    }
    if arguments.iter().any(|argument| argument == "--development-signer") {
        eprintln!("stand-in app: development signer is not an argument of this app");
        std::process::exit(2);
    }
    if arguments.iter().any(|argument| argument == "--capture-ended") {
        eprintln!("stand-in app: a capture is not an argument of this app");
        std::process::exit(2);
    }
    std::process::exit(64);
}
