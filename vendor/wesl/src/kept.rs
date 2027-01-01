//! Mindtide: finished texts are kept on disk, so that the next start does not put them together again (#312).
//!
//! Off until the game names a folder. One file for one shader with one set of settings. It says which files the text was made
//! from, each with a sum over its content, and is only used while every one of them still reads the same. A file that is broken,
//! half written or of another make counts as not there: the text is made anew, and nobody hears of it.

use std::{
    borrow::Cow,
    cell::RefCell,
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::{
        Mutex,
        atomic::{AtomicU64, Ordering::Relaxed},
    },
    time::{Duration, SystemTime},
};

use wgsl_parse::syntax::{ModulePath, PathOrigin, TranslationUnit};

use crate::{CompileOptions, CompileResult, Constants, Features, Resolver, error::ResolveError, pass::Module};

/// Which compiler made the texts: a sum over its source and the versions of what it is built on. A test in the game's
/// `src/shaders.rs` works it out again and says what belongs here.
pub const COMPILER: &str = "0a60607af5279a38795a4e1d1251caa5";

/// The shape of these files. Another number, and all old ones are made anew.
const FORM: &str = "mindtide text 1";
/// A file that was used is marked so, but not more than once in such a time.
const MARKED: Duration = Duration::from_secs(20 * 3600);

static FOLDER: Mutex<Option<PathBuf>> = Mutex::new(None);
static FOUND: AtomicU64 = AtomicU64::new(0);
static PARTS: AtomicU64 = AtomicU64::new(0);

/// From now on finished texts are kept in this folder, and taken from it. None: no longer.
pub fn keep_texts(folder: Option<PathBuf>) {
    let folder = folder.filter(|f| std::fs::create_dir_all(f).is_ok());
    if let Ok(mut now) = FOLDER.lock() {
        *now = folder;
    }
}

/// How many texts were there already.
pub fn found() -> u64 {
    FOUND.load(Relaxed)
}

fn folder() -> Option<PathBuf> {
    FOLDER.lock().ok()?.clone()
}

/// A sum of 128 bits. Not against somebody who means harm, only against chance: no step loses anything of what came before it.
pub fn sum(bytes: &[u8]) -> u128 {
    let (mut a, mut b) = (0x9E37_79B9_7F4A_7C15_u64, 0xC2B2_AE3D_27D4_EB4F_u64);
    let mut take = |word: u64| {
        a = (a ^ word).wrapping_mul(0xFF51_AFD7_ED55_8CCD);
        a ^= a >> 32;
        b = (b.rotate_left(23) ^ word).wrapping_mul(0xC4CE_B9FE_1A85_EC53);
        b ^= b >> 29;
    };
    let words = bytes.chunks_exact(8);
    let rest = words.remainder();
    for word in words {
        take(u64::from_le_bytes(word.try_into().unwrap()));
    }
    let mut last = [0; 8];
    last[..rest.len()].copy_from_slice(rest);
    take(u64::from_le_bytes(last));
    take(bytes.len() as u64);
    take(0);
    (u128::from(a) << 64) | u128::from(b)
}

/// Writes down what the compiler asks for and what it is told.
pub(crate) struct Listens<'a, R> {
    of: &'a R,
    heard: RefCell<BTreeMap<String, Option<u128>>>,
}

impl<'a, R: Resolver> Listens<'a, R> {
    pub(crate) fn new(of: &'a R) -> Self {
        Self { of, heard: RefCell::default() }
    }
}

impl<R: Resolver> Resolver for Listens<'_, R> {
    fn resolve_source<'a>(&'a self, path: &ModulePath) -> Result<Cow<'a, str>, ResolveError> {
        let got = self.of.resolve_source(path);
        self.heard.borrow_mut().insert(path.to_string(), got.as_ref().ok().map(|text| sum(text.as_bytes())));
        got
    }
    fn display_name(&self, path: &ModulePath) -> Option<String> {
        self.of.display_name(path)
    }
    fn fs_path(&self, path: &ModulePath) -> Result<PathBuf, ResolveError> {
        self.of.fs_path(path)
    }
    fn module_path(&self, path: &Path) -> Result<ModulePath, ResolveError> {
        self.of.module_path(path)
    }
    fn canonical_path(&self, path: &ModulePath) -> ModulePath {
        self.of.canonical_path(path)
    }
}

