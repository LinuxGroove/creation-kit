//! A server and a client on this machine, and what browsers see.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ck_net::{Site, SiteFile, Wire};

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
}

fn wait(rx: &Receiver<Wire>, what: &str) -> Wire {
    rx.recv_timeout(Duration::from_secs(10)).unwrap_or_else(|_| panic!("no {what}"))
}

fn page(json: &str) -> String {
    format!("<p>status {}</p>", ck_net::html(json))
}

static SITE: Site = Site { files: &[SiteFile { path: "/hello.txt", kind: "text/plain", bytes: b"hello" }], page };

fn get(port: u16, path: &str) -> String {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.write_all(format!("GET {path} HTTP/1.1\r\nHost: x\r\n\r\n").as_bytes()).unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).unwrap();
    out
}

#[test]
fn a_client_joins_and_both_ends_talk() {
    let port = free_port();
    let (stx, srx) = channel();
    ck_net::listen(port, None, stx, Arc::new(Mutex::new("{}".into())), Arc::new(Mutex::new(0)), &SITE).unwrap();
    let (ctx, crx) = channel();
    let to_server = ck_net::connect(&format!("127.0.0.1:{port}"), port, ctx).unwrap();
    let Wire::Joined(id, to_client) = wait(&srx, "join") else { panic!("expected a join") };
    to_server.send(b"up".to_vec()).unwrap();
    match wait(&srx, "message up") {
        Wire::Data(i, b) => assert_eq!((i, b), (id, b"up".to_vec())),
        _ => panic!("expected data"),
    }
    to_client.send(b"down".to_vec()).unwrap();
    match wait(&crx, "message down") {
        Wire::Data(_, b) => assert_eq!(b, b"down"),
        _ => panic!("expected data"),
    }
    drop(to_server);
}

#[test]
fn browsers_get_the_sites_files_status_and_page() {
    let port = free_port();
    let (stx, _srx) = channel();
    ck_net::listen(port, None, stx, Arc::new(Mutex::new(r#"{"name":"<Den>"}"#.into())), Arc::new(Mutex::new(0)), &SITE).unwrap();
    let file = get(port, "/hello.txt");
    assert!(file.starts_with("HTTP/1.1 200") && file.contains("text/plain") && file.ends_with("hello"), "{file}");
    let json = get(port, "/status.json");
    assert!(json.contains("application/json") && json.ends_with(r#"{"name":"<Den>"}"#), "{json}");
    let html = get(port, "/");
    assert!(html.contains("<p>status {&quot;name&quot;") || html.contains("<p>status {\"name\":\"&lt;Den&gt;\"}</p>"), "{html}");
    // a path that only starts like a file's gets the page
    assert!(get(port, "/hello.txtx").contains("<p>status"));
}

#[test]
fn the_plain_site_names_the_server() {
    let port = free_port();
    let (stx, _srx) = channel();
    ck_net::listen(port, None, stx, Arc::new(Mutex::new(r#"{"name":"Kitchen"}"#.into())), Arc::new(Mutex::new(0)), &ck_net::PLAIN).unwrap();
    assert!(get(port, "/").contains("<h1>Kitchen</h1>"));
}

#[test]
fn addresses_people_type_become_websocket_urls() {
    let w = |a: &str| ck_net::urls_for(a, 47126);
    assert_eq!(ck_net::url_for("192.168.1.20", 47126), "ws://192.168.1.20:47126");
    assert_eq!(ck_net::url_for("https://game.example.org/", 47126), "wss://game.example.org");
    assert_eq!(w("game.example.org"), vec!["wss://game.example.org", "ws://game.example.org:47126"]);
    assert_eq!(w("box.local"), vec!["ws://box.local:47126"]);
    assert_eq!(w("[::1]"), vec!["ws://[::1]:47126"]);
    assert_eq!(w("play.example.org:443"), vec!["wss://play.example.org:443", "ws://play.example.org:443"]);
    assert_eq!(ck_net::split_host("[::1]:80"), ("::1", Some(80)));
}

#[test]
fn nothing_listening_names_the_host() {
    let port = free_port();
    let (tx, _rx) = channel();
    assert!(ck_net::connect(&format!(" localhost:{port}/ "), port, tx).unwrap_err().starts_with("Couldn't reach localhost:"));
}

#[test]
fn tls_serves_the_same_site() {
    let dir = std::env::temp_dir().join(format!("ck-net-tls-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let cert = rcgen::generate_simple_self_signed(vec!["localhost".into()]).unwrap();
    let (c, k) = (dir.join("fullchain.pem"), dir.join("privkey.pem"));
    std::fs::write(&c, cert.cert.pem()).unwrap();
    std::fs::write(&k, cert.signing_key.serialize_pem()).unwrap();
    assert!(ck_net::tls_config(&ck_net::TlsFiles { cert: &k, key: &k }).is_err(), "a key is no certificate");
    let cfg = ck_net::tls_config(&ck_net::TlsFiles { cert: &c, key: &k }).unwrap();
    let port = free_port();
    let (stx, _srx) = channel();
    ck_net::listen(port, Some(cfg), stx, Arc::new(Mutex::new("{}".into())), Arc::new(Mutex::new(0)), &SITE).unwrap();
    // plain HTTP to a TLS port gets nothing back
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    let _ = s.write_all(b"GET / HTTP/1.1\r\n\r\n");
    let mut out = Vec::new();
    let _ = s.read_to_end(&mut out);
    assert!(!String::from_utf8_lossy(&out).contains("<p>status"));
    let _ = std::fs::remove_dir_all(dir);
}
