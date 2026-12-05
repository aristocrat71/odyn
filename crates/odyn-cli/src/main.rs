//! The `odyn` command-line program. Its file is `odyn-cli`, because the app's is `odyn`.

mod hook;
mod notify;
mod statusline;

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("notify") => notify::run(),
        Some("statusline") => statusline::run(),
        _ => {
            eprintln!("usage: odyn-cli notify | statusline");
            std::process::exit(2);
        }
    }
}
