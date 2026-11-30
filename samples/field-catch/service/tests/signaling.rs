use serde_json::{json, Value};
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpStream,
    process::{Child, Command, Stdio},
    time::Duration,
};

struct Server(Child);
impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn two_peers_exchange_signals_over_http() {
    let mut child = Server(
        Command::new(env!("CARGO_BIN_EXE_field-catch-broker"))
            .env("FIELD_CATCH_PORT", "0")
            .stdout(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let mut banner = String::new();
    BufReader::new(child.0.stdout.take().unwrap())
        .read_line(&mut banner)
        .unwrap();
    let address = banner
        .trim()
        .strip_prefix("Field Catch local signaling on 127.0.0.1:")
        .unwrap();
    let port: u16 = address.parse().unwrap();
    let call = |path: &str, token: &str, data: Value| {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let body = json!({"data":data}).to_string();
        write!(stream, "POST /{path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\nAuthorization: Bearer {token}\r\nContent-Length: {}\r\n\r\n{body}",body.len()).unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).unwrap();
        let (headers, body) = response.split_once("\r\n\r\n").unwrap();
        let status: u16 = headers.split_whitespace().nth(1).unwrap().parse().unwrap();
        (status, serde_json::from_str::<Value>(body).unwrap())
    };
    let login = || {
        call("auth", "", json!({})).1["idToken"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let (host, guest, stranger) = (login(), login(), login());
    assert_eq!(call("enter", "", json!({"create":true})).0, 401);
    for short in [false, true] {
        let (status, room) = call("enter", &host, json!({"create":true,"shortInvite":short}));
        assert_eq!(status, 200);
        let code = room["result"]["code"].as_str().unwrap();
        assert_eq!(code.len(), 8);
        assert!(code
            .bytes()
            .all(|c| b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789".contains(&c)));
        if short {
            assert!(code.starts_with("FC"));
        }
        assert_eq!(call("ice", &stranger, json!({"code":code})).0, 403);
        assert_eq!(
            call("ice", &host, json!({"code":code})).1["result"],
            json!({"iceServers":[{"urls":["stun:stun.l.google.com:19302"]}]})
        );
        assert_eq!(
            call("enter", &guest, json!({"code":code})).1["result"]["role"],
            "guest"
        );
        assert_eq!(call("enter", &stranger, json!({"code":code})).0, 403);
        assert_eq!(
            call("poll", &stranger, json!({"code":code,"after":0})).0,
            403
        );
        assert_eq!(
            call(
                "signal",
                &guest,
                json!({"code":code,"type":"offer","body":"bad role"})
            )
            .0,
            403
        );
        for (sender, recipient, kind) in [(&host, &guest, "offer"), (&guest, &host, "answer")] {
            let signal = json!({"code":code,"type":kind,"body":"sdp"});
            assert_eq!(call("signal", sender, signal).1["result"]["seq"], 1);
            assert_eq!(
                call("poll", recipient, json!({"code":code,"after":0})).1["result"],
                json!({"paired":true,"signals":[{"seq":1,"type":kind,"body":"sdp"}]})
            );
            assert_eq!(
                call("poll", recipient, json!({"code":code,"after":1})).1["result"]["signals"],
                json!([])
            );
        }
    }
}
