//! A small server for pages: only on this computer, only files of one
//! folder, and the page follows every save.

use std::collections::{BTreeMap, HashMap};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, SystemTime};

/// The argument that starts the program as this server.
pub const SERVE: &str = "--serve-page";

const EVENTS: &str = "/__daedalus_live";

/// Loads the page again after a save. Styles change without that.
const SCRIPT: &str = "<script>(()=>{const e=new EventSource('/__daedalus_live');e.onmessage=m=>{if(m.data!=='css'){location.reload();return}\
document.querySelectorAll('link[rel~=stylesheet]').forEach(l=>{const u=new URL(l.href);if(u.host!==location.host)return;\
u.searchParams.set('daedalus',Date.now());l.href=u.href})}})()</script>";

type Served = Arc<Mutex<BTreeMap<PathBuf, Option<SystemTime>>>>;

fn listen(root: &Path) -> Result<u16, String> {
    let root = root.canonicalize().map_err(|e| format!("{}: {e}", root.display()))?;
    // The same folder gets the same port again, so the address stays.
    let sum = root
        .to_string_lossy()
        .bytes()
        .fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b.into()));
    let port = 41_000 + (sum % 2000) as u16;
    let l = TcpListener::bind(("127.0.0.1", port))
        .or_else(|_| TcpListener::bind(("127.0.0.1", 0)))
        .map_err(|e| format!("The page server did not start: {e}"))?;
    let port = l.local_addr().map_err(|e| e.to_string())?.port();
    let served = Served::default();
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            let (root, served) = (root.clone(), served.clone());
            std::thread::spawn(move || {
                answer(s, &root, &served, port).ok();
            });
        }
    });
    Ok(port)
}

/// The address of a file, from the server of its project.
pub fn address(root: &Path, file: &Path) -> Result<String, String> {
    static SERVERS: LazyLock<Mutex<HashMap<PathBuf, u16>>> = LazyLock::new(Mutex::default);
    let mut all = SERVERS.lock().map_err(|e| e.to_string())?;
    let port = match all.get(root) {
        Some(p) => *p,
        None => {
            let p = listen(root)?;
            all.insert(root.into(), p);
            p
        }
    };
    let rel = file.strip_prefix(root).map_err(|_| "The file is not in the project.")?;
    Ok(url(port, rel))
}

fn url(port: u16, rel: &Path) -> String {
    let mut out = format!("http://localhost:{port}");
    for part in rel.iter() {
        out.push('/');
        for b in part.to_string_lossy().bytes() {
            if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
                out.push(b as char);
            } else {
                out.push_str(&format!("%{b:02X}"));
            }
        }
    }
    out
}

/// Runs until it is stopped: `<folder> <page>`.
pub fn serve(args: &[String]) -> Result<(), String> {
    let [root, page] = args else {
        return Err(format!("Usage: {SERVE} <folder> <page>"));
    };
    let port = listen(Path::new(root))?;
    let address = url(port, Path::new(page));
    println!("The page is at {address}");
    println!("It loads again after every save.");
    show(&address);
    loop {
        std::thread::sleep(Duration::from_secs(3600));
    }
}

/// Opens the address in the usual browser.
fn show(address: &str) {
    let (program, first): (&str, &[&str]) = if cfg!(target_os = "macos") {
        ("open", &[])
    } else if cfg!(windows) {
        ("rundll32", &["url.dll,FileProtocolHandler"])
    } else {
        ("xdg-open", &[])
    };
    let quiet = std::process::Stdio::null;
    let made = std::process::Command::new(program)
        .args(first)
        .arg(address)
        .stdin(quiet())
        .stdout(quiet())
        .stderr(quiet())
        .spawn();
    match made {
        Ok(mut c) => drop(std::thread::spawn(move || c.wait())),
        Err(_) => println!("No browser was started. Click the address to open it."),
    }
}

