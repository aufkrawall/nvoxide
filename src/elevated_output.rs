//! Brings the messages of a command that runs as administrator back to the one that was started
//! first. Windows gives the second process neither its redirected output nor a console of its
//! own, so an error would otherwise only show as an exit code.
//!
//! The first process listens on a loopback port and hands port and token over as an argument.
//! What it receives is only printed.

use std::{
    io::{Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    thread::JoinHandle,
    time::Duration,
};

use crate::single_instance::{constant_time_eq, random_token};

/// Followed by `<port>:<token>`. Internal, so it is not in the help.
pub const ARGUMENT: &str = "-reportTo";
const LIMIT: u64 = 4 * 1024 * 1024;
/// Only for a stranger that connects and sends nothing.
const SILENT_PEER: Duration = Duration::from_secs(5);

/// What a command has to say.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Output {
    pub text: String,
    pub errors: String,
}

impl Output {
    pub fn print(&self) {
        print!("{}", self.text);
        eprint!("{}", self.errors);
    }

    /// Whether the waiting process has it.
    pub fn send(&self, address: &str) -> bool {
        let Some((port, token)) = address.split_once(':') else {
            return false;
        };
        let Ok(port) = port.parse() else {
            return false;
        };
        send(port, &[token, &self.text, &self.errors].join("\0")).is_ok()
    }
}

fn send(port: u16, message: &str) -> std::io::Result<()> {
    let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port))?;
    stream.write_all(message.as_bytes())
}

pub struct Receiver {
    port: u16,
    token: String,
    /// Ends the wait of the thread if the other process never reported.
    stop: String,
    thread: JoinHandle<Option<Output>>,
}

impl Receiver {
    pub fn start() -> std::io::Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let port = listener.local_addr()?.port();
        let (token, stop) = (random_token(), random_token());
        let thread = {
            let (token, stop) = (token.clone(), stop.clone());
            std::thread::spawn(move || receive(&listener, &token, &stop))
        };
        Ok(Self {
            port,
            token,
            stop,
            thread,
        })
    }

    pub fn address(&self) -> String {
        format!("{}:{}", self.port, self.token)
    }

    /// Call this after the other process has ended: connections are taken in their order, so its
    /// report comes before the request to stop.
    pub fn finish(self) -> Option<Output> {
        // Refused if the report has arrived already and the thread is done.
        let _ = send(self.port, &self.stop);
        self.thread.join().ok().flatten()
    }
}

fn receive(listener: &TcpListener, token: &str, stop: &str) -> Option<Output> {
    for stream in listener.incoming() {
        let stream = stream.ok()?;
        let mut message = String::new();
        if stream.set_read_timeout(Some(SILENT_PEER)).is_err()
            || stream.take(LIMIT).read_to_string(&mut message).is_err()
        {
            continue;
        }
        let mut parts = message.splitn(3, '\0');
        let sender = parts.next().unwrap_or_default();
        if constant_time_eq(sender, stop) {
            return None;
        }
        if constant_time_eq(sender, token) {
            return Some(Output {
                text: parts.next().unwrap_or_default().to_owned(),
                errors: parts.next().unwrap_or_default().to_owned(),
            });
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_messages_of_the_other_process_arrive() {
        let output = Output {
            text: "Imported 1 profile(s)\n".into(),
            errors: "nvoxide: größer\n".into(),
        };
        let receiver = Receiver::start().expect("listen");
        assert!(output.send(&receiver.address()));
        assert_eq!(receiver.finish(), Some(output));
    }

    #[test]
    fn a_process_that_reports_nothing_is_not_waited_for() {
        assert_eq!(Receiver::start().expect("listen").finish(), None);
        let receiver = Receiver::start().expect("listen");
        let stranger = format!("{}:wrong", receiver.port);
        assert!(Output::default().send(&stranger));
        assert_eq!(receiver.finish(), None);
        assert!(!Output::default().send("nonsense"));
    }
}
