//! Many sounds, of which at most so many are worked out at any moment. The quietest and farthest give way first, with a short fade.
use crate::knobs::INPUTS;
use crate::player::Player;

const STEP: usize = 32;
/// Seconds that a fade takes. Whoever comes in the place of another waits this long at most.
const FADE: f32 = 0.012;
/// Whoever is heard already stays, unless another is this many times louder: else two alike would take turns.
const STAYS: f32 = 1.4;
/// How loud a sound counts at least that has only begun, stands where it never stood before, or has something in it that comes by chance; and
/// for how many seconds a new one does so after all of it has come up.
const NEW: (f32, f32) = (0.25, 0.08);
/// Of how many places of its inputs a sound remembers how loud it was there, and how far apart they lie.
const PLACES: usize = 16;
const APART: f32 = 0.05;

/// Names one sound in a pool. After `remove` it names nothing, also when its place is taken by another.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Key(usize, u32);

struct One {
    player: Player,
    /// How loud at each ear: what the game says, and on its way there.
    want: [f32; 2],
    ears: [f32; 2],
    matters: f32,
    awake: bool,
    /// 1 is all there, 0 is gone.
    fade: f32,
    chosen: bool,
    /// How loud it was lately, before distance.
    loud: f32,
    /// Whether it has been worked out at all since it began; for how many seconds more it counts as new, and then as how loud.
    heard: bool,
    new: (f32, f32),
    /// Where its inputs stood, and how loud it was there. What sleeps is not measured, so this is all there is to go by when it is turned.
    known: [([f32; INPUTS], f32); PLACES],
    many: usize,
    next: usize,
}

impl One {
    /// Which of the places it remembers is this one, if any.
    fn place(&self, at: &[f32; INPUTS]) -> Option<usize> {
        let far = |n: usize| self.known[n].0.iter().zip(at).fold(0f32, |a, (x, y)| a.max((x - y).abs()));
        (0..self.many).map(|n| (far(n), n)).min_by(|a, b| a.0.total_cmp(&b.0)).filter(|p| p.0 <= APART).map(|p| p.1)
    }

    /// How loud it is to be where its inputs have now been put: as it was there, or as if new if it never stood there.
    fn would(&self) -> f32 {
        self.place(self.player.told().0).map_or(NEW.0, |n| self.known[n].1)
    }

    /// It was so loud just now. What swells slowly is quiet for long and is not to be taken for silent: a place it knows falls by half in 15 s.
    fn learns(&mut self, peak: f32, falls: f32) {
        let at = *self.player.told().1;
        let n = self.place(&at).unwrap_or_else(|| {
            let n = self.next;
            (self.next, self.many) = ((n + 1) % PLACES, (self.many + 1).min(PLACES));
            self.known[n] = (at, 0.0);
            n
        });
        self.known[n].1 = peak.max(self.known[n].1 * falls);
    }

    fn counts(&self) -> f32 {
        let loud = match (self.heard && self.player.going(), self.awake) {
            (true, true) => self.loud.max(self.would()),
            (true, false) => self.would(),
            _ => self.loud,
        };
        let loud = loud.max(if self.new.0 > 0.0 { self.new.1 } else { 0.0 }).max(if self.player.by_chance() { NEW.0 } else { 0.0 });
        self.want[0].max(self.want[1]) * loud * self.matters * if self.awake { STAYS } else { 1.0 }
    }
}

