//! One-shot Wi-Fi handoff. Only the temporary network's key goes into a QR.
mod qr;

use super::wifi::{self, nm};
use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

const IP: Ipv4Addr = Ipv4Addr::new(192, 168, 73, 1);
pub const URL: &str = "http://192.168.73.1:8080/";
const TTL: Duration = Duration::from_secs(300);
type Network = (String, Option<String>);

pub struct Card {
    pub name: String,
    pub password: String,
    pub join: qr::Code,
    pub open: qr::Code,
}

impl Card {
    pub fn new(name: String, password: String) -> Self {
        let join = qr::encode(&format!("WIFI:T:WPA;S:{name};P:{password};;"));
        Self {
            name,
            password,
            join,
            open: qr::encode(URL),
        }
    }
}

pub enum Update {
    Ready(Box<Card>),
    Done(Result<Network, &'static str>),
}

/// Each opening has a private channel. Dropping it cancels the listener
/// and prevents late credentials from crossing into another page.
pub struct Setup {
    pub card: Option<Box<Card>>,
    pub events: Receiver<Update>,
    stop: Sender<()>,
    worker: Option<std::thread::JoinHandle<()>>,
}

impl Setup {
    pub fn start() -> Self {
        let (tx, events) = mpsc::channel();
        let (stop, cancel) = mpsc::channel();
        let worker = std::thread::spawn(move || {
            let result = serve(&tx, &cancel);
            let _ = tx.send(Update::Done(result));
        });
        Self {
            card: None,
            events,
            stop,
            worker: Some(worker),
        }
    }
}

impl Drop for Setup {
    fn drop(&mut self) {
        let _ = self.stop.send(());
        // Finish teardown before another setup, suspend or normal exit can
        // leave NetworkManager running an orphaned access point.
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

struct Hotspot(String);
impl Drop for Hotspot {
    fn drop(&mut self) {
        if nm(&["--wait", "6", "con", "delete", "id", &self.0]).is_err() {
            let _ = nm(&["--wait", "5", "con", "down", "id", &self.0]);
        }
    }
}

fn serve(tx: &Sender<Update>, stop: &Receiver<()>) -> Result<Network, &'static str> {
    let mut random = [0u8; 30];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut random))
        .map_err(|_| "CANNOT CREATE SETUP KEY")?;
    let hex = |bytes: &[u8]| bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();
    let name = format!("Anthink-{}", hex(&random[..4]));
    let password = hex(&random[4..13]);
    let token = hex(&random[13..]);
    let _ = nm(&["radio", "wifi", "on"]);
    let list = nm(&[
        "--wait",
        "6",
        "-t",
        "-f",
        "IN-USE,SSID,SIGNAL,SECURITY",
        "dev",
        "wifi",
        "list",
        "--rescan",
        "yes",
    ])
    .or_else(|_| nm(wifi::WIFI_LIST))
    .unwrap_or_default();
    let networks: Vec<_> = wifi::seen_from(&wifi::parse_wifi_list(&list), &[])
        .into_iter()
        .take(40)
        .map(|s| s.ssid)
        .collect();
    if stop.try_recv().is_ok() {
        return Err("CANCELLED");
    }
    // Never allow a fallback to an open or WEP hotspot. NetworkManager
    // supplies DHCP on the private subnet and keeps the profile in RAM.
    let unavailable = "HOTSPOT UNAVAILABLE. USE RESCAN OR THE KEYBOARD.";
    nm(&[
        "--wait",
        "5",
        "con",
        "add",
        "save",
        "no",
        "type",
        "wifi",
        "ifname",
        "wlan0",
        "con-name",
        &name,
        "autoconnect",
        "no",
        "ssid",
        &name,
        "wifi.mode",
        "ap",
        "wifi.band",
        "bg",
        "wifi-sec.key-mgmt",
        "wpa-psk",
        "wifi-sec.proto",
        "rsn",
        "wifi-sec.psk",
        &password,
        "ipv4.method",
        "shared",
        "ipv4.addresses",
        &format!("{IP}/24"),
        "ipv6.method",
        "disabled",
    ])
    .map_err(|_| unavailable)?;
    let _ap = Hotspot(name.clone());
    if stop.try_recv().is_ok() {
        return Err("CANCELLED");
    }
    nm(&["--wait", "15", "con", "up", "id", &name]).map_err(|_| unavailable)?;
    if stop.try_recv().is_ok() {
        return Err("CANCELLED");
    }
    let listener = TcpListener::bind((IP, 8080)).map_err(|_| unavailable)?;
    listener.set_nonblocking(true).map_err(|_| unavailable)?;
    tx.send(Update::Ready(Box::new(Card::new(name, password))))
        .map_err(|_| "CANCELLED")?;
    let page = form(&token, &networks);
    let started = Instant::now();
    while started.elapsed() < TTL {
        if stop.recv_timeout(Duration::from_millis(100)) != Err(mpsc::RecvTimeoutError::Timeout) {
            return Err("CANCELLED");
        }
        match listener.accept() {
            Ok((mut stream, addr)) => {
                if !matches!(addr.ip(), std::net::IpAddr::V4(ip) if ip.octets()[..3] == IP.octets()[..3])
                {
                    continue;
                }
                if let Ok(Some(network)) = handle(&mut stream, &page, &token) {
                    // Give the phone time to receive the response before dropping the AP.
                    std::thread::sleep(Duration::from_millis(500));
                    return Ok(network);
                }
            }
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {}
            Err(_) => return Err(unavailable),
        }
    }
    Err("PHONE SETUP EXPIRED")
}

