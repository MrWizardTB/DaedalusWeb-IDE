//! Debugs Node.js through its inspector: JSON messages over a WebSocket.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use daedalus_ui::platform::ext::{Breakpoint, DebugCommand, DebugEvent, Debugger, Frame, Step, Value};
use daedalus_ui::platform::lsp;
use serde_json::{Value as Json, json};

pub struct Inspector;

enum In {
    Message(Json),
    Command(DebugCommand),
    Closed,
}

enum Asked {
    Breakpoint,
    Children(String),
    Evaluate(String),
}

impl Debugger for Inspector {
    fn run(
        &self,
        breakpoints: Vec<Breakpoint>,
        output: Receiver<String>,
        commands: Receiver<DebugCommand>,
        events: Box<dyn Fn(DebugEvent) + Send>,
    ) {
        // It says where it listens in its first lines.
        let mut url = None;
        while url.is_none() {
            match output.recv_timeout(Duration::from_secs(20)) {
                Ok(l) => url = l.find("ws://").map(|i| l[i..].trim().to_string()),
                Err(_) => return events(DebugEvent::Failed("Node.js did not say where its debugger is.".into())),
            }
        }
        let (tx, rx) = channel();
        let socket = match connect(&url.unwrap_or_default(), tx.clone()) {
            Ok(s) => s,
            Err(e) => return events(DebugEvent::Failed(e)),
        };
        std::thread::spawn(move || {
            for c in commands {
                if tx.send(In::Command(c)).is_err() {
                    return;
                }
            }
            tx.send(In::Closed).ok();
        });
        let mut s = Session {
            socket,
            next: 0,
            asked: HashMap::new(),
            set: Vec::new(),
            frames: Vec::new(),
            started: false,
            scripts: HashMap::new(),
            events,
        };
        s.talk(&breakpoints, &rx);
        (s.events)(DebugEvent::Ended);
    }
}

struct Session {
    socket: TcpStream,
    next: u64,
    asked: HashMap<u64, Asked>,
    /// The program's names of the breakpoints.
    set: Vec<String>,
    /// Ids of the paused frames.
    frames: Vec<String>,
    started: bool,
    /// Addresses of the program's files, by the number it gives them.
    scripts: HashMap<String, String>,
    events: Box<dyn Fn(DebugEvent) + Send>,
}

impl Session {
    fn send(&mut self, method: &str, params: Json) -> u64 {
        self.next += 1;
        let text = json!({"id": self.next, "method": method, "params": params}).to_string();
        write_frame(&mut self.socket, 1, text.as_bytes()).ok();
        self.next
    }

    fn breakpoints(&mut self, all: &[Breakpoint]) {
        for id in std::mem::take(&mut self.set) {
            self.send("Debugger.removeBreakpoint", json!({"breakpointId": id}));
        }
        for b in all {
            let id = self.send(
                "Debugger.setBreakpointByUrl",
                json!({"url": lsp::to_uri(&b.file), "lineNumber": b.line, "columnNumber": 0, "condition": b.condition}),
            );
            self.asked.insert(id, Asked::Breakpoint);
        }
    }

    fn talk(&mut self, breakpoints: &[Breakpoint], rx: &Receiver<In>) {
        self.send("Runtime.enable", json!({}));
        self.send("Debugger.enable", json!({}));
        self.send("Debugger.setAsyncCallStackDepth", json!({"maxDepth": 8}));
        self.breakpoints(breakpoints);
        self.send("Runtime.runIfWaitingForDebugger", json!({}));
        (self.events)(DebugEvent::Ready);
        for m in rx {
            match m {
                In::Closed => return,
                In::Command(c) => self.command(c),
                In::Message(m) => {
                    if !self.message(&m) {
                        return;
                    }
                }
            }
        }
    }

    fn command(&mut self, c: DebugCommand) {
        match c {
            DebugCommand::Breakpoints(b) => self.breakpoints(&b),
            DebugCommand::Resume => drop(self.send("Debugger.resume", json!({}))),
            DebugCommand::Pause => drop(self.send("Debugger.pause", json!({}))),
            DebugCommand::Step(s) => {
                let m = match s {
                    Step::Over => "Debugger.stepOver",
                    Step::Into => "Debugger.stepInto",
                    Step::Out => "Debugger.stepOut",
                };
                self.send(m, json!({}));
            }
            DebugCommand::Expand(r) => {
                let id = self.send(
                    "Runtime.getProperties",
                    json!({"objectId": r, "ownProperties": true, "generatePreview": true}),
                );
                self.asked.insert(id, Asked::Children(r));
            }
            DebugCommand::Evaluate { frame, text } => {
                let Some(f) = self.frames.get(frame).cloned() else {
                    return;
                };
                let id = self.send(
                    "Debugger.evaluateOnCallFrame",
                    json!({"callFrameId": f, "expression": text, "generatePreview": true, "objectGroup": "asked"}),
                );
                self.asked.insert(id, Asked::Evaluate(text));
            }
        }
    }

