//! Every knob there is, once. The page draws them from this list, the MCP server explains them from it, and the sound reads them by it.
use serde::Serialize;

pub const LAYERS: usize = 6;
pub const INPUTS: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Curve {
    Line,
    /// Even steps are even ratios: pitches and times.
    Log,
    /// Finer near nought.
    Square,
    /// One of `choices`.
    Choice,
    Whole,
}
use Curve::*;

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Knob {
    pub id: &'static str,
    pub label: &'static str,
    pub group: &'static str,
    pub unit: &'static str,
    pub min: f32,
    pub max: f32,
    #[serde(rename = "default")]
    pub def: f32,
    pub curve: Curve,
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    pub choices: &'static [&'static str],
    /// Which kinds of layer it does something for; empty for all.
    #[serde(rename = "for", skip_serializing_if = "<[_]>::is_empty")]
    pub only: &'static [&'static str],
    pub help: &'static str,
}

const fn k(group: &'static str, id: &'static str, label: &'static str, unit: &'static str, range: [f32; 3], curve: Curve, help: &'static str) -> Knob {
    Knob { id, label, group, unit, min: range[0], max: range[1], def: range[2], curve, choices: &[], only: &[], help }
}
impl Knob {
    const fn only(mut self, only: &'static [&'static str]) -> Self {
        self.only = only;
        self
    }
    const fn pick(mut self, choices: &'static [&'static str]) -> Self {
        self.choices = choices;
        self.max = choices.len() as f32 - 1.0;
        self.curve = Choice;
        self
    }
    /// Where a value stands between the least and the most, 0 to 1, as the knob is turned.
    pub fn turn(&self, v: f32) -> f32 {
        let v = v.clamp(self.min, self.max);
        match self.curve {
            Log => (v / self.min).ln() / (self.max / self.min).ln(),
            Square => ((v - self.min) / (self.max - self.min)).sqrt(),
            _ => (v - self.min) / (self.max - self.min),
        }
    }
    pub fn value(&self, turn: f32) -> f32 {
        let t = turn.clamp(0.0, 1.0);
        match self.curve {
            Log => self.min * (self.max / self.min).powf(t),
            Square => self.min + (self.max - self.min) * t * t,
            Line => self.min + (self.max - self.min) * t,
            Choice | Whole => (self.min + (self.max - self.min) * t).round(),
        }
    }
    pub fn steps(&self) -> bool {
        matches!(self.curve, Choice | Whole)
    }
}

const TUNED: &[&str] = &["tone", "fm", "struck", "sparks", "plaits", "wave"];
const ENV: &[&str] = &["tone", "noise", "fm", "sparks", "print", "plaits", "wave", "sample"];
const BENT: &[&str] = &["tone", "fm", "struck", "sparks", "plaits", "wave", "sample"];
const PS: &[&str] = &["print", "sample"];
const R: &[&str] = &["sample"];
const T: &[&str] = &["tone"];
const O: &[&str] = &["tone", "wave"];
const V: &[&str] = &["wave"];
const F: &[&str] = &["fm"];
const S: &[&str] = &["struck"];
const G: &[&str] = &["sparks"];
const M: &[&str] = &["plaits"];

