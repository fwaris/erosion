use erosion_ui::runtime::{Engine, Factory};
use serde_json::{json, Value};
use std::{
    ffi::{c_char, CStr, CString},
    sync::Mutex,
};

static ENGINE: std::sync::LazyLock<Mutex<Engine>> =
    std::sync::LazyLock::new(|| Mutex::new(Engine::default()));
fn exchange(bytes: &[u8], factory: Factory) -> Result<Value, String> {
    let request = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
    ENGINE
        .lock()
        .map_err(|_| "Engine lock failed")?
        .reply(request, factory)
}

/// # Safety
/// A non-null pointer must address a NUL-terminated string for the duration of the call.
pub unsafe fn handle(ptr: *const c_char, factory: Factory) -> *mut c_char {
    let reply = std::panic::catch_unwind(|| {
        if ptr.is_null() {
            return Err("Null request".into());
        }
        exchange(CStr::from_ptr(ptr).to_bytes(), factory)
    })
    .unwrap_or_else(|_| Err("Rust panic".into()))
    .unwrap_or_else(|e| json!({"error":e}));
    CString::new(reply.to_string()).unwrap().into_raw()
}
/// # Safety
/// A non-null pointer must have been returned by handle and may be released only once.
pub unsafe fn release(ptr: *mut c_char) {
    if !ptr.is_null() {
        drop(CString::from_raw(ptr))
    }
}

pub type OpenApplication = fn(
    std::path::PathBuf,
    Option<Value>,
) -> Result<Box<dyn erosion_ui::runtime::Application>, String>;

#[doc(hidden)]
pub fn attach(wake: extern "C" fn(u64)) -> u64 {
    ENGINE.lock().ok().and_then(|mut engine| engine.attach(move |id| wake(id))).unwrap_or(0)
}

#[doc(hidden)]
pub fn detach(id: u64) {
    if let Ok(mut engine) = ENGINE.lock() { engine.detach(id); }
}

/// Export the mobile bridge with this app's factory bound at link time.
#[macro_export]
macro_rules! export_app {
    ($name:expr, $open:expr) => {
        #[no_mangle]
        pub unsafe extern "C" fn erosion_exchange(
            value: *const ::std::ffi::c_char,
        ) -> *mut ::std::ffi::c_char {
            unsafe {
                $crate::handle(value, |name, directory, snapshot| {
                    if name.is_empty() || name == $name {
                        let open: $crate::OpenApplication = $open;
                        open(directory, snapshot)
                    } else {
                        Err(format!("Unknown app {name}"))
                    }
                })
            }
        }
        #[no_mangle]
        pub extern "C" fn erosion_attach(wake: extern "C" fn(u64)) -> u64 {
            $crate::attach(wake)
        }
        #[no_mangle]
        pub extern "C" fn erosion_detach(id: u64) { $crate::detach(id); }
        #[no_mangle]
        pub unsafe extern "C" fn erosion_release(value: *mut ::std::ffi::c_char) {
            unsafe { $crate::release(value) }
        }
    };
}

#[cfg(test)]
export_app!("task-editor-fixture", task_editor_fixture::open);

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;
    fn roundtrip(request: Value) -> Value {
        let input = CString::new(request.to_string()).unwrap();
        unsafe {
            let raw = erosion_exchange(input.as_ptr());
            let reply = serde_json::from_slice(CStr::from_ptr(raw).to_bytes()).unwrap();
            erosion_release(raw);
            reply
        }
    }
    #[test]
    fn bridge_workload() {
        let dir = tempdir().unwrap();
        let open = json!({"op":"open","app":"task-editor-fixture","directory":dir.path()});
        let first = roundtrip(open.clone());
        assert_eq!(
            first["root"]["children"][2]["items"]
                .as_array()
                .unwrap()
                .len(),
            1000
        );
        println!(
            "open bytes in={} out={}",
            open.to_string().len(),
            first.to_string().len()
        );
        let send = |route: u64, event: Value| {
            let req = json!({"op":"dispatch","route":route,"event":event});
            let reply = roundtrip(req.clone());
            assert!(reply.get("error").is_none());
            (req.to_string().len(), reply.to_string().len(), reply)
        };
        let (tx, rx, _) = send(0, json!({"kind":"input","key":"filter","value":"T"}));
        println!("filter T bytes in={tx} out={rx}");
        let (_, _, page) = send(0, json!({"kind":"pick","key":"tasks","id":1}));
        let route = page["route"].as_u64().unwrap();
        let (tx, rx, _) = send(
            route,
            json!({"kind":"input","key":"title","value":"Task 0001a"}),
        );
        println!("edit append bytes in={tx} out={rx}");
        send(route, json!({"kind":"back"}));
        for _ in 0..100 {
            let (_, _, page) = send(0, json!({"kind":"pick","key":"tasks","id":2}));
            let current = page["route"].as_u64().unwrap();
            let (_, _, unchanged) = send(route, json!({"kind":"back"}));
            assert_eq!(unchanged["route"], current);
            send(current, json!({"kind":"back"}));
        }
        assert!(roundtrip(json!({"op":"bad"})).get("error").is_some());
    }
}
#[cfg(test)]
mod comparison {
    use super::*;
    use std::time::Instant;
    use tempfile::tempdir;

