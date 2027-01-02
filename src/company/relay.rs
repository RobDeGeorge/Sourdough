//! The host's end: a door that guests come in by, and what each says passed on to all the others.
//!
//! Every guest has two threads, one that reads and one that writes, so that a slow line holds up nobody: neither the game,
//! which never waits here, nor the other guests.

use std::collections::HashMap;
use std::io::{BufReader, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::SeqCst};
use std::sync::mpsc::{Receiver, Sender, SyncSender, TrySendError, channel, sync_channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::News;
use super::wire::{self, Said, VERSION, clean};

/// So many guests at most.
pub const MOST: usize = 7;
/// A guest that has said nothing for this long is gone.
const SILENT: Duration = Duration::from_secs(30);
/// So many lines may wait for a guest's line to take them; more, and it cannot keep up.
const WAITING: usize = 256;
/// More than this in a second from one guest is not listened to.
const A_SECOND: u32 = 60;

struct Guest {
    name: String,
    out: SyncSender<Arc<str>>,
    line: TcpStream,
}

type Guests = Arc<Mutex<HashMap<u32, Guest>>>;

pub struct Relay {
    port: u16,
    guests: Guests,
    heard: Mutex<Receiver<News>>,
    shut: Arc<AtomicBool>,
}

impl Relay {
    /// Listens on every network this computer is in. Port 0: any that is free.
    pub fn open(port: u16, name: &str) -> Result<Self, String> {
        let door = TcpListener::bind(("0.0.0.0", port)).map_err(|err| format!("Port {port} cannot be listened on: {err}."))?;
        let port = door.local_addr().map_err(|err| err.to_string())?.port();
        // So that the thread at the door can look up now and then, and see that it is over.
        door.set_nonblocking(true).map_err(|err| err.to_string())?;
        let guests = Guests::default();
        let shut = Arc::new(AtomicBool::new(false));
        let (up, heard) = channel();
        let (name, all, over) = (clean(name), guests.clone(), shut.clone());
        let next = AtomicU32::new(1);
        let at_the_door = move || {
            while !over.load(SeqCst) {
                let Ok((line, _)) = door.accept() else {
                    std::thread::sleep(Duration::from_millis(50));
                    continue;
                };
                let (all, up, name, id) = (all.clone(), up.clone(), name.clone(), next.fetch_add(1, SeqCst));
                _ = std::thread::Builder::new().name("guest".into()).spawn(move || guest(line, id, &name, &all, &up));
            }
        };
        std::thread::Builder::new().name("door".into()).spawn(at_the_door).map_err(|err| err.to_string())?;
        Ok(Self { port, guests, heard: Mutex::new(heard), shut })
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    /// The host itself speaks, to all.
    pub fn say(&self, said: &Said) {
        to_all(&self.guests, None, said);
    }

    pub fn hear(&self) -> Vec<News> {
        self.heard.lock().map(|heard| heard.try_iter().collect()).unwrap_or_default()
    }
}

impl Drop for Relay {
    fn drop(&mut self) {
        self.shut.store(true, SeqCst);
        if let Ok(mut guests) = self.guests.lock() {
            for (_, guest) in guests.drain() {
                _ = guest.line.shutdown(Shutdown::Both);
            }
        }
    }
}

/// To every guest but one. Whoever has too much waiting is shown out: its reader notices and clears up.
fn to_all(guests: &Guests, but: Option<u32>, said: &Said) {
    let line: Arc<str> = said.line().into();
    let Ok(guests) = guests.lock() else { return };
    for (id, guest) in guests.iter() {
        if Some(*id) != but && matches!(guest.out.try_send(line.clone()), Err(TrySendError::Full(_))) {
            _ = guest.line.shutdown(Shutdown::Both);
        }
    }
}

/// One guest, from the door to the day it leaves.
fn guest(line: TcpStream, id: u32, host: &str, guests: &Guests, up: &Sender<News>) {
    let no = |mut line: &TcpStream, why: &str| _ = line.write_all(Said::No { why: why.into() }.line().as_bytes());
    let ready = line.set_nonblocking(false).and_then(|()| line.set_nodelay(true)).and_then(|()| line.set_read_timeout(Some(SILENT))).and_then(|()| line.set_write_timeout(Some(SILENT)));
    let (Ok(()), Ok(write), Ok(keep)) = (ready, line.try_clone(), line.try_clone()) else { return };
    let mut read = BufReader::new(&line);
    let name = match wire::next_line(&mut read).and_then(|l| wire::read(&l)) {
        Some(Said::Hello { v: VERSION, name }) => name,
        Some(Said::Hello { .. }) => return no(&line, "This game and yours are not of the same version."),
        _ => return no(&line, "That was no game."),
    };
    let (out, waiting) = sync_channel::<Arc<str>>(WAITING);
    {
        let Ok(mut all) = guests.lock() else { return };
        if all.len() >= MOST {
            return no(&line, "There is no room for more.");
        }
        // The welcome and who is there go first into the guest's own queue, so that nothing said by another comes before them.
        _ = out.try_send(Said::Welcome { v: VERSION, id, name: host.into() }.line().into());
        for (other, guest) in all.iter() {
            _ = out.try_send(Said::Named { id: *other, name: guest.name.clone() }.line().into());
        }
        all.insert(id, Guest { name: name.clone(), out, line: keep });
    }
    let writer = std::thread::Builder::new().name("guest out".into()).spawn(move || {
        let mut write = write;
        for line in waiting {
            if write.write_all(line.as_bytes()).is_err() {
                _ = write.shutdown(Shutdown::Both);
                break;
            }
        }
    });
    if writer.is_ok() {
        let named = Said::Named { id, name };
        to_all(guests, Some(id), &named);
        _ = up.send(News::Said(named));
        let (mut second, mut lines) = (Instant::now(), 0);
        while let Some(text) = wire::next_line(&mut read) {
            if second.elapsed() >= Duration::from_secs(1) {
                (second, lines) = (Instant::now(), 0);
            }
            lines += 1;
            // Only where it is: nothing else is a guest's to say. And under its own number, whatever it wrote.
            if let (true, Some(Said::At { area, feet, turn, nod, mode, low, .. })) = (lines <= A_SECOND, wire::read(&text)) {
                let at = Said::At { id, area, feet, turn, nod, mode, low };
                to_all(guests, Some(id), &at);
                if up.send(News::Said(at)).is_err() {
                    break;
                }
            }
        }
    }
    _ = line.shutdown(Shutdown::Both);
    // Dropping it ends the writer too. If the host has shut, it is not there any more, and nobody is left to tell.
    if guests.lock().is_ok_and(|mut all| all.remove(&id).is_some()) {
        to_all(guests, None, &Said::Gone { id });
        _ = up.send(News::Said(Said::Gone { id }));
    }
}