/// ```
/// use sound_bench::{Patch, Player, Pool};
/// let mut pool = Pool::new(48000.0, 64, 12);           // room for 64 sounds, 12 at most heard at once
/// // Beside the audio thread: reading and loading ask for memory.
/// let mut shot = Player::new(48000.0, 1);
/// shot.load(&Patch::read(r#"{"name":"shot","knobs":{"1.kind":"tone"}}"#).unwrap());
/// let key = pool.add(shot).ok().unwrap();              // from here on nothing asks for memory
/// pool.ears(key, 0.5, 0.3);                            // how loud left and right: distance and direction
/// pool.player(key).unwrap().start(0.0, 1.0);
/// let (mut left, mut right) = ([0.0; 512], [0.0; 512]);
/// pool.render(&mut left, &mut right);
/// ```
pub struct Pool {
    rate: f32,
    most: usize,
    all: Vec<Option<One>>,
    /// How often each place was given away.
    turns: Vec<u32>,
    order: Vec<(f32, usize)>,
    out: [[f32; STEP]; 2],
    at: usize,
}

impl Pool {
    /// `room`: how many sounds it can hold, silent ones too. `most`: how many may be worked out at once.
    pub fn new(rate: f32, room: usize, most: usize) -> Self {
        Self { rate, most, all: (0..room).map(|_| None).collect(), turns: vec![0; room], order: Vec::with_capacity(room), out: [[0.0; STEP]; 2], at: STEP }
    }

    /// Puts a sound in, silent until it is started. Gives it back if there is no room.
    #[allow(clippy::result_large_err)]
    pub fn add(&mut self, player: Player) -> Result<Key, Player> {
        let Some(i) = self.all.iter().position(Option::is_none) else { return Err(player) };
        self.all[i] = Some(One { player, want: [1.0; 2], ears: [1.0; 2], matters: 1.0, awake: false, fade: 0.0, chosen: false, loud: 0.0, heard: false, new: (0.0, 0.0), known: [([0.0; INPUTS], 0.0); PLACES], many: 0, next: 0 });
        Ok(Key(i, self.turns[i]))
    }

    /// Takes it out at once; stop it first and wait until it is silent (`sounds`), or it clicks. To let go of a player gives memory back: not on the audio thread.
    pub fn remove(&mut self, key: Key) -> Option<Player> {
        self.one(key)?;
        self.turns[key.0] = self.turns[key.0].wrapping_add(1);
        self.all[key.0].take().map(|o| o.player)
    }

    fn one(&mut self, key: Key) -> Option<&mut One> {
        if self.turns.get(key.0) != Some(&key.1) {
            return None;
        }
        self.all[key.0].as_mut()
    }

    /// To start it, stop it and turn its inputs.
    pub fn player(&mut self, key: Key) -> Option<&mut Player> {
        self.one(key).map(|o| &mut o.player)
    }

    /// How loud it is at each ear, 0 to 1 and more: from here comes who is far. It goes there without a step.
    pub fn ears(&mut self, key: Key, left: f32, right: f32) {
        if let Some(o) = self.one(key).filter(|_| left.is_finite() && right.is_finite()) {
            o.want = [left.max(0.0), right.max(0.0)];
            if !o.awake {
                o.ears = o.want;
            }
        }
    }

    /// 1 if not said. What must not be lost, such as the player's own ship, counts for more: 10 is as if it were 20 dB louder.
    pub fn matters(&mut self, key: Key, by: f32) {
        if let Some(o) = self.one(key).filter(|_| by.is_finite()) {
            o.matters = by.max(0.0);
        }
    }

    /// How many may be worked out at once, from now on. Those too many fade.
    pub fn limit(&mut self, most: usize) {
        self.most = most;
    }

    /// Whether it is still to be heard, or would be if there were a place for it.
    pub fn sounds(&self, key: Key) -> bool {
        self.turns.get(key.0) == Some(&key.1) && self.all[key.0].as_ref().is_some_and(|o| o.player.sounds())
    }

    /// How many are being worked out.
    pub fn awake(&self) -> usize {
        self.all.iter().flatten().filter(|o| o.awake).count()
    }

    /// Fills both with all of them together. It is not held under 1: the game's own mixer does that.
    pub fn render(&mut self, left: &mut [f32], right: &mut [f32]) {
        for (l, r) in left.iter_mut().zip(right) {
            if self.at >= STEP {
                self.choose();
                self.step();
                self.at = 0;
            }
            (*l, *r) = (self.out[0][self.at], self.out[1][self.at]);
            self.at += 1;
        }
    }

