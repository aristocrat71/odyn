//! The `odyn` command-line program. Its file is `odyn-cli`, because the app's is `odyn`.

mod hook;
mod notify;

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("notify") => notify::run(),
        _ => {
            eprintln!("usage: odyn-cli notify");
            std::process::exit(2);
        }
    }
}
