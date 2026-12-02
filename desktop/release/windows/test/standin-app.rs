// A stand-in for agency-desktop.exe, for the check of the installer on a Windows runner (.github/workflows/
// desktop-windows-installer.yml): it answers --smoke as the app does when it starts (exit 0), and nothing else.
fn main() {
    if std::env::args().nth(1).as_deref() == Some("--smoke") {
        println!("stand-in app: smoke");
        return;
    }
    std::process::exit(64);
}
