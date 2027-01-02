//! A guest's end: one line to the host. Joining happens on a thread of its own, so no picture waits for a host that is not there.

use std::io::{BufReader, Write};
use std::net::{Shutdown, TcpStream, ToSocketAddrs};
use std::sync::mpsc::{Receiver, Sender, SyncSender, channel, sync_channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::wire::{self, Said, VERSION, clean};
use super::{News, PORT};

/// A host that has said nothing for this long is gone.
const SILENT: Duration = Duration::from_secs(30);
const WAITING: usize = 64;

pub struct Line {
    out: SyncSender<String>,
    heard: Mutex<Receiver<News>>,
    /// The line itself once it stands, to shut it from here.
    line: Arc<Mutex<Option<TcpStream>>>,
}

/// `zion` and `zion:8801` are the same.
pub fn address(typed: &str) -> String {
    if typed.contains(':') { typed.into() } else { format!("{typed}:{PORT}") }
}

impl Line {
    /// Comes back at once; whether it worked is heard later, as `Said::Welcome` or `News::Lost`.
    pub fn join(host: &str, name: &str) -> Self {
        let (up, heard) = channel();
        let (out, waiting) = sync_channel::<String>(WAITING);
        let line = Arc::new(Mutex::new(None));
        let (host, name, kept) = (address(host), clean(name), line.clone());
        let lost = up.clone();
        let spawned = std::thread::Builder::new().name("company".into()).spawn(move || {
            let why = talk(&host, name, waiting, &kept, &up).unwrap_or_else(|why| why);
            _ = up.send(News::Lost(why));
        });
        if spawned.is_err() {
            _ = lost.send(News::Lost("No thread for the line.".into()));
        }
        Self { out, heard: Mutex::new(heard), line }
    }

    pub fn say(&self, said: &Said) {
        // Full: the line is slow, and where one stood a moment ago is not worth waiting for.
        _ = self.out.try_send(said.line());
    }

    pub fn hear(&self) -> Vec<News> {
        self.heard.lock().map(|heard| heard.try_iter().collect()).unwrap_or_default()
    }
}

impl Drop for Line {
    fn drop(&mut self) {
        if let Ok(Some(line)) = self.line.lock().as_deref() {
            _ = line.shutdown(Shutdown::Both);
        }
    }
}

/// All of a visit. Comes back with why it is over.
fn talk(host: &str, name: String, waiting: Receiver<String>, kept: &Mutex<Option<TcpStream>>, up: &Sender<News>) -> Result<String, String> {
    let nobody = || format!("Nobody hosts at {host}.");
    let at = host.to_socket_addrs().map_err(|_| nobody())?.next().ok_or_else(nobody)?;
    let line = TcpStream::connect_timeout(&at, Duration::from_secs(4)).map_err(|_| nobody())?;
    let broken = |_| "The line broke.".to_string();
    line.set_nodelay(true).and_then(|()| line.set_read_timeout(Some(SILENT))).and_then(|()| line.set_write_timeout(Some(SILENT))).map_err(broken)?;
    let mut write = line.try_clone().map_err(broken)?;
    *kept.lock().map_err(|_| "The line broke.".to_string())? = Some(line.try_clone().map_err(broken)?);
    write.write_all(Said::Hello { v: VERSION, name }.line().as_bytes()).map_err(broken)?;
    let mut read = BufReader::new(&line);
    match wire::next_line(&mut read).and_then(|l| wire::read(&l)) {
        Some(Said::Welcome { v: VERSION, id, name }) => _ = up.send(News::Said(Said::Welcome { v: VERSION, id, name })),
        Some(Said::No { why }) => return Err(why),
        _ => return Err(format!("What answers at {host} is no game of this version.")),
    }
    std::thread::Builder::new()
        .name("company out".into())
        .spawn(move || {
            for said in waiting {
                if write.write_all(said.as_bytes()).is_err() {
                    _ = write.shutdown(Shutdown::Both);
                    break;
                }
            }
        })
        .map_err(|_| "No thread for the line.".to_string())?;
    while let Some(text) = wire::next_line(&mut read) {
        // A welcome comes once; after it only what a host may say.
        if let Some(said @ (Said::Named { .. } | Said::At { .. } | Said::Gone { .. } | Said::Clock { .. })) = wire::read(&text)
            && up.send(News::Said(said)).is_err()
        {
            break;
        }
    }
    _ = line.shutdown(Shutdown::Both);
    Ok("The host is gone.".into())
}
