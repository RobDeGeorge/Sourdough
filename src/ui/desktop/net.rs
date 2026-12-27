//! Talking to the server at home: notes, the board, and Claude. Every question goes on a
//! thread of its own, so no picture ever waits for an answer, and a server that is not there
//! costs one line of words.
//!
//! The address comes from the launcher in `MINDTIDE_SERVER`. The passcode is the player's own:
//! `~/.config/mindtide/player-key`, for nobody else to read. It is in no log and no other file.
//! Never `passcode` beside it: on the server's own computer that is the server's.

use bevy::prelude::*;
use serde_json::Value;
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use super::keep::folder;
use super::unattended;

const KEY_FILE: &str = "player-key";

/// What came back.
#[derive(Message, Debug, Clone)]
pub enum Heard {
    Notes(Result<Value, String>),
    /// A note was left, from the box or from the console.
    Left(Result<u64, String>),
    Settled(Result<(), String>),
    Board(Result<Value, String>),
    Bookmarked(Result<(), String>),
    /// A picture that belongs to a note, still as a file.
    Picture(Result<Vec<u8>, String>),
    /// What the player sees, ready to be sent.
    Seen(String),
    /// News for the Claude terminal; the number says which passcode it was asked with.
    Live(u32, Result<Value, String>),
    /// Was that the passcode?
    Key(Result<(), String>),
    Told(Result<(), String>),
    Version(Result<Value, String>),
}

#[derive(Resource)]
pub struct Net {
    server: String,
    key: Option<String>,
    send: Sender<Heard>,
    back: Mutex<Receiver<Heard>>,
    /// How many things that were said are still on their way.
    saying: Arc<AtomicUsize>,
}

impl Net {
    pub fn has_key(&self) -> bool {
        self.key.is_some()
    }

    pub fn set_key(&mut self, key: String) {
        if let Some(folder) = folder()
            && let Err(err) = write_secret(&folder.join(KEY_FILE), &key)
        {
            warn!("the passcode could not be kept for next time: {err}");
        }
        self.key = Some(key);
    }

    /// Do this somewhere else, and hear of it later.
    pub fn apart(&self, work: impl FnOnce(&Sender<Heard>) + Send + 'static) {
        let send = self.send.clone();
        if let Err(err) = std::thread::Builder::new().name("server".into()).spawn(move || work(&send)) {
            warn!("no thread for the server: {err}");
        }
    }

    fn door(&self) -> Door {
        Door { server: self.server.clone(), key: self.key.clone() }
    }

    pub fn get(&self, path: &str, heard: fn(Result<Value, String>) -> Heard) {
        let (door, path) = (self.door(), path.to_string());
        self.apart(move |send| _ = send.send(heard(door.json("GET", &path, None, 15))));
    }

    pub fn post(&self, path: &str, body: Value, heard: fn(Result<Value, String>) -> Heard) {
        let (door, path) = (self.door(), path.to_string());
        let saying = self.saying.clone();
        saying.fetch_add(1, SeqCst);
        self.apart(move |send| {
            let said = door.json("POST", &path, Some(body), 20);
            saying.fetch_sub(1, SeqCst);
            _ = send.send(heard(said));
        });
    }

