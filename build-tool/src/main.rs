use serde::Deserialize;
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs, io,
    path::{Component, Path, PathBuf},
    process::Command,
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
type Files = BTreeMap<PathBuf, Vec<u8>>;

#[derive(Deserialize)]
struct Graph {
    packages: Vec<Package>,
    workspace_members: Vec<String>,
    resolve: Resolve,
}
#[derive(Deserialize)]
struct Package {
    name: String,
    id: String,
    manifest_path: PathBuf,
    metadata: Value,
}
#[derive(Deserialize)]
struct Resolve {
    nodes: Vec<Node>,
}
#[derive(Deserialize)]
struct Node {
    id: String,
    deps: Vec<Dependency>,
}
#[derive(Deserialize)]
struct Dependency {
    pkg: String,
    dep_kinds: Vec<Kind>,
}
#[derive(Deserialize)]
struct Kind {
    kind: Option<String>,
}
#[derive(Deserialize)]
struct Plugin {
    #[serde(default)]
    controls: Vec<erosion_build::Contract>,
    version: u32,
    id: String,
    android: Native,
    ios: Native,
}
#[derive(Deserialize)]
struct Native {
    sources: PathBuf,
    #[serde(default)]
    entry: String,
}

fn identifier(s: &str) -> bool {
    s.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
}
fn plugin_id(s: &str) -> bool {
    s.contains(['-', '.'])
        && !s.starts_with("erosion.")
        && s.split(['-', '.']).all(|part| {
            part.starts_with(|c: char| c.is_ascii_lowercase())
                && part
                    .bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        })
}

fn sources(dir: &Path, base: &Path, prefix: &Path, ext: &str, files: &mut Files) -> Result<usize> {
    let mut count = 0;
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let kind = entry.file_type()?;
        if kind.is_dir() {
            count += sources(&path, base, prefix, ext, files)?;
        } else if path.extension().and_then(|s| s.to_str()) == Some(ext) {
            if !path.canonicalize()?.starts_with(base) {
                return Err("source escapes plugin directory".into());
            }
            let key = prefix.join(path.strip_prefix(base)?);
            if files.insert(key, fs::read(path)?).is_some() {
                return Err("duplicate generated path".into());
            }
            count += 1;
        }
    }
    Ok(count)
}

