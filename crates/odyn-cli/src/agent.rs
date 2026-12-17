//! `odyn-cli agent ...`: asks the app about its agents. It prints one line of JSON,
//! `{"data": ...}` or `{"error": "..."}`, and exits with 1 on an error.

use std::env;
use std::time::Duration;

use odyn_core::control::{Answer, Ask, Request};
use odyn_core::notice::SESSION_ENV;
use odyn_core::socket;

const USAGE: &str = "usage: odyn-cli agent ping";

/// How long a request may take before the program stops waiting.
const PATIENCE: Duration = Duration::from_secs(10);

pub fn run(args: &[String]) -> ! {
    let answer = match parse(args) {
        Ok(ask) => request(ask),
        Err(usage) => Answer::error(usage),
    };
    println!("{}", String::from_utf8_lossy(&answer.to_line()));
    std::process::exit(matches!(answer, Answer::Error(_)) as i32);
}

fn parse(args: &[String]) -> Result<Ask, String> {
    match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["ping"] => Ok(Ask::Ping),
        _ => Err(USAGE.into()),
    }
}

fn request(ask: Ask) -> Answer {
    let caller = env::var(SESSION_ENV).ok().and_then(|id| id.parse().ok());
    let request = Request { caller, ask };
    let Some(address) = crate::notify::address().map(|status| socket::control_address(&status))
    else {
        return Answer::error("Odyn has no address for this user: HOME is not set.");
    };
    let reply = match socket::ask(&address, &request.to_line(), PATIENCE) {
        Ok(reply) => reply,
        Err(error) => {
            let at = address.display();
            return Answer::error(format!(
                "Odyn does not run, or it does not answer at {at}: {error}"
            ));
        }
    };
    serde_json::from_slice(&reply).unwrap_or_else(|error| {
        Answer::error(format!(
            "Odyn gave an answer that is not understood: {error}"
        ))
    })
}
