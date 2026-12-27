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
