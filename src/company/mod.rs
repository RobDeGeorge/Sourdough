//! Company: more than one game in the same world. One of them hosts, the others join it, and each tells the rest where it
//! stands some fifteen times a second. Nothing here knows of the game: `world/guests.rs` gathers what is told and draws the others.
//!
//! Plain TCP and a line of JSON for each thing said, with what Rust brings along: no crate was added. The host passes on what
//! every guest says, so guests need to reach only the host. There is no passcode, as nowhere in this household: whoever can
//! reach the port can stand in the world and be seen. Nothing that is heard is ever done, only drawn. Switch `company`.

pub mod line;
pub mod relay;
pub mod wire;

pub use wire::Said;

/// Where a host listens unless told otherwise; the server at home has 8800.
pub const PORT: u16 = 8801;

/// What comes up from either end of a connection.
#[derive(Debug, Clone, PartialEq)]
pub enum News {
    Said(Said),
    /// It is over, and why, in words for whoever plays.
    Lost(String),
}

/// One's own end, whichever it is.
pub enum Link {
    Host(relay::Relay),
    Guest(line::Line),
}

impl Link {
    /// To everybody else. Never waits: what does not fit is left out, and whoever cannot keep up is let go.
    pub fn say(&self, said: &Said) {
        match self {
            Self::Host(relay) => relay.say(said),
            Self::Guest(line) => line.say(said),
        }
    }

    /// All that came since the last time.
    pub fn hear(&self) -> Vec<News> {
        match self {
            Self::Host(relay) => relay.hear(),
            Self::Guest(line) => line.hear(),
        }
    }

    pub fn hosts(&self) -> bool {
        matches!(self, Self::Host(_))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn at(x: f32) -> Said {
        Said::At { id: 0, area: "cove".into(), feet: [x, 0.0, 0.0], turn: 0.0, nod: 0.0, mode: "Walk".into(), low: false }
    }

    /// Waits for something that another thread brings, but not for ever.
    fn until<T>(mut look: impl FnMut() -> Option<T>) -> T {
        let began = Instant::now();
        loop {
            if let Some(found) = look() {
                return found;
            }
            assert!(began.elapsed() < Duration::from_secs(10), "it never came");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn said(link: &Link, all: &mut Vec<Said>, wanted: impl Fn(&Said) -> bool) -> Said {
        until(|| {
            all.extend(link.hear().into_iter().filter_map(|n| if let News::Said(s) = n { Some(s) } else { None }));
            all.iter().find(|s| wanted(s)).cloned()
        })
    }

    #[test]
    fn a_host_and_two_guests_see_each_other_and_who_leaves_is_gone() {
        let host = relay::Relay::open(0, "kora").unwrap();
        let door = format!("127.0.0.1:{}", host.port());
        let host = Link::Host(host);
        let (mut h, mut a, mut b) = (Vec::new(), Vec::new(), Vec::new());

        let first = Link::Guest(line::Line::join(&door, "zion"));
        let Said::Welcome { id: one, name, .. } = said(&first, &mut a, |s| matches!(s, Said::Welcome { .. })) else { unreachable!() };
        assert_eq!((one, name.as_str()), (1, "kora"));
        assert_eq!(said(&host, &mut h, |s| matches!(s, Said::Named { .. })), Said::Named { id: 1, name: "zion".into() });

        let second = Link::Guest(line::Line::join(&door, "rhea"));
        let Said::Welcome { id: two, .. } = said(&second, &mut b, |s| matches!(s, Said::Welcome { .. })) else { unreachable!() };
        assert_eq!(two, 2);
        // Whoever comes later hears who is there already, and who was there hears of them.
        assert_eq!(said(&second, &mut b, |s| matches!(s, Said::Named { .. })), Said::Named { id: 1, name: "zion".into() });
        assert_eq!(said(&first, &mut a, |s| matches!(s, Said::Named { .. })), Said::Named { id: 2, name: "rhea".into() });

        // A guest says where it is: the host and the other guest hear it under its number, and it does not hear itself.
        first.say(&at(3.0));
        let from_one = |s: &Said| matches!(s, Said::At { id: 1, feet, .. } if feet[0] == 3.0);
        said(&host, &mut h, from_one);
        said(&second, &mut b, from_one);
        // The host is number 0 to everybody.
        host.say(&at(7.0));
        let from_host = |s: &Said| matches!(s, Said::At { id: 0, feet, .. } if feet[0] == 7.0);
        said(&first, &mut a, from_host);
        said(&second, &mut b, from_host);
        assert!(!a.iter().any(|s| matches!(s, Said::At { id: 1, .. })));

        // A guest cannot speak as somebody else, nor set the hour.
        second.say(&Said::At { id: 1, area: "cove".into(), feet: [9.0, 0.0, 0.0], turn: 0.0, nod: 0.0, mode: "Walk".into(), low: false });
        second.say(&Said::Clock { hour: 3.0, day: 4 });
        said(&host, &mut h, |s| matches!(s, Said::At { id: 2, feet, .. } if feet[0] == 9.0));
        assert!(!h.iter().any(|s| matches!(s, Said::Clock { .. })));

        drop(first);
        said(&host, &mut h, |s| *s == Said::Gone { id: 1 });
        said(&second, &mut b, |s| *s == Said::Gone { id: 1 });

        // The host goes: the guest that is left is told so.
        drop(host);
        until(|| second.hear().into_iter().find(|n| matches!(n, News::Lost(_))));
    }

    #[test]
    fn nobody_there_is_said_in_words() {
        // A port that was free a moment ago and is shut again.
        let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let line = line::Line::join(&format!("127.0.0.1:{port}"), "zion");
        let News::Lost(why) = until(|| line.hear().into_iter().next()) else { panic!("somebody answered") };
        assert!(why.contains("Nobody"), "{why}");
    }

    #[test]
    fn a_game_of_another_kind_is_turned_away() {
        use std::io::{BufRead, BufReader, Write};
        let host = relay::Relay::open(0, "kora").unwrap();
        let mut old = std::net::TcpStream::connect(("127.0.0.1", host.port())).unwrap();
        old.write_all(b"{\"t\":\"hello\",\"v\":0,\"name\":\"old\"}\n").unwrap();
        let mut answer = String::new();
        BufReader::new(&old).read_line(&mut answer).unwrap();
        assert!(matches!(wire::read(&answer), Some(Said::No { .. })), "{answer}");
        // And somebody who talks of other things is not kept either.
        let mut odd = std::net::TcpStream::connect(("127.0.0.1", host.port())).unwrap();
        odd.write_all(b"GET / HTTP/1.0\r\n\r\n").unwrap();
        let mut answer = String::new();
        BufReader::new(&odd).read_line(&mut answer).unwrap();
        assert!(matches!(wire::read(&answer), Some(Said::No { .. })), "{answer}");
        assert!(host.hear().is_empty());
    }
}