/// The file for this shader with these settings. None: nothing is kept, or something in the settings has no order of its own.
pub(crate) fn place(main: &ModulePath, options: &CompileOptions, checked: bool, resolver: &impl Resolver) -> Option<PathBuf> {
    let folder = folder()?;
    if options.constants != Constants::default() || !options.dependencies.is_empty() {
        return None;
    }
    // Names and whether they are said lie in a hash map, in another order every time.
    let mut flags: Vec<_> = options.features.flags.iter().map(|(name, is)| format!("{name}={is:?}")).collect();
    flags.sort();
    let others = CompileOptions { features: Features { default: options.features.default, ..Default::default() }, ..options.clone() };
    // Numbers that come from outside: two programs may differ by nothing else, and each is to have its own file.
    let numbers = resolver.resolve_source(&ModulePath::new(PathOrigin::Package("constants".into()), vec![])).unwrap_or_default();
    let all = format!("{FORM}\n{COMPILER}\n{main}\n{others:?}\n{checked}\n{}\n{numbers}", flags.join("\n"));
    Some(folder.join(format!("{:032x}.wgsl", sum(all.as_bytes()))))
}

/// The text that was kept there, if all it was made from still reads the same.
pub(crate) fn take(place: &Path, resolver: &impl Resolver) -> Option<CompileResult> {
    let file = String::from_utf8(std::fs::read(place).ok()?).ok()?;
    let (told, body) = file.split_once('\n')?;
    if told != format!("{:032x}", sum(body.as_bytes())) {
        return None;
    }
    let (form, body) = body.split_once('\n')?;
    let (many, mut body) = body.split_once('\n')?;
    let (heard, modules) = many.split_once(' ')?;
    let (heard, modules): (usize, usize) = (heard.parse().ok()?, modules.parse().ok()?);
    if form != FORM {
        return None;
    }
    let mut line = || {
        let (line, rest) = body.split_once('\n')?;
        body = rest;
        Some(line)
    };
    for _ in 0..heard {
        let (was, path) = line()?.split_once(' ')?;
        let now = resolver.resolve_source(&path.parse().ok()?).ok().map(|text| sum(text.as_bytes()));
        if was != written(now) {
            return None;
        }
    }
    let mut made = CompileResult::default();
    for _ in 0..modules {
        made.modules.push(Module::new(line()?.parse().ok()?, TranslationUnit::default()));
    }
    made.kept = Some(body.to_string());
    FOUND.fetch_add(1, Relaxed);
    mark(place);
    Some(made)
}

fn written(sum: Option<u128>) -> String {
    sum.map_or_else(|| "-".into(), |sum| format!("{sum:032x}"))
}

/// Used just now: `tidy` goes by that.
fn mark(place: &Path) {
    let old = |place: &Path| std::fs::metadata(place)?.modified();
    if old(place).is_ok_and(|then| then.elapsed().is_ok_and(|ago| ago > MARKED)) {
        let _ = std::fs::File::options().append(true).open(place).and_then(|file| file.set_modified(SystemTime::now()));
    }
}

/// Keeps a finished text. What goes wrong here only means that it is made again the next time.
pub(crate) fn put<R>(place: &Path, heard: Listens<'_, R>, made: &CompileResult) {
    let heard = heard.heard.into_inner();
    let modules: Vec<String> = made.modules.iter().map(|m| m.path.to_string()).collect();
    // What does not come back as it was written cannot be asked for again.
    let same = |path: &str| path.parse::<ModulePath>().is_ok_and(|read| read.to_string() == path) && !path.contains('\n');
    if !heard.keys().chain(&modules).all(|path| same(path)) {
        return;
    }
    let mut body = format!("{FORM}\n{} {}\n", heard.len(), modules.len());
    for (path, sum) in &heard {
        body += &format!("{} {path}\n", written(*sum));
    }
    for path in &modules {
        body += &format!("{path}\n");
    }
    body += &made.to_string();
    let part = place.with_extension(format!("{}-{}.part", std::process::id(), PARTS.fetch_add(1, Relaxed)));
    let all = format!("{:032x}\n{body}", sum(body.as_bytes()));
    if std::fs::write(&part, all).and_then(|()| std::fs::rename(&part, place)).is_err() {
        let _ = std::fs::remove_file(&part);
    }
}

/// Away with what has not been used for so long, and with the oldest beyond so many. Only files of ours are looked at.
pub fn tidy(unused: Duration, most: usize) {
    let Some(files) = folder().and_then(|folder| std::fs::read_dir(folder).ok()) else { return };
    let mut texts = Vec::new();
    for file in files.flatten() {
        let Ok(ago) = file.metadata().and_then(|m| m.modified()).map(|then| then.elapsed().unwrap_or_default()) else { continue };
        let name = file.file_name().to_string_lossy().into_owned();
        let ours = name.len() > 32 && name.as_bytes()[..32].iter().all(u8::is_ascii_hexdigit);
        if ours && name.ends_with(".wgsl") {
            texts.push((ago, file.path()));
        } else if ours && name.ends_with(".part") && ago > MARKED {
            let _ = std::fs::remove_file(file.path());
        }
    }
    texts.sort();
    for (n, (ago, path)) in texts.iter().enumerate() {
        if n >= most || *ago > unused {
            let _ = std::fs::remove_file(path);
        }
    }
}