    /// `false` when the program is done.
    fn message(&mut self, m: &Json) -> bool {
        if let Some(asked) = m["id"].as_u64().and_then(|id| self.asked.remove(&id)) {
            let r = &m["result"];
            match asked {
                Asked::Breakpoint => self.set.extend(r["breakpointId"].as_str().map(str::to_string)),
                Asked::Children(reference) => (self.events)(DebugEvent::Children {
                    reference,
                    values: children(r),
                }),
                Asked::Evaluate(text) => {
                    let e = &r["exceptionDetails"];
                    let result = if e.is_object() {
                        Err(describe(&e["exception"]).lines().next().unwrap_or_default().to_string())
                    } else if m["error"].is_object() {
                        Err(m["error"]["message"].as_str().unwrap_or("It failed").into())
                    } else {
                        Ok(value("", &r["result"]))
                    };
                    (self.events)(DebugEvent::Evaluated { text, result });
                }
            }
            return true;
        }
        let p = &m["params"];
        match m["method"].as_str().unwrap_or_default() {
            "Debugger.scriptParsed" => {
                let text = |k: &str| p[k].as_str().unwrap_or_default().to_string();
                if text("url").starts_with("file:") {
                    self.scripts.insert(text("scriptId"), text("url"));
                }
            }
            "Debugger.paused" => {
                let hit = p["hitBreakpoints"].as_array().is_some_and(|h| !h.is_empty());
                // It always stops before the first line; the user did not ask for it.
                let first = !std::mem::replace(&mut self.started, true);
                if first && !hit && p["reason"] == "Break on start" {
                    self.send("Debugger.resume", json!({}));
                    return true;
                }
                let calls = p["callFrames"].as_array().cloned().unwrap_or_default();
                self.frames = calls
                    .iter()
                    .map(|f| f["callFrameId"].as_str().unwrap_or_default().into())
                    .collect();
                let reason = match p["reason"].as_str().unwrap_or_default() {
                    _ if hit => "Stopped at a breakpoint".to_string(),
                    "exception" | "promiseRejection" => {
                        format!("Stopped: {}", describe(&p["data"]).lines().next().unwrap_or("an error"))
                    }
                    _ => "Stopped".into(),
                };
                (self.events)(DebugEvent::Paused {
                    reason,
                    frames: calls.iter().map(|f| frame(f, &self.scripts)).collect(),
                });
            }
            "Debugger.resumed" => {
                self.frames.clear();
                (self.events)(DebugEvent::Resumed);
            }
            // It now waits for the debugger to leave.
            "Runtime.executionContextDestroyed" | "Inspector.detached" => return false,
            _ => {}
        }
        true
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        write_frame(&mut self.socket, 8, &[]).ok();
        self.socket.shutdown(std::net::Shutdown::Both).ok();
    }
}

fn frame(f: &Json, scripts: &HashMap<String, String>) -> Frame {
    let script = f["location"]["scriptId"].as_str().unwrap_or_default();
    let name = f["functionName"]
        .as_str()
        .filter(|n| !n.is_empty())
        .unwrap_or("(top level)");
    let scopes = f["scopeChain"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|s| s["type"] != "global")
        .map(|s| Value {
            name: match s["type"].as_str().unwrap_or_default() {
                "local" => "Local".into(),
                "block" => "Block".into(),
                "closure" => "Closure".into(),
                "module" => "Module".into(),
                "script" => "Script".into(),
                "catch" => "Catch".into(),
                t => t.into(),
            },
            reference: s["object"]["objectId"].as_str().map(str::to_string),
            ..Value::default()
        });
    Frame {
        name: name.into(),
        file: scripts.get(script).and_then(|u| lsp::from_uri(u)),
        line: f["location"]["lineNumber"].as_u64().unwrap_or(0) as usize,
        scopes: scopes.collect(),
    }
}