    fn choose(&mut self) {
        self.order.clear();
        for (i, o) in self.all.iter_mut().enumerate() {
            let Some(o) = o else { continue };
            o.chosen = false;
            let (started, turned) = o.player.stirred();
            if started {
                o.new = (o.player.settles() + o.player.swells() + NEW.1, NEW.0);
            }
            if turned {
                (o.many, o.next) = (0, 0);
            }
            if o.player.sounds() {
                self.order.push((o.counts(), i));
            } else {
                (o.awake, o.fade, o.loud, o.heard, o.new, o.many, o.next) = (false, 0.0, 0.0, false, (0.0, 0.0), 0, 0);
            }
        }
        // Of two alike the one with the lower place, always: no taking turns.
        self.order.sort_unstable_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        for &(_, i) in self.order.iter().take(self.most) {
            self.all[i].iter_mut().for_each(|o| o.chosen = true);
        }
        let mut awake = self.awake();
        for &(_, i) in &self.order {
            let Some(o) = &mut self.all[i] else { continue };
            if o.awake {
                continue;
            }
            if o.chosen {
                // Its place may still be fading: then a moment later.
                if awake < self.most {
                    awake += 1;
                    o.awake = true;
                    // What only begins has its own beginning; what was asleep comes back softly.
                    o.fade = if o.heard { 0.0 } else { 1.0 };
                    if o.heard {
                        // As loud as was thought, until it has shown it.
                        let first = if o.place(o.player.told().0).is_none() { o.player.swells() } else { 0.0 };
                        o.new = (o.new.0.max(NEW.1 + first), o.new.1.max(o.would()));
                        o.loud = 0.0;
                        o.player.arrive();
                    }
                    o.heard = true;
                    o.ears = o.want;
                }
            } else if !o.player.going() {
                // A shot that nobody would hear is not kept for later.
                if o.heard { o.player.cut() } else { o.player.never() }
            }
        }
    }

    fn step(&mut self) {
        self.out = [[0.0; STEP]; 2];
        let by = STEP as f32 / (FADE * self.rate);
        for o in self.all.iter_mut().flatten().filter(|o| o.awake) {
            let mut heard = [[0.0; STEP]; 2];
            let [l, r] = &mut heard;
            o.player.render(l, r);
            let peak = heard.iter().flatten().fold(0f32, |a, x| a.max(x.abs()));
            // Falls by half in 0.2 s, what goes on by itself in 2 s, so that a pause between two beats does not cost it its place.
            let falls = if o.player.going() { 2.9 } else { 0.29 };
            o.loud = peak.max(o.loud * (-(STEP as f32) / (falls * self.rate)).exp());
            o.new.0 -= STEP as f32 / self.rate;
            if o.new.0 <= 0.0 {
                o.new.1 = 0.0;
            }
            if o.player.going() {
                o.learns(peak, (-(STEP as f32) / (21.6 * self.rate)).exp());
            }
            let (was, next) = (o.fade, (o.fade + if o.chosen { by } else { -by }).clamp(0.0, 1.0));
            for (s, side) in heard.iter().enumerate() {
                let (from, to) = (o.ears[s], o.ears[s] + (o.want[s] - o.ears[s]) * 0.08);
                o.ears[s] = to;
                for (i, x) in side.iter().enumerate() {
                    let t = (i + 1) as f32 / STEP as f32;
                    let f = was + (next - was) * t;
                    self.out[s][i] += x * (from + (to - from) * t) * f * f * (3.0 - 2.0 * f);
                }
            }
            o.fade = next;
            if next <= 0.0 && !o.chosen {
                o.awake = false;
                if !o.player.going() {
                    o.player.cut();
                }
            }
        }
    }
}