fn form(token: &str, networks: &[String]) -> String {
    let options = networks
        .iter()
        .map(|s| {
            let escaped = s
                .replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;")
                .replace('"', "&quot;")
                .replace('\'', "&#39;");
            format!("<option value=\"{escaped}\">{escaped}</option>")
        })
        .collect::<String>();
    include_str!("phone/page.html")
        .replace("@TOKEN@", token)
        .replace("@NETWORKS@", &options)
}

fn credentials(body: &[u8], token: &str) -> Option<Network> {
    let mut fields = std::collections::HashMap::new();
    for (k, v) in form_urlencoded::parse(body) {
        if v.chars().any(|c| c.is_control() || c == '\u{fffd}') || fields.insert(k, v).is_some() {
            return None;
        }
    }
    if fields.get("token")? != token {
        return None;
    }
    let ssid = fields
        .get("ssid")
        .filter(|s| !s.is_empty())
        .or_else(|| fields.get("network"))?;
    if !(1..=32).contains(&ssid.len()) || ssid.starts_with('-') {
        return None;
    }
    let password = fields.get("password").filter(|p| !p.is_empty());
    if let Some(p) = password {
        let passphrase = (8..=63).contains(&p.len());
        let hex_key = p.len() == 64 && p.bytes().all(|c| c.is_ascii_hexdigit());
        if !passphrase && !hex_key {
            return None;
        }
    }
    Some((ssid.to_string(), password.map(|p| p.to_string())))
}

// Only two requests are supported. No keep-alive, chunking or external resources.
fn handle(stream: &mut TcpStream, page: &str, token: &str) -> io::Result<Option<Network>> {
    let limit = Duration::from_secs(2);
    stream.set_write_timeout(Some(limit))?;
    respond(stream, page, token, |s, remaining| {
        s.set_read_timeout(Some(remaining))
    })
}

