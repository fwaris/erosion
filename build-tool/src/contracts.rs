//! Shared compiler for the control contract in a plugin's Cargo manifest.
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
    path::PathBuf,
};

type Fields = BTreeMap<String, String>;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Contract {
    pub name: String,
    pub version: u32,
    pub children: bool,
    pub android: String,
    pub ios: String,
    props: Fields,
    events: Fields,
    #[serde(default)]
    records: BTreeMap<String, Fields>,
    #[serde(default)]
    enums: BTreeMap<String, Vec<String>>,
}
fn ident(s: &str) -> bool {
    s.starts_with(|c: char| c.is_ascii_alphabetic())
        && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
}
fn primitives(t: &str) -> Option<[&'static str; 3]> {
    Some(match t {
        "string" => ["String", "String", "String"],
        "bool" => ["bool", "Boolean", "Bool"],
        "i32" => ["i32", "Integer", "Int32"],
        "i64" => ["i64", "Long", "Int64"],
        "f32" => ["f32", "Float", "Float"],
        "f64" => ["f64", "Double", "Double"],
        _ => return None,
    })
}
fn ty(t: &str, lang: usize) -> String {
    if let Some(v) = t.strip_suffix('?') {
        let inner = ty(v, lang);
        return [
            format!("Option<{inner}>"),
            inner.clone(),
            format!("{inner}?"),
        ][lang]
            .clone();
    }
    if let Some(v) = t.strip_suffix("[]") {
        let inner = ty(v, lang);
        return [
            format!("Vec<{inner}>"),
            format!("java.util.List<{inner}>"),
            format!("[{inner}]"),
        ][lang]
            .clone();
    }
    primitives(t).map(|a| a[lang]).unwrap_or(t).to_owned()
}
fn codec(t: &str) -> String {
    if let Some(v) = t.strip_suffix('?') {
        return format!("Wire.optional({})", codec(v));
    }
    if let Some(v) = t.strip_suffix("[]") {
        return format!("Wire.list({})", codec(v));
    }
    if primitives(t).is_some() {
        return format!("Wire.{}", t.to_uppercase());
    }
    format!("{t}.CODEC")
}
impl Contract {
    pub fn validate(&self) -> Result<()> {
        if self.version == 0
            || !ident(&self.name)
            || !ident(&self.ios)
            || !self.android.contains('.')
            || !self.android.split('.').all(ident)
        {
            return Err("invalid control name, native factory or version".into());
        }
        let mut names = BTreeSet::from(["Props", "Event", "Events", "Contract"]);
        for name in self.records.keys().chain(self.enums.keys()) {
            if !ident(name) || primitives(name).is_some() || !names.insert(name) {
                return Err(format!("invalid or duplicate type {name}").into());
            }
        }
        for values in self.enums.values() {
            if values.is_empty()
                || values.iter().any(|v| !ident(v))
                || values.iter().collect::<BTreeSet<_>>().len() != values.len()
            {
                return Err("invalid enum cases".into());
            }
        }
        for fields in self.records.values().chain([&self.props, &self.events]) {
            for (key, value) in fields {
                let mut t = value.as_str();
                while let Some(inner) = t.strip_suffix('?').or_else(|| t.strip_suffix("[]")) {
                    t = inner
                }
                if !ident(key)
                    || (primitives(t).is_none()
                        && !self.enums.contains_key(t)
                        && !self.records.contains_key(t))
                {
                    return Err(format!("invalid field {key}: {value}").into());
                }
            }
        }
        Ok(())
    }
    pub fn rust(&self, library: &str) -> Result<String> {
        self.validate()?;
        let mut s = String::new();
        for (name, cases) in &self.enums {
            writeln!(s,"#[derive(Clone,Debug,PartialEq,serde::Serialize,serde::Deserialize)] pub enum {name} {{ {} }}",cases.join(","))?
        }
        for (name, fields) in self
            .records
            .iter()
            .map(|(n, f)| (n.as_str(), f))
            .chain([("Props", &self.props)])
        {
            writeln!(s,"#[derive(Clone,Debug,PartialEq,serde::Serialize,serde::Deserialize)] pub struct {name} {{")?;
            for (k, t) in fields {
                writeln!(s, "pub {k}: {},", ty(t, 0))?
            }
            s.push_str("}\n");
        }
        s.push_str("pub enum Event {");
        for (k, t) in &self.events {
            writeln!(s, "{k}({}),", ty(t, 0))?
        }
        s.push_str("}\n");
        writeln!(s,"pub struct Contract; impl erosion_ui::declarative::ControlContract for Contract {{ type Event=Event;type Props=Props; const LIBRARY:&'static str={library:?}; const CONTROL:&'static str={:?};const VERSION:u32={};fn decode(name:&str,_payload:&serde_json::Value)->serde_json::Result<Event>{{ match name {{",self.name,self.version)?;
        for k in self.events.keys() {
            writeln!(
                s,
                "{k:?}=>serde_json::from_value(_payload.clone()).map(Event::{k}),"
            )?
        }
        s.push_str("_=>Err(serde::de::Error::custom(\"unknown control event\")), } } }\n");
        if self.children {
            s.push_str("impl erosion_ui::declarative::ContainerContract for Contract {}\n")
        }
        Ok(s)
    }
    pub fn native(&self, platform: &str) -> Result<(String, String)> {
        self.validate()?;
        if platform == "ios" {
            let name = format!("{}Bindings", self.ios);
            let mut s = format!("import Foundation\nenum {name} {{\n");
            for (n, v) in &self.enums {
                writeln!(s, "enum {n}: String, Codable {{ case {} }}", v.join(","))?
            }
            for (n, f) in self
                .records
                .iter()
                .map(|(n, f)| (n.as_str(), f))
                .chain([("Props", &self.props)])
            {
                writeln!(s, "struct {n}: Codable {{")?;
                for (k, t) in f {
                    writeln!(s, "let {k}: {}", ty(t, 2))?
                }
                s.push_str("}\n");
            }
            s.push_str("struct Events { let sink: PluginControlSink\n");
            for (k, t) in &self.events {
                writeln!(
                    s,
                    "func emit{k}(_ value: {}) {{ sink.emit({k:?},value) }}",
                    ty(t, 2)
                )?
            }
            s.push_str("}\n}\n");
            writeln!(s, "protocol {name}Factory: PluginControlFactory {{ func makeControl(_ events: {name}.Events) -> {name}Mount }}")?;
            writeln!(s, "extension {name}Factory {{ func create(_ sink: PluginControlSink) -> PluginControlMount {{ makeControl({name}.Events(sink:sink)) }} }}")?;
            writeln!(s, "extension {name} {{ static func factory(_ value: {name}Factory) -> PluginControlFactory {{ value }} }}")?;
            writeln!(s, "protocol {name}Mount: PluginControlMount {{ func apply(_ props: {name}.Props, slots: [PluginControlSlot]) }}")?;
            writeln!(s, "extension {name}Mount {{ func update(props: Data, slots: [PluginControlSlot]) throws {{ apply(try JSONDecoder().decode({name}.Props.self, from: props), slots: slots) }} }}")?;
            return Ok((format!("{name}.swift"), s));
        }
        let (package, entry) = self.android.rsplit_once('.').unwrap();
        let name = format!("{entry}Bindings");
        let mut s=format!("package {package};\nimport org.json.*;\nimport dev.erosion.host.PluginControls.*;\npublic final class {name} {{\n");
        for (n, v) in &self.enums {
            writeln!(s,"public enum {n} {{ {}; public static final Codec<{n}> CODEC=Wire.enumeration({n}.class); }}",v.join(","))?
        }
        for (n, f) in self
            .records
            .iter()
            .map(|(n, f)| (n.as_str(), f))
            .chain([("Props", &self.props)])
        {
            writeln!(s, "public static final class {n} {{")?;
            for (k, t) in f {
                writeln!(s, "public final {} {k};", ty(t, 1))?
            }
            writeln!(
                s,
                "public {n}({}) {{",
                f.iter()
                    .map(|(k, t)| format!("{} {k}", ty(t, 1)))
                    .collect::<Vec<_>>()
                    .join(",")
            )?;
            for k in f.keys() {
                writeln!(s, "this.{k}={k};")?
            }
            s.push_str("}\n");
            writeln!(s,"public static final Codec<{n}> CODEC=new Codec<{n}>() {{ public {n} read(Object value) throws JSONException {{ JSONObject o=Wire.object(value); return new {n}({}); }} public Object write({n} value) throws JSONException {{ JSONObject o=new JSONObject();",f.iter().map(|(k,t)|format!("{}.read(o.{}({k:?}))",codec(t),if t.ends_with('?'){"opt"}else{"get"})).collect::<Vec<_>>().join(","))?;
            for (k, t) in f {
                writeln!(s, "o.put({k:?},{}.write(value.{k}));", codec(t))?
            }
            s.push_str("return o; } }; }\n");
        }
        s.push_str("public interface TypedFactory extends Factory { TypedMount makeControl(android.app.Activity activity, Events events); default Mount create(android.app.Activity activity, Sink sink) { return makeControl(activity, new Events(sink)); } }\npublic static Factory factory(TypedFactory value) { return value; }\n");
        s.push_str("public interface TypedMount extends Mount { void apply(Props props, java.util.List<Slot> slots); default void update(Object props, java.util.List<Slot> slots) throws JSONException { apply(Props.CODEC.read(props), slots); } }\n");
        s.push_str("public static final class Events { private final Sink sink; public Events(Sink sink){this.sink=sink;}\n");
        for (k, t) in &self.events {
            writeln!(
                s,
                "public void emit{k}({} value) {{ sink.emit({k:?},{},value); }}",
                ty(t, 1),
                codec(t)
            )?
        }
        s.push_str("}\n}\n");
        Ok((format!("{name}.java"), s))
    }
}