    /// The game ends, and its threads with it: waits for what was said to arrive, but not longer than this.
    pub fn finish(&self, longest: Duration) {
        let began = Instant::now();
        while self.saying.load(SeqCst) > 0 && began.elapsed() < longest {
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    pub fn fetch(&self, path: &str, heard: fn(Result<Vec<u8>, String>) -> Heard) {
        let (door, path) = (self.door(), path.to_string());
        self.apart(move |send| {
            let got = door.ask("GET", &path, None, 15).and_then(|(code, body)| if code == 200 { Ok(body) } else { Err(format!("the server said {code}")) });
            _ = send.send(heard(got));
        });
    }

    /// A door with another passcode, to try it.
    pub fn with_key(&self, key: String) -> Door {
        Door { key: Some(key), ..self.door() }
    }

    pub fn open(&self) -> Door {
        self.door()
    }
}

pub struct Door {
    server: String,
    key: Option<String>,
}

impl Door {
    pub fn json(&self, how: &str, path: &str, body: Option<Value>, seconds: u64) -> Result<Value, String> {
        let (code, body) = self.ask(how, path, body.map(|b| b.to_string()), seconds)?;
        let said: Value = serde_json::from_slice(&body).unwrap_or_default();
        if (200..300).contains(&code) {
            return Ok(said);
        }
        Err(said["error"].as_str().map_or_else(|| format!("the server said {code}"), String::from))
    }

    /// One question in plain HTTP 1.0: the answer ends where the line does.
    fn ask(&self, how: &str, path: &str, body: Option<String>, seconds: u64) -> Result<(u16, Vec<u8>), String> {
        let away = |_| "the server does not answer".to_string();
        let at = self.server.to_socket_addrs().map_err(away)?.next().ok_or("the server does not answer")?;
        let mut line = TcpStream::connect_timeout(&at, Duration::from_secs(4)).map_err(away)?;
        let wait = Some(Duration::from_secs(seconds));
        line.set_read_timeout(wait).and_then(|()| line.set_write_timeout(wait)).map_err(away)?;
        let mut head = format!("{how} {path} HTTP/1.0\r\nHost: {}\r\nConnection: close\r\n", self.server);
        if let Some(key) = &self.key {
            head += &format!("X-Mindtide-Key: {key}\r\n");
        }
        if let Some(body) = &body {
            head += &format!("Content-Type: application/json\r\nContent-Length: {}\r\n", body.len());
        }
        head += "\r\n";
        // Refused before all of it was read? What it answered still counts.
        let sent = line.write_all(head.as_bytes()).and_then(|()| line.write_all(body.unwrap_or_default().as_bytes()));
        let mut all = Vec::new();
        let got = line.take(40 << 20).read_to_end(&mut all);
        match read_answer(&all) {
            Some(answer) => Ok(answer),
            None => Err(sent.and(got.map(drop)).map_or_else(away, |()| "the server's answer makes no sense".into())),
        }
    }
}

fn read_answer(all: &[u8]) -> Option<(u16, Vec<u8>)> {
    let end = all.windows(4).position(|w| w == b"\r\n\r\n")?;
    let head = std::str::from_utf8(&all[..end]).ok()?;
    let code = head.lines().next()?.split(' ').nth(1)?.parse().ok()?;
    let length = head.lines().filter_map(|l| l.split_once(':')).find(|(name, _)| name.eq_ignore_ascii_case("content-length"));
    let body = &all[end + 4..];
    // Cut off on the way is no answer.
    if length.and_then(|(_, n)| n.trim().parse::<usize>().ok()).is_some_and(|n| n > body.len()) {
        return None;
    }
    Some((code, body.to_vec()))
}

/// `http://host:8800/` or `host:8800`, as `host:8800`.
fn address(given: &str) -> String {
    let host = given.trim().trim_start_matches("http://").split('/').next().unwrap_or_default();
    match host {
        "" => "127.0.0.1:8800".into(),
        _ if host.contains(':') => host.into(),
        _ => format!("{host}:80"),
    }
}

fn write_secret(path: &std::path::Path, text: &str) -> std::io::Result<()> {
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let mut file = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(path)?;
    // One that was there already keeps its rights otherwise.
    file.set_permissions(std::fs::Permissions::from_mode(0o600))?;
    file.write_all(text.as_bytes())
}

pub fn base64(bytes: &[u8]) -> String {
    const SIGNS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for three in bytes.chunks(3) {
        let all = three.iter().fold(0u32, |all, b| all << 8 | *b as u32) << (8 * (3 - three.len()));
        for i in 0..4 {
            text.push(if i <= three.len() { SIGNS[(all >> (18 - 6 * i)) as usize & 63] as char } else { '=' });
        }
    }
    text
}

pub struct NetPlugin;

impl Plugin for NetPlugin {
    fn build(&self, app: &mut App) {
        let (send, back) = channel();
        let key = folder().filter(|_| !unattended()).and_then(|f| std::fs::read_to_string(f.join(KEY_FILE)).ok());
        let key = key.map(|k| k.trim().to_string()).filter(|k| !k.is_empty() && k.chars().all(|c| c.is_ascii_graphic()));
        let server = address(&std::env::var("MINDTIDE_SERVER").unwrap_or_default());
        app.insert_resource(Net { server, key, send, back: Mutex::new(back), saying: default() }).add_message::<Heard>().add_systems(PreUpdate, hear);
    }
}

fn hear(net: Res<Net>, mut heard: MessageWriter<Heard>) {
    if let Ok(back) = net.back.lock() {
        heard.write_batch(back.try_iter());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn addresses_however_they_are_written() {
        for (given, meant) in [("http://10.0.0.2:8800/", "10.0.0.2:8800"), ("kora:8800", "kora:8800"), ("", "127.0.0.1:8800"), ("http://kora", "kora:80")] {
            assert_eq!(address(given), meant);
        }
    }

    #[test]
    fn base64_as_everybody_writes_it() {
        assert_eq!(["", "f", "fo", "foo", "foob"].map(|t| base64(t.as_bytes())), ["", "Zg==", "Zm8=", "Zm9v", "Zm9vYg=="]);
    }

    /// Answers one question, and gives back what was asked.
    fn server(answer: &'static str) -> (Door, std::thread::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let door = Door { server: listener.local_addr().unwrap().to_string(), key: Some("open".into()) };
        let asked = std::thread::spawn(move || {
            let (mut line, _) = listener.accept().unwrap();
            let mut got = [0; 4096];
            let mut all = String::new();
            while !all.contains("\r\n\r\n") || (all.starts_with("POST") && !all.ends_with('}')) {
                let n = line.read(&mut got).unwrap();
                all += std::str::from_utf8(&got[..n]).unwrap();
            }
            line.write_all(answer.as_bytes()).unwrap();
            all
        });
        (door, asked)
    }

    #[test]
    fn a_question_and_its_answer() {
        let (door, asked) = server("HTTP/1.0 201 Created\r\nContent-Length: 10\r\n\r\n{\"id\": 12}");
        let said = door.json("POST", "/api/notes", Some(serde_json::json!({"text": "hello"})), 5).unwrap();
        assert_eq!(said["id"], 12);
        let asked = asked.join().unwrap();
        assert!(asked.starts_with("POST /api/notes HTTP/1.0\r\n") && asked.contains("X-Mindtide-Key: open\r\n") && asked.ends_with("{\"text\":\"hello\"}"));
    }

    #[test]
    fn a_refusal_is_told_in_the_servers_words() {
        let (door, _) = server("HTTP/1.0 401 Unauthorized\r\n\r\n{\"error\": \"It needs the passcode\"}");
        assert_eq!(door.json("GET", "/x", None, 5), Err("It needs the passcode".into()));
        let (door, _) = server("HTTP/1.0 200 OK\r\nContent-Length: 99\r\n\r\n{}");
        assert!(door.json("GET", "/x", None, 5).is_err());
    }

    #[test]
    fn nobody_there_is_words_and_not_a_crash() {
        let door = Door { server: "127.0.0.1:1".into(), key: None };
        assert_eq!(door.json("GET", "/", None, 1), Err("the server does not answer".into()));
    }

    #[test]
    fn nobody_else_can_read_the_passcode() {
        use std::os::unix::fs::PermissionsExt;
        let path = std::env::temp_dir().join(format!("mindtide-key-{}", std::process::id())).join("passcode");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "old").unwrap();
        write_secret(&path, "secret").unwrap();
        assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "secret");
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }
}
