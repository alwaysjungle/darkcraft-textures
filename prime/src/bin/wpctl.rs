//! `wpctl [--port N] [--wait S] <method> ['{json params}']`: one JSON-RPC 2.0 call to a running
//! `worldplanner --serve` (docs/AGENT_API.md). Prints the reply JSON on one line; exits 1 when the
//! reply holds an error, 2 when no server answers (it retries the connection for `--wait` s,
//! default 5). `map.load` relaunches the server: wpctl then reconnects and waits for ready.
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};

fn call(port: u16, wait: f64, method: &str, params: &Value) -> Result<Value, String> {
    let t0 = Instant::now();
    let s = loop {
        match TcpStream::connect(("127.0.0.1", port)) {
            Ok(s) => break s,
            Err(e) if t0.elapsed().as_secs_f64() >= wait => return Err(format!("no server on 127.0.0.1:{port}: {e}")),
            Err(_) => std::thread::sleep(Duration::from_millis(250)),
        }
    };
    let mut w = s.try_clone().map_err(|e| e.to_string())?;
    writeln!(w, "{}", json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params})).map_err(|e| e.to_string())?;
    let mut line = String::new();
    BufReader::new(s).read_line(&mut line).map_err(|e| e.to_string())?;
    serde_json::from_str(line.trim()).map_err(|e| format!("bad reply ({e}): {}", line.trim()))
}

fn main() {
    let mut a: Vec<String> = std::env::args().skip(1).collect();
    let (mut port, mut wait) = (47800u16, 5.0f64);
    while a.first().is_some_and(|s| s.starts_with("--")) {
        let flag = a.remove(0);
        let v = if a.is_empty() { String::new() } else { a.remove(0) };
        match flag.as_str() {
            "--port" => port = v.parse().unwrap_or(port),
            "--wait" => wait = v.parse().unwrap_or(wait),
            _ => {
                eprintln!("wpctl: unknown flag {flag}");
                std::process::exit(2);
            }
        }
    }
    let Some(method) = a.first().cloned() else {
        eprintln!("usage: wpctl [--port N] [--wait S] <method> ['{{json params}}']");
        std::process::exit(2);
    };
    let params: Value = match a.get(1) {
        Some(p) => serde_json::from_str(p).unwrap_or_else(|e| {
            eprintln!("wpctl: params are not JSON ({e})");
            std::process::exit(2);
        }),
        None => json!({}),
    };
    let mut r = call(port, wait, &method, &params);
    // map.load: the server starts again on the new map; reconnect and wait until it is ready
    if method == "map.load" && r.as_ref().is_ok_and(|v| v["result"]["relaunch"] == json!(true)) {
        std::thread::sleep(Duration::from_millis(1500));
        let t = params.get("timeout_s").cloned().unwrap_or(json!(300));
        r = call(port, 120.0, "engine.wait_ready", &json!({"timeout_s": t}));
    }
    match r {
        Err(e) => {
            eprintln!("wpctl: {e}");
            std::process::exit(2);
        }
        Ok(v) => {
            println!("{v}");
            std::process::exit(if v.get("error").is_some() { 1 } else { 0 });
        }
    }
}