fn children(r: &Json) -> Vec<Value> {
    let list = r["result"].as_array().into_iter().flatten();
    let mut out: Vec<Value> = list
        .filter(|p| p["enumerable"] != false || p["name"] == "length" || p["name"] == "message")
        .take(500)
        .map(|p| match p["get"].is_object() && !p["value"].is_object() {
            true => Value {
                name: p["name"].as_str().unwrap_or_default().into(),
                text: "(computed)".into(),
                ..Value::default()
            },
            false => value(p["name"].as_str().unwrap_or_default(), &p["value"]),
        })
        .collect();
    let inner = r["internalProperties"].as_array().into_iter().flatten();
    out.extend(
        inner
            .filter(|p| p["name"] == "[[Entries]]")
            .map(|p| value("entries", &p["value"])),
    );
    out
}

fn value(name: &str, v: &Json) -> Value {
    let kind = v["type"].as_str().unwrap_or("undefined");
    Value {
        name: name.into(),
        text: describe(v),
        kind: kind.into(),
        reference: v["objectId"]
            .as_str()
            .filter(|_| kind == "object" || kind == "function")
            .map(str::to_string),
    }
}

fn describe(v: &Json) -> String {
    let long = |s: &str| s.chars().take(300).collect::<String>();
    match v["type"].as_str().unwrap_or("undefined") {
        "string" => long(&v["value"].to_string()),
        "undefined" => "undefined".into(),
        "object" if v["subtype"] == "null" => "null".into(),
        "function" => {
            let d = v["description"].as_str().unwrap_or_default();
            long(d.lines().next().unwrap_or("function"))
        }
        "object" => {
            let d = v["description"].as_str().unwrap_or("Object");
            let p = &v["preview"];
            if !p["properties"].is_array() || v["subtype"] == "error" {
                return long(d);
            }
            let array = v["subtype"] == "array";
            let parts: Vec<String> = p["properties"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|p| {
                    let text = p["value"].as_str().unwrap_or_default();
                    let text = if p["type"] == "string" {
                        format!("\"{text}\"")
                    } else {
                        text.to_string()
                    };
                    if array {
                        text
                    } else {
                        format!("{}: {text}", p["name"].as_str().unwrap_or_default())
                    }
                })
                .collect();
            let more = if p["overflow"] == true { ", …" } else { "" };
            let (a, b) = if array { ("[", "]") } else { ("{", "}") };
            let head = if d == "Object" || array {
                String::new()
            } else {
                format!("{d} ")
            };
            long(&format!("{head}{a}{}{more}{b}", parts.join(", ")))
        }
        _ => v["description"].as_str().map_or_else(|| v["value"].to_string(), long),
    }
}

// ---- WebSocket --------------------------------------------------------------

fn connect(url: &str, to: Sender<In>) -> Result<TcpStream, String> {
    let rest = url.strip_prefix("ws://").ok_or("Not the address of a debugger.")?;
    let (host, path) = rest.split_once('/').ok_or("Not the address of a debugger.")?;
    if !host.starts_with("127.0.0.1:") {
        return Err("The debugger is not on this computer.".into());
    }
    let mut s = TcpStream::connect(host).map_err(|e| format!("No connection to the debugger: {e}"))?;
    let hello = format!(
        "GET /{path} HTTP/1.1\r\nHost: {host}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: ZGFlZGFsdXMtZGVidWdnZQ==\r\nSec-WebSocket-Version: 13\r\n\r\n"
    );
    s.write_all(hello.as_bytes()).map_err(|e| e.to_string())?;
    let mut r = BufReader::new(s.try_clone().map_err(|e| e.to_string())?);
    let mut line = String::new();
    r.read_line(&mut line).map_err(|e| e.to_string())?;
    if !line.contains(" 101 ") {
        return Err(format!("The debugger refused: {}", line.trim()));
    }
    while line.trim() != "" {
        line.clear();
        r.read_line(&mut line).map_err(|e| e.to_string())?;
    }
    std::thread::spawn(move || {
        while let Some(text) = read_message(&mut r) {
            if let Ok(m) = serde_json::from_slice(&text)
                && to.send(In::Message(m)).is_err()
            {
                return;
            }
        }
        to.send(In::Closed).ok();
    });
    Ok(s)
}