fn answer(s: TcpStream, root: &Path, served: &Served, port: u16) -> std::io::Result<()> {
    s.set_read_timeout(Some(Duration::from_secs(15)))?;
    let mut lines = BufReader::new(s.try_clone()?.take(64 * 1024)).lines();
    let first = lines.next().transpose()?.unwrap_or_default();
    let mut host = String::new();
    for l in lines {
        let l = l?;
        if l.is_empty() {
            break;
        }
        if let Some((k, v)) = l.split_once(':')
            && k.eq_ignore_ascii_case("host")
        {
            host = v.trim().to_lowercase();
        }
    }
    let mut parts = first.split(' ');
    let (method, path) = (parts.next().unwrap_or_default(), parts.next().unwrap_or("/"));
    // A foreign page that points its own name at this computer gets nothing.
    let ours = [format!("localhost:{port}"), format!("127.0.0.1:{port}")].contains(&host);
    if !ours {
        return send(s, "403 Forbidden", "text/plain", b"Only for this computer.", method);
    }
    if method != "GET" && method != "HEAD" {
        return send(s, "405 Method Not Allowed", "text/plain", b"Only GET.", method);
    }
    let path = path.split(['?', '#']).next().unwrap_or("/");
    if path == EVENTS {
        return events(s, served);
    }
    let Some(file) = find(root, path) else {
        let text = format!(
            "<!doctype html><title>Not found</title><p>{} is not in the project.</p>{SCRIPT}",
            escape(path)
        );
        return send(s, "404 Not Found", "text/html; charset=utf-8", text.as_bytes(), method);
    };
    // The browser asks relative to a folder only with the slash.
    if file.ends_with("index.html") && !path.ends_with('/') && !path.ends_with("index.html") {
        let mut s = s;
        return write!(
            s,
            "HTTP/1.1 302 Found\r\nLocation: {path}/\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        );
    }
    let mut body = std::fs::read(&file)?;
    if let Ok(mut m) = served.lock() {
        m.insert(file.clone(), modified(&file));
    }
    let kind = mime(&file);
    if kind.starts_with("text/html") {
        let at = body
            .windows(7)
            .rposition(|w| w.eq_ignore_ascii_case(b"</body>"))
            .unwrap_or(body.len());
        body.splice(at..at, SCRIPT.bytes());
    }
    send(s, "200 OK", kind, &body, method)
}

fn send(mut s: TcpStream, status: &str, kind: &str, body: &[u8], method: &str) -> std::io::Result<()> {
    write!(
        s,
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n",
        body.len()
    )?;
    if method != "HEAD" {
        s.write_all(body)?;
    }
    s.flush()
}

/// Tells the page when a file it uses was saved.
fn events(mut s: TcpStream, served: &Served) -> std::io::Result<()> {
    write!(
        s,
        "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n"
    )?;
    let state = || {
        served
            .lock()
            .map(|m| m.keys().map(|k| (k.clone(), modified(k))).collect::<BTreeMap<_, _>>())
            .unwrap_or_default()
    };
    let mut before = state();
    for n in 1u32.. {
        std::thread::sleep(Duration::from_millis(250));
        let now = state();
        let changed: Vec<_> = now
            .iter()
            .filter(|(k, t)| before.get(*k).is_some_and(|b| b != *t && t.is_some()))
            .map(|c| c.0)
            .collect();
        if !changed.is_empty() {
            let css = changed.iter().all(|c| c.extension().is_some_and(|e| e == "css"));
            write!(s, "data: {}\n\n", if css { "css" } else { "page" })?;
            s.flush()?;
        } else if n.is_multiple_of(20) {
            // Notices when the page is gone.
            s.write_all(b": \n\n")?;
            s.flush()?;
        }
        before = now;
    }
    Ok(())
}

fn modified(p: &Path) -> Option<SystemTime> {
    std::fs::metadata(p).and_then(|m| m.modified()).ok()
}

/// The file of an address, if it is in the folder and nothing hidden.
fn find(root: &Path, path: &str) -> Option<PathBuf> {
    let path = decode(path)?;
    let mut file = root.to_path_buf();
    for part in path.split('/').filter(|p| !p.is_empty()) {
        // Also stops "..", ".env" and ".git".
        if part.starts_with('.') || part.contains(['\\', '\0', ':']) {
            return None;
        }
        file.push(part);
    }
    if file.is_dir() {
        file.push("index.html");
    }
    // A link must not lead out of the folder.
    let real = file.canonicalize().ok()?;
    (real.starts_with(root) && real.is_file()).then_some(file)
}

fn decode(s: &str) -> Option<String> {
    let mut out = Vec::new();
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            out.push(u8::from_str_radix(s.get(i + 1..i + 3)?, 16).ok()?);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;")
}

fn mime(p: &Path) -> &'static str {
    match p.extension().and_then(|e| e.to_str()).unwrap_or_default() {
        "html" | "htm" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "json" | "map" => "application/json",
        "webmanifest" => "application/manifest+json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "ico" => "image/x-icon",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        "wasm" => "application/wasm",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "pdf" => "application/pdf",
        "txt" | "md" => "text/plain; charset=utf-8",
        "xml" => "application/xml",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use daedalus_ui::platform::project::test_dir;

    use super::*;

    fn ask(port: u16, path: &str, host: &str) -> String {
        let mut s = TcpStream::connect(("127.0.0.1", port)).expect("connects");
        write!(s, "GET {path} HTTP/1.1\r\nHost: {host}\r\n\r\n").expect("sends");
        let mut out = String::new();
        s.read_to_string(&mut out).expect("reads");
        out
    }

    #[test]
    fn it_serves_the_folder_and_nothing_else() {
        let d = test_dir("live").canonicalize().expect("exists");
        std::fs::create_dir_all(d.join("site/sub dir")).expect("makes");
        std::fs::write(d.join("secret.txt"), "secret").expect("writes");
        std::fs::write(d.join("site/index.html"), "<body>hi</body>").expect("writes");
        std::fs::write(d.join("site/.env"), "secret").expect("writes");
        std::fs::write(d.join("site/sub dir/a.css"), "a{}").expect("writes");
        #[cfg(unix)]
        std::os::unix::fs::symlink(d.join("secret.txt"), d.join("site/link.txt")).expect("links");
        let root = d.join("site");
        let port = listen(&root).expect("listens");
        let host = format!("localhost:{port}");
        let page = ask(port, "/", &host);
        assert!(
            page.starts_with("HTTP/1.1 200") && page.contains("hi<script>") && page.ends_with("</body>"),
            "{page}"
        );
        assert!(ask(port, "/sub%20dir/a.css?x=1", &host).contains("text/css"));
        for bad in ["/../secret.txt", "/%2e%2e/secret.txt", "/.env", "/link.txt", "/none"] {
            let a = ask(port, bad, &host);
            assert!(a.starts_with("HTTP/1.1 404") && !a.contains("secret\n"), "{bad}: {a}");
        }
        assert!(ask(port, "/", "evil.example").starts_with("HTTP/1.1 403"));
        assert_eq!(
            url(1, Path::new("sub dir/ä.html")),
            "http://localhost:1/sub%20dir/%C3%A4.html"
        );
    }

    #[test]
    fn a_save_reaches_the_page() {
        let d = test_dir("live-save").canonicalize().expect("exists");
        std::fs::write(d.join("a.css"), "a{}").expect("writes");
        let port = listen(&d).expect("listens");
        let host = format!("localhost:{port}");
        ask(port, "/a.css", &host);
        let mut s = TcpStream::connect(("127.0.0.1", port)).expect("connects");
        write!(s, "GET {EVENTS} HTTP/1.1\r\nHost: {host}\r\n\r\n").expect("sends");
        s.set_read_timeout(Some(Duration::from_secs(5))).expect("sets");
        let mut lines = BufReader::new(s).lines().map_while(Result::ok);
        assert!(lines.by_ref().any(|l| l.is_empty()), "the head ends");
        std::thread::sleep(Duration::from_millis(400));
        std::fs::write(d.join("a.css"), "a{b:c}").expect("writes");
        assert_eq!(lines.find(|l| l.starts_with("data")), Some("data: css".into()));
    }
}
