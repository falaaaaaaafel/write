//! A server on this computer that says what a test wants.
#![allow(dead_code)]
use serde_json::Value;
use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    sync::mpsc::{Receiver, channel},
    thread,
};

/// What somebody asked it for.
pub struct Asked {
    /// All before the body, with small letters.
    pub head: String,
    pub body: Value,
    stream: TcpStream,
}

impl Asked {
    fn read(mut stream: TcpStream) -> Option<Asked> {
        let (mut all, mut part) = (Vec::new(), [0; 4096]);
        loop {
            let n = stream.read(&mut part).ok().filter(|n| *n > 0)?;
            all.extend(&part[..n]);
            let text = String::from_utf8_lossy(&all).to_string();
            let Some((head, body)) = text.split_once("\r\n\r\n") else { continue };
            let head = head.to_lowercase();
            let long = head.lines().find_map(|l| l.strip_prefix("content-length: ")?.parse().ok()).unwrap_or(0);
            if body.len() >= long {
                let body = serde_json::from_str(body).unwrap_or(Value::Null);
                return Some(Asked { head, body, stream });
            }
        }
    }

    /// Answers with a status, more lines of the head and a body.
    pub fn answer(mut self, status: &str, more: &str, body: &str) {
        let long = body.len();
        let _ = write!(self.stream, "HTTP/1.1 {status}\r\n{more}Content-Length: {long}\r\nConnection: close\r\n\r\n");
        let _ = self.stream.write_all(body.as_bytes());
    }
}

/// Starts to listen, and gives the place for that and what comes in.
pub fn listen() -> (String, Receiver<Asked>) {
    let door = TcpListener::bind("127.0.0.1:0").unwrap();
    let place = format!("http://{}", door.local_addr().unwrap());
    let (send, heard) = channel();
    thread::spawn(move || {
        for stream in door.incoming().flatten() {
            if let Some(asked) = Asked::read(stream)
                && send.send(asked).is_err()
            {
                return;
            }
        }
    });
    (place, heard)
}

/// A place where nobody listens.
pub fn nobody() -> String {
    let door = TcpListener::bind("127.0.0.1:0").unwrap();
    format!("http://{}", door.local_addr().unwrap())
}
