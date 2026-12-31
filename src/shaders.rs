//! Reads every shader file the way the engine does, without a graphics card.
//!
//! On 27 December a merge lost one brace of `painted.wesl`. The program was built, its tests and all
//! walks passed, and nothing but sky and sea was drawn: that showed an hour later, in the pictures.
//!
//! This finds what cannot be read at all, whatever the features it is compiled with: the whole file is
//! parsed before any `@if` is looked at. It does not find a wrong type or a name that is missing. For
//! that the engine's own shaders would be needed, and the engine loads those only with a renderer.

use bevy::asset::AssetId;
use bevy::asset::uuid::Uuid;
use bevy::shader::{Shader, ShaderCache, ShaderCacheError, ShaderDefVal};

/// What is wrong with each of these files, if anything is. `files`: name and text.
fn faults(files: &[(String, String)]) -> Vec<String> {
    let mut cache = ShaderCache::<(), ()>::new((), |_, _, _| Ok(()));
    let id = |n: usize| AssetId::<Shader>::Uuid { uuid: Uuid::from_u128(n as u128 + 1) };
    for (n, (name, text)) in files.iter().enumerate() {
        cache.set_shader(id(n), Shader::from_wesl(text.clone(), format!("shaders/{name}")));
    }
    // The engine hands this one over itself (bevy_pbr); some shaders name it.
    let given = [ShaderDefVal::UInt("MATERIAL_BIND_GROUP".into(), 3)];
    let read = files.iter().enumerate().map(|(n, (name, _))| (name, cache.get(n, id(n), &given)));
    read.filter_map(|(name, got)| match got {
        // The file was read, and then something of the engine's was wanted, which is not here.
        Ok(_) | Err(ShaderCacheError::ShaderImportNotYetAvailable) => None,
        Err(e) => Some(format!("{name}: {e}")),
    })
    .collect()
}

fn ours() -> Vec<(String, String)> {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/shaders");
    let mut files: Vec<_> = std::fs::read_dir(folder)
        .expect("the shaders")
        .map(|f| f.unwrap().path())
        .filter(|f| f.extension().is_some_and(|e| e == "wesl"))
        .map(|f| (f.file_name().unwrap().to_string_lossy().into_owned(), std::fs::read_to_string(&f).unwrap()))
        .collect();
    files.sort();
    files
}

#[test]
fn every_shader_can_be_read() {
    let files = ours();
    assert!(files.len() > 10, "only {} shaders found", files.len());
    let faults = faults(&files);
    assert!(faults.is_empty(), "{}", faults.join("\n\n"));
}

/// What these files take from each other and is not there: `import super::air::{sky_at, ...}`. The test above stops at the first
/// thing that is missing, and if that is one of the engine's it says nothing of ours; which comes first is chance.
fn not_there(files: &[(String, String)]) -> Vec<String> {
    let mut missing = vec![];
    for (name, text) in files {
        for (from, what) in text.split("import super::").skip(1).filter_map(|rest| rest.split(';').next()?.split_once("::")) {
            let Some((_, theirs)) = files.iter().find(|(file, _)| file.strip_suffix(".wesl") == Some(from.trim())) else {
                missing.push(format!("{name}: no file {from}"));
                continue;
            };
            for one in what.trim_matches(['{', '}', ' ', '\n']).split(',').filter_map(|w| w.split_whitespace().next()) {
                let named = |line: &str| {
                    let words: Vec<&str> = line.split(|c: char| !c.is_alphanumeric() && c != '_').filter(|w| !w.is_empty()).collect();
                    words.iter().position(|w| ["fn", "const", "struct", "var", "alias", "override"].contains(w)).is_some_and(|i| words[i + 1..].iter().take(4).any(|w| *w == one))
                };
                if !theirs.lines().filter(|l| !l.starts_with([' ', '/'])).any(named) {
                    missing.push(format!("{name}: {from} has no {one}"));
                }
            }
        }
    }
    missing
}

#[test]
fn what_a_shader_takes_from_another_is_there() {
    let mut files = ours();
    assert!(files.iter().filter(|(_, text)| text.contains("import super::")).count() > 5);
    assert_eq!(not_there(&files), Vec::<String>::new());
    let air = files.iter_mut().find(|(name, _)| name == "air.wesl").unwrap();
    air.1 = air.1.replace("fn in_hall(", "fn in_the_hall(");
    assert!(not_there(&files).contains(&"ice.wesl: air has no in_hall".to_string()));
}

/// Or the test above would say nothing, whatever happened to a shader.
#[test]
fn a_lost_brace_is_found_in_every_shader() {
    let files = ours();
    for n in 0..files.len() {
        let mut broken = files.clone();
        let text = &mut broken[n].1;
        // The last brace that is not in a remark.
        let mut at = 0;
        let mut last = None;
        for line in text.split_inclusive('\n') {
            let code = line.split("//").next().unwrap();
            last = code.rfind('}').map(|i| at + i).or(last);
            at += line.len();
        }
        text.remove(last.expect("a brace"));
        let faults = faults(&broken);
        assert!(faults.iter().any(|f| f.starts_with(&files[n].0)), "{} without its last brace: {faults:?}", files[n].0);
    }
}

#[cfg(test)]
mod words {
    /// The language keeps these for itself: one of them as a name, and the whole file is not drawn, with a line in the log
    /// that nobody reads. It has happened with `new` and with `from`.
    const KEPT: &str = "NULL Self abstract active alignas alignof as asm asm_fragment async attribute auto await become cast catch class co_await co_return co_yield coherent column_major common compile compile_fragment concept const_cast consteval constexpr constinit crate debugger decltype delete demote demote_to_helper do dynamic_cast enum explicit export extends extern external fallthrough filter final finally friend from fxgroup get goto groupshared highp impl implements import inline instanceof interface layout lowp macro macro_rules match mediump meta mod module move mut mutable namespace new nil noexcept noinline nointerpolation non_coherent noncoherent noperspective null nullptr of operator package packoffset partial pass patch pixelfragment precise precision premerge priv protected pub public readonly ref regardless register reinterpret_cast require resource restrict self set shared sizeof smooth snorm static static_assert static_cast std subroutine super target template this thread_local throw trait try type typedef typeid typename typeof union unless unorm unsafe unsized use using varying virtual volatile wgsl where with writeonly yield";

    #[test]
    fn no_name_is_a_word_of_the_language() {
        let mut wrong = Vec::new();
        for file in std::fs::read_dir("assets/shaders").unwrap().map(|f| f.unwrap().path()) {
            if file.extension().is_none_or(|e| e != "wesl" && e != "wgsl") {
                continue;
            }
            for (n, line) in std::fs::read_to_string(&file).unwrap().lines().enumerate() {
                let code = line.split("//").next().unwrap_or("");
                let words: Vec<&str> = code.split(|c: char| !(c.is_alphanumeric() || c == '_')).filter(|w| !w.is_empty()).collect();
                for two in words.windows(2) {
                    if ["let", "var", "const", "fn"].contains(&two[0]) && KEPT.split(' ').any(|k| k == two[1]) {
                        wrong.push(format!("{}:{}: {}", file.display(), n + 1, two[1]));
                    }
                }
                // Fields and what a function is given.
                for (at, _) in code.match_indices(':') {
                    let name = code[..at].trim_end().rsplit(|c: char| !(c.is_alphanumeric() || c == '_')).next().unwrap_or("");
                    if !name.is_empty() && !code[at..].starts_with("::") && !code[..at].ends_with(':') && KEPT.split(' ').any(|k| k == name) {
                        wrong.push(format!("{}:{}: {name}", file.display(), n + 1));
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }
}