fn generate(graph: &Graph, app: &str, platform: &str) -> Result<Files> {
    let app = graph
        .packages
        .iter()
        .find(|p| p.name == app && graph.workspace_members.contains(&p.id))
        .ok_or_else(|| format!("missing workspace package {app}"))?;
    let node = graph
        .resolve
        .nodes
        .iter()
        .find(|n| n.id == app.id)
        .ok_or("missing app dependency graph")?;
    let names: Vec<String> = app
        .metadata
        .pointer("/erosion/plugins")
        .cloned()
        .map(serde_json::from_value)
        .transpose()?
        .unwrap_or_default();
    let mut files = Files::new();
    let mut entries = BTreeMap::new();
    let mut controls = BTreeMap::new();
    let mut libraries = BTreeSet::new();
    for name in names {
        let mut direct = graph.packages.iter().filter(|p| {
            p.name == name
                && node
                    .deps
                    .iter()
                    .any(|d| d.pkg == p.id && d.dep_kinds.iter().any(|k| k.kind.is_none()))
        });
        let pkg = direct
            .next()
            .filter(|_| direct.next().is_none())
            .ok_or_else(|| format!("{name} must be a resolved direct dependency"))?;
        let plugin: Plugin = serde_json::from_value(pkg.metadata["erosion"]["plugin"].clone())
            .map_err(|e| format!("{name}: invalid plugin metadata: {e}"))?;
        if plugin.version != 1 || !plugin_id(&plugin.id) || !libraries.insert(plugin.id.clone()) {
            return Err(format!(
                "{name}: invalid version, reserved or duplicate plugin ID {}",
                plugin.id
            )
            .into());
        }
        let root = pkg
            .manifest_path
            .parent()
            .ok_or("invalid manifest path")?
            .canonicalize()?;
        let (spec, ext) = if platform == "android" {
            (&plugin.android, "java")
        } else {
            (&plugin.ios, "swift")
        };
        let dir = root.join(&spec.sources).canonicalize()?;
        if dir == root
            || !dir.starts_with(&root)
            || (spec.entry.is_empty() && plugin.controls.is_empty())
            || (!spec.entry.is_empty() && !spec.entry.split('.').all(identifier))
            || (platform == "ios" && spec.entry.contains('.'))
        {
            return Err(format!("{name}: invalid {platform} entry or source directory").into());
        }
        let prefix: PathBuf = plugin.id.split('.').collect();
        if sources(&dir, &dir, &prefix, ext, &mut files)? == 0 {
            return Err(format!("{name}: missing {ext} sources").into());
        }
        let mut modules = BTreeSet::new();
        for control in plugin.controls {
            if !modules.insert(control.name.to_lowercase()) {
                return Err(format!("{name}: duplicate control {}",control.name).into());
            }
            let (name, body) = control.native(platform)?;
            let file = prefix.join(name);
            let key = format!("{}/{}@{}", plugin.id, control.name, control.version);
            let entry = if platform == "ios" { control.ios } else { control.android };
            if files.insert(file,body.into_bytes()).is_some() || controls.insert(key,entry).is_some() {
                return Err("duplicate plugin control or generated binding".into());
            }
        }
        if !spec.entry.is_empty() { entries.insert(plugin.id, spec.entry.clone()); }
    }
    let (name, registry) = if platform == "android" {
        let mut body = String::from("package dev.erosion.generated;\nimport dev.erosion.host.NativePlugins;\nimport java.util.Map;\npublic final class PluginRegistry implements NativePlugins.Registry {\n    public void register(Map<String, NativePlugins.Handler> plugins) {\n");
        for (id, entry) in entries {
            body.push_str(&format!("        plugins.put(\"{id}\", new {entry}());\n"));
        }
        body.push_str("    }\n    public void controls(Map<String, dev.erosion.host.PluginControls.Factory> factories) {\n");
        for (id, entry) in &controls { body.push_str(&format!("        factories.put(\"{id}\", {entry}Bindings.factory(new {entry}()));\n")); }
        body.push_str("    }\n}\n");
        ("PluginRegistry.java", body)
    } else {
        let mut pairs = entries
            .into_iter()
            .map(|(id, entry)| format!("\"{id}\": {entry}()"))
            .collect::<Vec<_>>()
            .join(", ");
        if pairs.is_empty() {
            pairs.push(':');
        }
        let factories = if controls.is_empty() { ":".to_owned() } else {
            controls.iter().map(|(id,entry)|format!("\"{id}\": {entry}Bindings.factory({entry}())")).collect::<Vec<_>>().join(", ")
        };
        ("PluginRegistry.swift",format!("import Foundation\n@objc(ErosionGeneratedPlugins) final class PluginRegistry: NSObject, NativePluginRegistry {{\n    static func controls() -> [String: PluginControlFactory] {{ [{factories}] }}\n    static func handlers() -> [String: NativePlugin] {{ [{pairs}] }}\n}}\n"))
    };
    files.insert(name.into(), registry.into_bytes());
    Ok(files)
}