macro_rules! table {
    ($(#[$m:meta])* $name:ident, $count:ident, $en:ident: $($key:ident = $knob:expr;)*) => {
        #[allow(non_camel_case_types, dead_code)]
        #[derive(Clone, Copy)]
        pub enum $en { $($key),* }
        $(#[$m])*
        pub const $name: &[Knob] = &[$($knob),*];
        pub const $count: usize = $name.len();
    };
}

table! { WHOLE, WHOLES, W:
    level = k("play", "level", "Level", "dB", [-40.0, 12.0, 0.0], Line, "How loud the whole sound is");
    hold = k("play", "hold", "Held for", "s", [0.01, 10.0, 0.3], Log, "How long the trigger is held when the game plays it once; then every layer is let go");
    loops = k("play", "loops", "Goes on", "", [0.0, 1.0, 0.0], Choice, "Goes on until it is stopped: engines, hums, beams").pick(&["no", "yes"]);
    ease = k("play", "ease", "Input ease", "s", [0.005, 2.0, 0.08], Log, "How slowly the sound follows its inputs, such as the throttle");
    vary_pitch = k("play", "vary_pitch", "Vary pitch", "st", [0.0, 12.0, 0.0], Square, "Each play is up to this many semitones higher or lower");
    vary_level = k("play", "vary_level", "Vary level", "dB", [0.0, 12.0, 0.0], Line, "Each play is up to this much softer");
    vary_time = k("play", "vary_time", "Vary time", "", [0.0, 0.5, 0.0], Line, "Each play is up to this share longer or shorter");
    lfo1_rate = k("lfo1", "lfo1.rate", "Rate", "Hz", [0.01, 60.0, 5.0], Log, "How fast the first wobble goes");
    lfo1_shape = k("lfo1", "lfo1.shape", "Shape", "", [0.0, 1.0, 0.0], Choice, "wander is a slow random drift, steps jump, drawn is as you draw it").pick(&["sine", "triangle", "saw", "square", "steps", "wander", "drawn", "drawn smooth"]);
    lfo2_rate = k("lfo2", "lfo2.rate", "Rate", "Hz", [0.01, 60.0, 0.7], Log, "How fast the second wobble goes");
    lfo2_shape = k("lfo2", "lfo2.shape", "Shape", "", [0.0, 1.0, 5.0], Choice, "wander is a slow random drift, steps jump, drawn is as you draw it").pick(&["sine", "triangle", "saw", "square", "steps", "wander", "drawn", "drawn smooth"]);
    lfo3_rate = k("lfo3", "lfo3.rate", "Rate", "Hz", [0.01, 60.0, 17.0], Log, "How fast the third wobble goes");
    lfo3_shape = k("lfo3", "lfo3.shape", "Shape", "", [0.0, 1.0, 5.0], Choice, "wander is a slow random drift, steps jump, drawn is as you draw it").pick(&["sine", "triangle", "saw", "square", "steps", "wander", "drawn", "drawn smooth"]);
    sweep_rise = k("sweep", "sweep.rise", "Rise", "s", [0.001, 10.0, 0.01], Log, "How long the sweep takes to climb from 0 to 1 after the start");
    sweep_fall = k("sweep", "sweep.fall", "Fall", "s", [0.003, 10.0, 0.4], Log, "How long it takes to die away again; at 10 s it stays up");
    env1_attack = k("env1", "env1.attack", "Attack", "s", [0.001, 10.0, 0.05], Log, "How long the first envelope takes to climb");
    env1_decay = k("env1", "env1.decay", "Decay", "s", [0.005, 15.0, 0.6], Log, "How long it then falls");
    env1_sustain = k("env1", "env1.sustain", "Sustain", "", [0.0, 1.0, 0.0], Line, "Where it stops while the sound is held");
    env1_release = k("env1", "env1.release", "Release", "s", [0.005, 15.0, 0.4], Log, "How long it falls once let go");
    env2_attack = k("env2", "env2.attack", "Attack", "s", [0.001, 10.0, 0.5], Log, "How long the second envelope takes to climb");
    env2_decay = k("env2", "env2.decay", "Decay", "s", [0.005, 15.0, 0.6], Log, "How long it then falls");
    env2_sustain = k("env2", "env2.sustain", "Sustain", "", [0.0, 1.0, 1.0], Line, "Where it stops while the sound is held");
    env2_release = k("env2", "env2.release", "Release", "s", [0.005, 15.0, 0.4], Log, "How long it falls once let go");
    eq_low = k("eq", "eq.low", "Low", "dB", [-24.0, 18.0, 0.0], Line, "Everything under about 200 Hz");
    eq_mid = k("eq", "eq.mid", "Mid", "dB", [-24.0, 18.0, 0.0], Line, "A broad hump or hollow");
    eq_mid_at = k("eq", "eq.mid_at", "Mid at", "Hz", [150.0, 8000.0, 1000.0], Log, "Where the hump sits");
    eq_high = k("eq", "eq.high", "High", "dB", [-24.0, 18.0, 0.0], Line, "Everything over about 4 kHz");
    crush_bits = k("crush", "crush.bits", "Bits", "", [2.0, 16.0, 16.0], Line, "Fewer bits, more grit; 16 is off");
    crush_rate = k("crush", "crush.rate", "Rate", "Hz", [400.0, 48000.0, 48000.0], Log, "Fewer samples a second, more ringing; 48000 is off");
    swirl_mix = k("swirl", "swirl.mix", "Mix", "", [0.0, 1.0, 0.0], Line, "A flanger: the jet-like whoosh of a sound beside its own late copy");
    swirl_rate = k("swirl", "swirl.rate", "Rate", "Hz", [0.02, 12.0, 0.3], Log, "How fast it goes round");
    swirl_depth = k("swirl", "swirl.depth", "Depth", "", [0.0, 1.0, 0.6], Line, "How far it goes");
    swirl_feedback = k("swirl", "swirl.feedback", "Feedback", "", [-0.95, 0.95, 0.4], Line, "How sharply it rings");
    chorus_mix = k("chorus", "chorus.mix", "Mix", "", [0.0, 1.0, 0.0], Line, "Late copies that drift: wide, warm, many");
    chorus_rate = k("chorus", "chorus.rate", "Rate", "Hz", [0.03, 8.0, 0.4], Log, "How fast they drift");
    chorus_depth = k("chorus", "chorus.depth", "Depth", "", [0.0, 1.0, 0.4], Line, "How far they drift: shimmer, then seasick");
    phaser_mix = k("phaser", "phaser.mix", "Mix", "", [0.0, 1.0, 0.0], Line, "Hollows that swim up and down through the sound");
    phaser_rate = k("phaser", "phaser.rate", "Rate", "Hz", [0.02, 12.0, 0.25], Log, "How fast they swim");
    phaser_depth = k("phaser", "phaser.depth", "Depth", "", [0.0, 1.0, 0.5], Line, "How far they swim");
    phaser_feedback = k("phaser", "phaser.feedback", "Feedback", "", [-0.9, 0.9, 0.4], Line, "How sharp they are");
    phaser_at = k("phaser", "phaser.at", "Around", "Hz", [60.0, 8000.0, 700.0], Log, "The middle of where they swim");
    bands_mix = k("bands", "bands.mix", "Amount", "", [0.0, 1.0, 0.0], Line, "Loud parts down and soft parts up, in low, middle and high each by itself: huge, in your face");
    bands_quick = k("bands", "bands.quick", "Speed", "", [0.0, 1.0, 0.6], Line, "How soon it lets go again: breathing, then gritty");
    bands_low = k("bands", "bands.low", "Low", "dB", [-18.0, 12.0, 0.0], Line, "What lies under 130 Hz, afterwards");
    bands_middle = k("bands", "bands.middle", "Middle", "dB", [-18.0, 12.0, 0.0], Line, "What lies between, afterwards");
    bands_high = k("bands", "bands.high", "High", "dB", [-18.0, 12.0, 0.0], Line, "What lies over 2500 Hz, afterwards");
    echo_mix = k("echo", "echo.mix", "Mix", "", [0.0, 1.0, 0.0], Line, "How loud the echoes are");
    echo_time = k("echo", "echo.time", "Time", "s", [0.01, 1.5, 0.22], Log, "From one echo to the next");
    echo_feedback = k("echo", "echo.feedback", "Feedback", "", [0.0, 0.95, 0.35], Line, "How many there are");
    echo_tone = k("echo", "echo.tone", "Tone", "Hz", [300.0, 16000.0, 4000.0], Log, "Each echo is duller than the last, above this");
    depth_mix = k("depth", "depth.mix", "Depth", "", [0.0, 1.0, 0.0], Line, "Puts the sound in front of something: near reflections, other ones left than right, and some of it to the room");
    depth_size = k("depth", "depth.size", "Distance", "", [0.0, 1.0, 0.4], Line, "How far off the things are that throw it back");
    depth_move = k("depth", "depth.move", "Movement", "", [0.0, 1.0, 0.35], Line, "How much the reflections drift: alive, then seasick");
    depth_weight = k("depth", "depth.weight", "Weight", "", [0.0, 1.0, 0.0], Line, "Thickens what lies under 160 Hz, so that it is felt, and heard on small speakers too");
    room_level = k("room", "room.level", "Level", "", [0.0, 1.0, 0.5], Line, "What the room gives back of whatever the layers send to it. In the game the place itself echoes too, so keep it small");
    room_size = k("room", "room.size", "Size", "", [0.0, 1.0, 0.45], Line, "From a locker to a hangar");
    room_decay = k("room", "room.decay", "Decay", "s", [0.1, 15.0, 1.4], Log, "How long it rings");
    room_damp = k("room", "room.damp", "Damp", "", [0.0, 1.0, 0.4], Line, "How soon the high notes die in it");
    out_drive = k("out", "out.drive", "Drive", "", [0.0, 1.0, 0.0], Square, "Pushes the whole sound against a soft ceiling");
    out_squash = k("out", "out.squash", "Squash", "", [0.0, 1.0, 0.0], Line, "Evens out loud and soft: denser, bigger");
    out_low_cut = k("out", "out.low_cut", "Low cut", "Hz", [10.0, 2000.0, 20.0], Log, "Takes away what lies under this");
    out_width = k("out", "out.width", "Width", "", [0.0, 2.0, 1.0], Line, "0 is mono, 1 as made. The game places a sound in the world, so what must be placed exactly should be narrow");
    lfo1_once = k("lfo1", "lfo1.once", "Goes", "", [0.0, 1.0, 0.0], Choice, "Round and round, or once a play and then it stays where it ended").pick(&["round", "once"]);
    lfo2_once = k("lfo2", "lfo2.once", "Goes", "", [0.0, 1.0, 0.0], Choice, "Round and round, or once a play and then it stays where it ended").pick(&["round", "once"]);
    lfo3_once = k("lfo3", "lfo3.once", "Goes", "", [0.0, 1.0, 0.0], Choice, "Round and round, or once a play and then it stays where it ended").pick(&["round", "once"]);
    glide = k("play", "glide", "Glide", "s", [0.0, 2.0, 0.0], Square, "How long a note takes to slide there from the one before, if that still sounds: old lead synths");
}

table! {
    /// The knobs of one layer; there are `LAYERS` of these after the whole sound's. In a file they are called `1.pitch` to `6.pitch`.
    LAYER, LAYER_COUNT, L:
    kind = k("source", "kind", "Source", "", [0.0, 1.0, 0.0], Choice, "What makes the sound: tone (saws and pulses), noise, fm (metallic, alien), struck (things that ring), sparks (crackle, debris), print (noise shaped by a measured recording), plaits (24 engines of a well-known synthesizer), wave (glides through a table of waves and warps them), sample (plays recorded takes that lie in the sound: the one nearest to the note, several of one note by turns)").pick(&["off", "tone", "noise", "fm", "struck", "sparks", "print", "plaits", "wave", "sample"]);
    level = k("mix", "level", "Level", "dB", [-60.0, 12.0, -6.0], Line, "How loud this layer is; -60 is silent");
    pan = k("mix", "pan", "Pan", "", [-1.0, 1.0, 0.0], Line, "Left to right");
    room = k("mix", "room", "To room", "", [0.0, 1.0, 0.0], Line, "How much of it goes to the room");
    pitch = k("pitch", "pitch", "Pitch", "Hz", [16.0, 12000.0, 220.0], Log, "Where its note begins").only(TUNED);
    bend = k("pitch", "bend", "Bend", "st", [-72.0, 72.0, 0.0], Line, "By how many semitones the note slides away after the start: -36 is a laser, +19 a charge").only(BENT);
    bend_time = k("pitch", "bend_time", "Bend time", "s", [0.003, 8.0, 0.15], Log, "How long the slide takes").only(BENT);
    tracks = k("pitch", "tracks", "Tracks", "", [0.0, 1.0, 1.0], Choice, "Whether this layer moves when the sound is played higher or lower").pick(&["no", "yes"]);
    shape = k("source", "shape", "Shape", "", [0.0, 3.0, 2.0], Line, "0 sine, 1 triangle, 2 saw, 3 pulse, and all between").only(T);
    width = k("source", "width", "Pulse width", "", [0.03, 0.97, 0.5], Line, "Thin and nasal to hollow; only near shape 3").only(T);
    voices = k("source", "voices", "Voices", "", [1.0, 16.0, 1.0], Whole, "How many copies, slightly out of tune").only(O);
    detune = k("source", "detune", "Detune", "ct", [0.0, 100.0, 14.0], Square, "How far the copies are apart, in hundredths of a semitone").only(O);
    spread = k("source", "spread", "Spread", "", [0.0, 1.0, 0.3], Line, "How wide it is from left to right").only(&["tone", "noise", "sparks", "plaits", "wave"]);
    color = k("source", "color", "Colour", "", [0.0, 1.0, 0.5], Line, "Noise: rumble, 0.5 pink, 1 hiss. Sparks: from pure pips to clicks of noise").only(&["noise", "sparks"]);
    ratio = k("source", "ratio", "Ratio", "x", [0.1, 16.0, 1.41], Log, "The second tone against the first: whole numbers ring true, others clang").only(F);
    index = k("source", "index", "Depth", "", [0.0, 24.0, 3.0], Square, "How hard the second tone shakes the first: brighter and rougher").only(F);
    index_fall = k("source", "index_fall", "Depth fall", "s", [0.003, 8.0, 0.25], Log, "How soon that dies away").only(F);
    index_rest = k("source", "index_rest", "Depth left", "", [0.0, 1.0, 0.1], Line, "What share of it stays").only(F);
    feedback = k("source", "feedback", "Feedback", "", [0.0, 1.0, 0.0], Line, "The second tone shakes itself, up to a scream").only(F);
    material = k("source", "material", "Material", "", [0.0, 3.0, 2.0], Line, "0 wood, 1 glass, 2 metal plate, 3 bell, and all between").only(S);
    ring = k("source", "ring", "Ring", "s", [0.01, 15.0, 0.8], Log, "How long its lowest note rings").only(S);
    bright = k("source", "bright", "Hardness", "", [0.0, 1.0, 0.5], Line, "Struck with felt, or with steel").only(S);
    rate = k("source", "rate", "How many", "/s", [0.5, 2000.0, 40.0], Log, "Sparks a second").only(G);
    spark = k("source", "spark", "Length", "s", [0.000_5, 0.5, 0.008], Log, "How long each one rings").only(G);
    scatter = k("source", "scatter", "Scatter", "st", [0.0, 48.0, 14.0], Line, "How far their notes lie apart").only(G);
    stretch = k("source", "stretch", "Stretch", "x", [0.1, 10.0, 1.0], Log, "Longer or shorter than what was measured or recorded, and no lower or higher for it").only(PS);
    shift = k("source", "shift", "Shift", "st", [-36.0, 36.0, 0.0], Line, "Higher or lower than what was measured or recorded").only(PS);
    from = k("source", "from", "Begins at", "s", [0.0, 600.0, 0.0], Square, "How far into the recording it begins").only(R);
    way = k("source", "way", "Is a", "", [0.0, 1.0, 0.0], Choice, "What the recording is, for when it is made longer or shorter, as to follow the tempo of a song: a voice or single notes, drums, or music with chords").pick(&["voice", "drums", "music"]).only(R);
    delay = k("shape", "delay", "Delay", "s", [0.0, 3.0, 0.0], Square, "Begins so much later");
    attack = k("shape", "attack", "Attack", "s", [0.000_3, 8.0, 0.002], Log, "How long it takes to come up").only(ENV);
    stay = k("shape", "stay", "Stay", "s", [0.0, 4.0, 0.0], Square, "How long it stays all the way up").only(ENV);
    decay = k("shape", "decay", "Decay", "s", [0.005, 15.0, 0.4], Log, "How long it then takes to fall by 60 dB").only(ENV);
    sustain = k("shape", "sustain", "Sustain", "", [0.0, 1.0, 0.0], Square, "Where it stops falling while it is held").only(ENV);
    release = k("shape", "release", "Release", "s", [0.005, 15.0, 0.15], Log, "How long it takes to fall by 60 dB once let go").only(ENV);
    filter = k("filter", "filter", "Filter", "", [0.0, 1.0, 0.0], Choice, "low lets low notes through, high the high ones, band a strip, notch all but a strip. ladder is warm and squelches, comb rings like a tube, vowel speaks (cutoff goes a, e, i, o, u), phaser swims").pick(&["off", "low", "high", "band", "notch", "ladder", "comb", "vowel", "phaser"]);
    cutoff = k("filter", "cutoff", "Cutoff", "Hz", [20.0, 20000.0, 2000.0], Log, "Where the filter begins");
    cutoff_bend = k("filter", "cutoff_bend", "Slide", "oct", [-8.0, 8.0, 0.0], Line, "By how many octaves it slides away after the start");
    cutoff_time = k("filter", "cutoff_time", "Slide time", "s", [0.003, 8.0, 0.2], Log, "How long that takes");
    q = k("filter", "q", "Resonance", "", [0.3, 40.0, 0.8], Log, "How sharply it rings at the cutoff");
    drive = k("grit", "drive", "Drive", "", [0.0, 1.0, 0.0], Line, "Pushes this layer against a soft ceiling: fuller, then torn");
    robot = k("grit", "robot", "Ring mod", "", [0.0, 1.0, 0.0], Line, "Multiplies it by a steady tone: robots, force fields");
    robot_at = k("grit", "robot_at", "Ring mod at", "Hz", [1.0, 6000.0, 90.0], Log, "That tone's note; under 20 Hz it flutters");
    pipe = k("grit", "pipe", "Pipe", "", [0.0, 0.98, 0.0], Line, "Rings as in a tube: nozzles, barrels, vents");
    pipe_at = k("grit", "pipe_at", "Pipe at", "Hz", [24.0, 4000.0, 160.0], Log, "The tube's own note: long tubes are low");
    engine = k("source", "engine", "Engine", "", [0.0, 1.0, 16.0], Choice, "Which of the Plaits engines. The dx7s, string, modal and the drums are struck once; the others go on").only(M).pick(crate::engines::NAMES);
    harmonics = k("source", "harmonics", "Harmonics", "", [0.0, 1.0, 0.5], Line, "Each engine's main character: how far its parts lie apart, or which of its kinds it is").only(M);
    timbre = k("source", "timbre", "Timbre", "", [0.0, 1.0, 0.5], Line, "From dark to bright, in each engine's own way").only(M);
    morph = k("source", "morph", "Morph", "", [0.0, 1.0, 0.5], Line, "From one side of the engine to the other; how long the struck ones ring").only(M);
    table = k("source", "table", "Table", "", [0.0, 1.0, 0.0], Choice, "Which row of waves").only(V).pick(crate::tables::NAMES);
    place = k("source", "place", "Position", "", [0.0, 1.0, 0.3], Line, "Where in the table: let something move this, and the sound comes alive").only(V);
    warp = k("source", "warp", "Warp", "", [0.0, 1.0, 0.0], Choice, "sync tears, bend leans, squeeze sharpens, mirror folds it back, fm growls, steps makes it digital").only(V).pick(crate::tables::WARPS);
    warp_by = k("source", "warp_by", "Warp by", "", [0.0, 1.0, 0.3], Line, "How hard").only(V);
    fan = k("source", "fan", "Fan", "", [0.0, 1.0, 0.15], Line, "The voices stand at different places in the table: thicker").only(V);
    heat = k("filter", "heat", "Heat", "", [0.0, 1.0, 0.0], Line, "Pushes the sound into the filter: warm, then burning");
    drift = k("source", "drift", "Drift", "ct", [0.0, 50.0, 0.0], Square, "How far each voice wanders out of tune by itself, slowly and never the same: old circuits. 3 is well kept, 15 is worn").only(O);
}

pub const COUNT: usize = WHOLES + LAYERS * LAYER_COUNT;

pub fn knob(i: usize) -> &'static Knob {
    if i < WHOLES { &WHOLE[i] } else { &LAYER[(i - WHOLES) % LAYER_COUNT] }
}

/// Of layer 0 to 5.
pub fn of(layer: usize, l: L) -> usize {
    WHOLES + layer * LAYER_COUNT + l as usize
}

/// The number of `room.size`, `3.pitch` and the like.
pub fn find(id: &str) -> Option<usize> {
    if let Some((n, rest)) = id.split_once('.')
        && let Ok(n) = n.parse::<usize>()
    {
        let at = LAYER.iter().position(|k| k.id == rest)?;
        return (1..=LAYERS).contains(&n).then(|| WHOLES + (n - 1) * LAYER_COUNT + at);
    }
    WHOLE.iter().position(|k| k.id == id)
}

/// What can move a knob by itself, after the inputs. An input goes by its own name.
pub const SOURCES: [&str; 8] = ["lfo1", "lfo2", "lfo3", "sweep", "chance", "env1", "env2", "touch"];

/// The whole list as JSON, for whoever is not Rust.
pub fn schema() -> String {
    #[derive(Serialize)]
    struct All {
        layers: usize,
        inputs: usize,
        routes: usize,
        stack: usize,
        bands: Vec<f32>,
        sources: [&'static str; SOURCES.len()],
        whole: &'static [Knob],
        layer: &'static [Knob],
    }
    let all = All { layers: LAYERS, inputs: INPUTS, routes: crate::patch::ROUTES, stack: crate::patch::STACK, bands: crate::patch::bands().to_vec(), sources: SOURCES, whole: WHOLE, layer: LAYER };
    serde_json::to_string(&all).unwrap_or_default()
}