    fn run(engine: &mut Engine, request: Value) -> Value {
        engine
            .reply(
                serde_json::from_value(request).unwrap(),
                |_, dir, snapshot| task_editor_fixture::open(dir, snapshot),
            )
            .unwrap()
    }

    #[test]
    fn compare_protocols_and_replay_changes() {
        let dir = tempdir().unwrap();
        let (mut full, mut delta) = (Engine::default(), Engine::default());
        let mut current = run(
            &mut full,
            json!({"op":"open","app":"task-editor-fixture","directory":dir.path()}),
        );
        let first = run(
            &mut delta,
            json!({"op":"open","app":"task-editor-fixture","directory":dir.path(),"incremental":true}),
        );
        let mut revision = first["revision"].as_u64().unwrap();
        for (case, event, count) in [
            (
                "filter-all",
                json!({"kind":"input","key":"filter","value":"T"}),
                Some(1),
            ),
            (
                "filter-11",
                json!({"kind":"input","key":"filter","value":"099"}),
                None,
            ),
            (
                "open-editor",
                json!({"kind":"pick","key":"tasks","id":99}),
                None,
            ),
            ("counter", json!({"kind":"press","key":"tick"}), Some(1)),
            (
                "edit",
                json!({"kind":"input","key":"title","value":"Task 0099a"}),
                Some(1),
            ),
            (
                "clear",
                json!({"kind":"input","key":"title","value":""}),
                Some(1),
            ),
            ("error-on", json!({"kind":"press","key":"save"}), Some(2)),
            (
                "error-off",
                json!({"kind":"input","key":"title","value":"fixed"}),
                Some(3),
            ),
            (
                "no-change",
                json!({"kind":"input","key":"title","value":"fixed"}),
                Some(0),
            ),
            ("back", json!({"kind":"back"}), None),
        ] {
            let mut request = json!({"op":"dispatch","route":current["route"],"event":event});
            let expected = run(&mut full, request.clone());
            request["base"] = json!(revision);
            let reply = run(&mut delta, request);
            println!(
                "{case}: full={} incremental={} operations={count:?}",
                expected.to_string().len(),
                reply.to_string().len()
            );
            revision = reply["revision"].as_u64().unwrap();
            let ops = reply["changes"].as_array();
            assert_eq!(ops.map(Vec::len), count);
            if let Some(ops) = ops {
                for op in ops {
                    let mut node = &mut current["root"];
                    for index in op["path"].as_array().unwrap() {
                        node = &mut node["children"][index.as_u64().unwrap() as usize]
                    }
                    assert_eq!(node["key"], op["key"]);
                    match op["set"].as_str().unwrap() {
                        "label" => node["label"] = op["value"].clone(),
                        "field_value" => node["value"] = op["value"].clone(),
                        "error_style" if op["value"] == false => {
                            node.as_object_mut().unwrap().remove("error_style");
                        }
                        "error_style" => node["error_style"] = op["value"].clone(),
                        other => panic!("unknown operation {other}"),
                    }
                }
            } else {
                current = reply;
                current.as_object_mut().unwrap().remove("revision");
            }
            assert_eq!(current, expected, "{case}");
        }
        let stale = run(
            &mut delta,
            json!({"op":"dispatch","base":1,"route":0,"event":{"kind":"poll"}}),
        );
        assert!(stale.get("root").is_some());
        assert_eq!(stale["root"], current["root"]);
        let fresh = run(&mut delta, json!({"op":"sync"}));
        assert_eq!(fresh["root"], current["root"]);
    }

    #[test]
    fn unchanged_membership_host_cost() {
        let dir = tempdir().unwrap();
        let mut samples = [Vec::new(), Vec::new()];
        for round in 0..12 {
            for phase in 0..2 {
                let variant = (round + phase) % 2;
                let mut engine = Engine::default();
                let mut reply = run(
                    &mut engine,
                    json!({"op":"open","app":"task-editor-fixture","directory":dir.path(),"incremental":variant==1}),
                );
                let start = Instant::now();
                for i in 0..100 {
                    let mut req = json!({"op":"dispatch","route":0,"event":{"kind":"input","key":"filter","value":if i%2==0{"T"}else{"Ta"}}});
                    if variant == 1 {
                        req["base"] = reply["revision"].clone()
                    }
                    reply = run(&mut engine, req);
                    std::hint::black_box(reply.to_string());
                }
                samples[variant].push(start.elapsed().as_secs_f64() * 10000.);
            }
        }
        for (i, s) in samples.iter_mut().enumerate() {
            s.sort_by(f64::total_cmp);
            println!(
                "variant={i} Rust dispatch+serialize us/event median={:.1}, range {:.1}..{:.1}",
                (s[5] + s[6]) / 2.,
                s[0],
                s[11]
            );
        }
    }
}
