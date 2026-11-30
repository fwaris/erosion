use serde_json::{json, Value};
use std::{
    collections::HashMap,
    io::{self, Read},
    sync::Mutex,
    time::{Duration, Instant},
};
use tiny_http::{Header, Method, Request, Response, Server};

const TTL: Duration = Duration::from_secs(3600);
const BODY_LIMIT: u64 = 70_000;
type Reply = Result<Value, u16>;

struct Room {
    host: String,
    guest: Option<String>,
    host_signals: Vec<Value>,
    guest_signals: Vec<Value>,
    expires: Instant,
}

#[derive(Default)]
struct Broker {
    clients: HashMap<String, Instant>,
    rooms: HashMap<String, Room>,
    next_cleanup: Option<Instant>,
}

impl Broker {
    fn dispatch(&mut self, path: &str, token: &str, data: &Value, now: Instant) -> Reply {
        if self.next_cleanup.is_none_or(|deadline| now >= deadline) {
            self.clients.retain(|_, expires| *expires > now);
            self.rooms.retain(|_, room| room.expires > now);
            self.next_cleanup = Some(now + Duration::from_secs(60));
        }
        if path == "/auth" {
            let mut bytes = [0u8; 24];
            getrandom::fill(&mut bytes).map_err(|_| 503u16)?;
            let token: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
            self.clients.insert(token.clone(), now + TTL);
            return Ok(json!({"idToken": token}));
        }
        if !self
            .clients
            .get(token)
            .is_some_and(|expires| *expires > now)
        {
            return Err(401);
        }
        if path == "/enter" && data["create"] == true {
            for _ in 0..12 {
                let entropy = getrandom::u64().map_err(|_| 503u16)?;
                let code = sample_field_catch::invite_code(entropy, data["shortInvite"] == true);
                if let std::collections::hash_map::Entry::Vacant(slot) =
                    self.rooms.entry(code.clone())
                {
                    slot.insert(Room {
                        host: token.to_owned(),
                        guest: None,
                        host_signals: Vec::new(),
                        guest_signals: Vec::new(),
                        expires: now + TTL,
                    });
                    return Ok(json!({"result":{"role":"host","code":code}}));
                }
            }
            return Err(503);
        }
        let code = data["code"].as_str().ok_or(404u16)?;
        let room = self
            .rooms
            .get_mut(code)
            .filter(|room| room.expires > now)
            .ok_or(404u16)?;
        let host = room.host == token;
        if !host && path == "/enter" && room.guest.is_none() {
            room.guest = Some(token.to_owned());
        }
        if !host && room.guest.as_deref() != Some(token) {
            return Err(403);
        }
        let result = match path {
            "/enter" => json!({"role":if host {"host"} else {"guest"}, "code":code}),
            "/ice" => json!({"iceServers":[{"urls":["stun:stun.l.google.com:19302"]}]}),
            "/signal" => {
                let kind = data["type"].as_str().ok_or(400u16)?;
                let body = data["body"].as_str().ok_or(400u16)?;
                match kind {
                    "offer" if !host => return Err(403),
                    "answer" if host => return Err(403),
                    "offer" | "answer" | "candidate" | "leave" => (),
                    _ => return Err(400),
                }
                let signals = if host {
                    &mut room.host_signals
                } else {
                    &mut room.guest_signals
                };
                if signals.len() >= 500 {
                    return Err(429);
                }
                let seq = signals.len() + 1;
                signals.push(json!({"seq":seq,"type":kind,"body":body}));
                json!({"seq":seq})
            }
            "/poll" => {
                let signals = if host {
                    &room.guest_signals
                } else {
                    &room.host_signals
                };
                let after = data["after"]
                    .as_u64()
                    .unwrap_or(0)
                    .min(signals.len() as u64) as usize;
                let end = (after + 50).min(signals.len());
                json!({"paired":room.guest.is_some(),"signals":signals[after..end]})
            }
            _ => return Err(404),
        };
        Ok(json!({"result":result}))
    }
}

fn handle(req: &mut Request, broker: &Mutex<Broker>) -> Reply {
    if req.method() != &Method::Post {
        return Err(405);
    }
    if req.body_length().is_some_and(|n| n as u64 > BODY_LIMIT) {
        return Err(413);
    }
    let mut bytes = Vec::new();
    req.as_reader()
        .take(BODY_LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| 400u16)?;
    if bytes.len() as u64 > BODY_LIMIT {
        return Err(413);
    }
    let payload: Value = serde_json::from_slice(&bytes).map_err(|_| 400u16)?;
    let token = req
        .headers()
        .iter()
        .find(|h| h.field.equiv("Authorization"))
        .and_then(|h| h.value.as_str().strip_prefix("Bearer "))
        .unwrap_or("");
    broker
        .lock()
        .expect("broker lock")
        .dispatch(req.url(), token, &payload["data"], Instant::now())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rooms_and_tokens_expire_independently() {
        let mut broker = Broker::default();
        let now = Instant::now();
        let host = broker.dispatch("/auth", "", &Value::Null, now).unwrap();
        let host = host["idToken"].as_str().unwrap();
        let room = broker
            .dispatch("/enter", host, &json!({"create": true}), now)
            .unwrap();
        let code = &room["result"]["code"];
        let later = now + TTL;
        let guest = broker.dispatch("/auth", "", &Value::Null, later).unwrap();
        assert_eq!(
            broker.dispatch("/poll", host, &json!({"code":code}), later),
            Err(401)
        );
        assert_eq!(
            broker.dispatch(
                "/enter",
                guest["idToken"].as_str().unwrap(),
                &json!({"code":code}),
                later
            ),
            Err(404)
        );
    }
}

fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let port: u16 = std::env::var("FIELD_CATCH_PORT")
        .unwrap_or_else(|_| "8787".into())
        .parse()?;
    let server = Server::http(("127.0.0.1", port))?;
    println!("Field Catch local signaling on {}", server.server_addr());
    let broker = Mutex::new(Broker::default());
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                for mut req in server.incoming_requests() {
                    let (status, body) = match handle(&mut req, &broker) {
                        Ok(body) => (200, body),
                        Err(status) => (status, json!({})),
                    };
                    let response = Response::from_string(body.to_string())
                        .with_status_code(status)
                        .with_header(
                            Header::from_bytes("Content-Type", "application/json").unwrap(),
                        );
                    if let Err(error) = req.respond(response) {
                        if error.kind() != io::ErrorKind::BrokenPipe {
                            eprintln!("Sending response: {error}");
                        }
                    }
                }
            });
        }
    });
    Ok(())
}