fn respond<S: Read + Write>(
    stream: &mut S,
    page: &str,
    token: &str,
    deadline: impl Fn(&S, Duration) -> io::Result<()>,
) -> io::Result<Option<Network>> {
    let limit = Duration::from_secs(2);
    let start = Instant::now();
    let mut buf = [0; 8192];
    let mut used = 0;
    let mut network = None;
    let (status, body) = loop {
        let Some(left) = limit.checked_sub(start.elapsed()) else {
            return Ok(None);
        };
        deadline(stream, left)?;
        let n = stream.read(&mut buf[used..])?;
        if n == 0 {
            return Ok(None);
        }
        used += n;
        let Some(end) = buf[..used].windows(4).position(|w| w == b"\r\n\r\n") else {
            continue;
        };
        let Ok(head) = std::str::from_utf8(&buf[..end]) else {
            return Ok(None);
        };
        let mut lines = head.split("\r\n");
        let request = lines.next().unwrap_or_default();
        let mut headers = std::collections::HashMap::new();
        for line in lines {
            let Some((name, value)) = line.split_once(':') else {
                return Ok(None);
            };
            if headers
                .insert(name.trim().to_ascii_lowercase(), value.trim())
                .is_some()
            {
                return Ok(None);
            }
        }
        if headers.get("host") != Some(&"192.168.73.1:8080")
            || headers.contains_key("transfer-encoding")
        {
            return Ok(None);
        }
        match request {
            "GET / HTTP/1.1" => break ("200 OK", page),
            "POST /join HTTP/1.1"
                if headers.get("content-type") == Some(&"application/x-www-form-urlencoded")
                    && headers
                        .get("origin")
                        .is_none_or(|v| *v == URL.trim_end_matches('/')) =>
            {
                let Some(len) = headers
                    .get("content-length")
                    .and_then(|v| v.parse::<usize>().ok())
                    .filter(|&n| n <= 1024)
                else {
                    return Ok(None);
                };
                let offset = end + 4;
                if used < offset + len {
                    continue;
                }
                network = credentials(&buf[offset..offset + len], token);
                if network.is_some() {
                    break ("200 OK","<meta name=viewport content='width=device-width,initial-scale=1'><h2>Check the tablet</h2>Setup Wi-Fi will close. The tablet will show the connection result.");
                }
                break ("400 Bad Request","<meta name=viewport content='width=device-width,initial-scale=1'>Check the network name and password. <a href='/'>Try again</a>");
            }
            _ => break ("404 Not Found", "Not found"),
        }
    };
    write!(stream, "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nContent-Security-Policy: default-src 'none'; style-src 'unsafe-inline'; form-action 'self'; frame-ancestors 'none'\r\nConnection: close\r\n\r\n{body}",body.len())?;
    Ok(network)
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phone_credentials_are_bound_to_the_form_and_preserve_spaces() {
        let (ssid, password) =
            credentials(b"ssid=A%26B+&password=a%2Bb%3Dc123&token=abc", "abc").unwrap();
        assert_eq!(ssid, "A&B ");
        assert_eq!(password.as_deref(), Some("a+b=c123"));
        for bad in [
            "ssid=Home&password=12345678",
            "ssid=Home&token=old",
            "ssid=x%00&token=abc",
            "ssid=one&ssid=two&token=abc",
            "ssid=home&password=short&token=abc",
            "ssid=&token=abc",
        ] {
            assert!(credentials(bad.as_bytes(), "abc").is_none());
        }
    }

    #[test]
    fn nearby_network_names_are_text_only() {
        let page = form("abc", &["<script>&\"'".into()]);
        assert!(!page.contains("<script>"));
        assert!(page.contains("&lt;script&gt;&amp;&quot;"));
        assert!(page.contains("method=post"));
    }

    #[test]
    fn phone_form_handoff_is_local_bounded_and_one_request_only() {
        struct Exchange {
            input: std::io::Cursor<Vec<u8>>,
            output: Vec<u8>,
        }
        impl Read for Exchange {
            fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
                let n = buf.len().min(7);
                self.input.read(&mut buf[..n])
            }
        }
        impl Write for Exchange {
            fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
                self.output.write(bytes)
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        let exchange = |request: String| {
            let mut stream = Exchange {
                input: std::io::Cursor::new(request.into_bytes()),
                output: vec![],
            };
            let choice = respond(&mut stream, "setup", "abc", |_, _| Ok(())).unwrap();
            (choice, String::from_utf8(stream.output).unwrap())
        };
        let get = "GET / HTTP/1.1\r\nHost: 192.168.73.1:8080\r\n\r\n";
        assert!(exchange(get.into()).1.ends_with("setup"));
        let body = "network=Coffee+Shop&ssid=&password=abcdefgh&token=abc";
        let post=format!("POST /join HTTP/1.1\r\nHost: 192.168.73.1:8080\r\nOrigin: http://192.168.73.1:8080\r\nContent-Type: application/x-www-form-urlencoded\r\nContent-Length: {}\r\n\r\n{body}", body.len());
        let (result, reply) = exchange(post.clone());
        assert_eq!(
            result,
            Some(("Coffee Shop".into(), Some("abcdefgh".into())))
        );
        assert!(!reply.contains("abcdefgh"));
        for invalid in [
            post.replace("Origin: http://192.168.73.1", "Origin: http://example.org"),
            post.replace("Host: 192.168.73.1", "Host: example.org"),
            post.replace("token=abc", "token=xyz"),
            post.replace("Content-Length: ", "Content-Length: 5000"),
            String::new(),
        ] {
            assert!(exchange(invalid).0.is_none());
        }
    }

    #[test]
    fn dropping_setup_waits_for_worker_cleanup() {
        let (stop, cancel) = mpsc::channel();
        let (_tx, events) = mpsc::channel();
        let (done, finished) = mpsc::channel();
        let worker = std::thread::spawn(move || {
            cancel.recv().unwrap();
            done.send(()).unwrap();
        });
        drop(Setup {
            card: None,
            events,
            stop,
            worker: Some(worker),
        });
        assert!(finished.try_recv().is_ok());
    }
}