/// Clients must mask what they send; a mask of zeros changes nothing.
fn write_frame(s: &mut impl Write, kind: u8, data: &[u8]) -> std::io::Result<()> {
    let mut head = vec![0x80 | kind];
    match data.len() {
        n if n < 126 => head.push(0x80 | n as u8),
        n if n < 65536 => {
            head.push(0x80 | 126);
            head.extend((n as u16).to_be_bytes());
        }
        n => {
            head.push(0x80 | 127);
            head.extend((n as u64).to_be_bytes());
        }
    }
    head.extend([0; 4]);
    head.extend(data);
    s.write_all(&head)
}

/// One whole message, from as many frames as it takes.
fn read_message(r: &mut impl Read) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    loop {
        let mut h = [0; 2];
        r.read_exact(&mut h).ok()?;
        let n = match h[1] & 127 {
            126 => {
                let mut b = [0; 2];
                r.read_exact(&mut b).ok()?;
                u64::from(u16::from_be_bytes(b))
            }
            127 => {
                let mut b = [0; 8];
                r.read_exact(&mut b).ok()?;
                u64::from_be_bytes(b)
            }
            n => u64::from(n),
        };
        if n > 256 << 20 {
            return None;
        }
        let mut data = vec![0; n as usize];
        r.read_exact(&mut data).ok()?;
        match h[0] & 15 {
            0..=2 => out.extend(data),
            8 => return None,
            _ => continue,
        }
        if h[0] & 0x80 != 0 {
            return Some(out);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::BufRead;
    use std::process::{Command, Stdio};

    use daedalus_ui::platform::project::test_dir;

    use super::*;

    #[test]
    fn frames_of_every_length_come_back() {
        for n in [5, 200, 70_000] {
            let mut sent = Vec::new();
            write_frame(&mut sent, 1, &vec![b'a'; n]).expect("writes");
            // Without the mask, as a server would send it.
            let head = if n < 126 {
                2
            } else if n < 65536 {
                4
            } else {
                10
            };
            sent[1] &= 127;
            sent.drain(head..head + 4);
            assert_eq!(read_message(&mut &sent[..]).map(|m| m.len()), Some(n));
        }
    }

    /// The real thing: stops at a breakpoint, reads a value, and goes on.
    #[test]
    fn it_debugs_a_program() {
        let d = test_dir("inspector").canonicalize().expect("exists");
        let file = d.join("a.mjs");
        std::fs::write(
            &file,
            "function add(a, b) {\n  const sum = a + b;\n  return sum;\n}\nconsole.log(add(2, 40));\n",
        )
        .expect("writes");
        let node = Command::new("node")
            .arg("--inspect-brk=127.0.0.1:0")
            .arg(&file)
            .stderr(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn();
        let Ok(mut node) = node else {
            eprintln!("Node.js is not installed; not tested");
            return;
        };
        let (lines, output) = channel();
        let err = BufReader::new(node.stderr.take().expect("piped"));
        std::thread::spawn(move || err.lines().map_while(Result::ok).for_each(|l| drop(lines.send(l))));
        let (tell, orders) = channel();
        let (say, heard) = channel();
        let at = vec![Breakpoint {
            file: file.clone(),
            line: 2,
            condition: String::new(),
        }];
        std::thread::spawn(move || Inspector.run(at, output, orders, Box::new(move |e| drop(say.send(e)))));
        let next = || heard.recv_timeout(Duration::from_secs(20)).expect("something happens");
        let frames = loop {
            match next() {
                DebugEvent::Paused { frames, .. } => break frames,
                DebugEvent::Failed(e) => panic!("{e}"),
                _ => {}
            }
        };
        assert_eq!(
            (frames[0].name.as_str(), frames[0].line, frames[0].file.as_ref()),
            ("add", 2, Some(&file))
        );
        tell.send(DebugCommand::Expand(
            frames[0].scopes[0].reference.clone().expect("has one"),
        ))
        .expect("sends");
        let DebugEvent::Children { values, .. } = next() else {
            panic!("no values")
        };
        assert!(values.iter().any(|v| v.name == "sum" && v.text == "42"), "{values:?}");
        tell.send(DebugCommand::Evaluate {
            frame: 0,
            text: "[a, 'x']".into(),
        })
        .expect("sends");
        let DebugEvent::Evaluated { result: Ok(v), .. } = next() else {
            panic!("no answer")
        };
        assert_eq!(v.text, "[2, \"x\"]");
        tell.send(DebugCommand::Resume).expect("sends");
        while !matches!(next(), DebugEvent::Ended) {}
        assert!(node.wait().expect("ends").success());
    }
}
