//! The `odyn` command-line program. Its file is `odyn-cli`, because the app's is `odyn`.

mod agent;
mod hook;
mod notify;
mod statusline;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("notify") => notify::run(),
        Some("statusline") => statusline::run(),
        Some("agent") => agent::run(&args[1..]),
        _ => {
            eprintln!("usage: odyn-cli notify | statusline | agent");
            std::process::exit(2);
        }
    }
}