fn publish(out: &Path, files: Files) -> Result<()> {
    fs::create_dir_all(out)?;
    let manifest = out.join(".erosion-files.json");
    let previous: BTreeSet<PathBuf> = match fs::read(&manifest) {
        Ok(bytes) => serde_json::from_slice(&bytes)?,
        Err(e) if e.kind() == io::ErrorKind::NotFound => BTreeSet::new(),
        Err(e) => return Err(e.into()),
    };
    let root = out.canonicalize()?;
    for name in &previous {
        if name
            .components()
            .any(|c| !matches!(c, Component::Normal(_)))
        {
            return Err("invalid generated file list".into());
        }
        let path = out.join(name);
        if !files.contains_key(name) && path.exists() {
            if !path.canonicalize()?.starts_with(&root) {
                return Err("generated path escapes output".into());
            }
            fs::remove_file(path)?;
        }
    }
    for (name, data) in &files {
        let path = out.join(name);
        fs::create_dir_all(path.parent().unwrap())?;
        if fs::read(&path).ok().as_ref() != Some(data) {
            fs::write(path, data)?;
        }
    }
    fs::write(
        manifest,
        serde_json::to_vec(&files.keys().collect::<Vec<_>>())?,
    )?;
    Ok(())
}

fn run() -> Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    let [package, platform, out] = args.as_slice() else {
        return Err("usage: erosion-build PACKAGE android|ios OUTPUT".into());
    };
    let target = match platform.as_str() {
        "android" => "aarch64-linux-android",
        "ios" => "aarch64-apple-ios",
        _ => return Err("unknown platform".into()),
    };
    let output = Command::new("cargo")
        .args([
            "metadata",
            "--locked",
            "--format-version",
            "1",
            "--filter-platform",
            target,
        ])
        .output()?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned().into());
    }
    publish(
        Path::new(out),
        generate(&serde_json::from_slice(&output.stdout)?, package, platform)?,
    )
}
fn main() {
    if let Err(e) = run() {
        eprintln!("Erosion plugin configuration: {e}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn registers_two_plugins_then_removes_disabled_sources_on_each_platform() {
        let temp = tempfile::tempdir().unwrap();
        let mut packages = vec![];
        for name in ["alpha", "beta"] {
            let dir = temp.path().join(name);
            fs::create_dir(&dir).unwrap();
            for ext in ["swift", "java"] {
                fs::write(dir.join(format!("Entry.{ext}")), name).unwrap();
            }
            packages.push(json!({"id":name,"name":name,"manifest_path":temp.path().join("Cargo.toml"),"metadata":{"erosion":{"plugin":{
                "version":1,"id":format!("test.{name}"),"android":{"sources":name,"entry":format!("test.{name}.Entry")},
                "ios":{"sources":name,"entry":format!("Entry{name}")}
            }}}}));
        }
        packages.push(json!({"id":"app","name":"app","manifest_path":"Cargo.toml","metadata":{"erosion":{"plugins":["alpha","beta"]}}}));
        let spec = json!({"packages":packages,"workspace_members":["app"],"resolve":{"nodes":[{"id":"app","deps":[
            {"pkg":"alpha","dep_kinds":[{"kind":null}]},{"pkg":"beta","dep_kinds":[{"kind":null}]}
        ]}]}});
        for (platform, ext) in [("android", "java"), ("ios", "swift")] {
            let mut graph: Graph = serde_json::from_value(spec.clone()).unwrap();
            let dir = temp.path().join(platform);
            let registry = dir.join(format!("PluginRegistry.{ext}"));
            publish(&dir, generate(&graph, "app", platform).unwrap()).unwrap();
            assert!(fs::read_to_string(&registry)
                .unwrap()
                .contains("test.alpha"));
            graph.packages[2].metadata["erosion"]["plugins"] = json!(["beta"]);
            publish(&dir, generate(&graph, "app", platform).unwrap()).unwrap();
            assert!(!fs::read_to_string(registry).unwrap().contains("test.alpha"));
            assert!(!dir.join(format!("test/alpha/Entry.{ext}")).exists());
            assert!(dir.join(format!("test/beta/Entry.{ext}")).exists());
        }
        for bad in ["erosion.location", "test.beta", "bad/id"] {
            let mut graph: Graph = serde_json::from_value(spec.clone()).unwrap();
            graph.packages[0].metadata["erosion"]["plugin"]["id"] = json!(bad);
            assert!(generate(&graph, "app", "android").is_err());
        }
    }
}