/// Call from the plugin's build.rs. Cargo parses the same TOML for both generations.
pub fn generate_controls() -> Result<()> {
    println!("cargo:rerun-if-changed=Cargo.toml");
    let manifest =
        PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap()).join("Cargo.toml");
    let output = std::process::Command::new(std::env::var_os("CARGO").unwrap())
        .args([
            "metadata",
            "--no-deps",
            "--offline",
            "--format-version",
            "1",
            "--manifest-path",
        ])
        .arg(&manifest)
        .output()?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned().into());
    }
    let graph: serde_json::Value = serde_json::from_slice(&output.stdout)?;
    let package = graph["packages"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["manifest_path"].as_str().map(PathBuf::from).as_ref() == Some(&manifest))
        .ok_or("plugin manifest not in metadata")?;
    let plugin = &package["metadata"]["erosion"]["plugin"];
    let mut names = BTreeSet::new();
    for c in serde_json::from_value::<Vec<Contract>>(plugin["controls"].clone())? {
        if !names.insert(c.name.to_lowercase()) {
            return Err(format!("duplicate generated control module {}", c.name).into());
        }
        let src = c.rust(plugin["id"].as_str().ok_or("missing plugin ID")?)?;
        std::fs::write(
            PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join(format!("{}.rs", c.name)),
            src,
        )?;
    }
    Ok(())
}
