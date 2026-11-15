//! Hosts that reach a real engine.
//!
//! `TcpHost` speaks the engine's JSON-RPC over TCP on 127.0.0.1: one request line out, one reply
//! line back, the connection kept between calls. `ProcHost` runs the engine's headless one-shot
//! forms (`worldplanner --anim` / `--animator`), one process per call, for the methods that need
//! no running engine. The wire contract both follow is `specs/wire.md`.

#![forbid(unsafe_code)]

use std::ffi::OsString;
use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use crate::host::{Host, HostError, HostErrorKind};
use crate::json::Json;

/// The engine's default agent port.
pub const DEFAULT_PORT: u16 = 47800;

/// Seconds a `TcpHost` waits for one reply line unless `with_read_timeout` says otherwise.
/// The engine ends a waiting method after its own `timeout_s`, 600 s when the call names none
/// (wire.md 3.3), so 630 s lets the engine's answer always arrive first.
pub const DEFAULT_READ_TIMEOUT_S: f64 = 630.0;

/// Seconds a `ProcHost` lets one headless run take unless `with_timeout` says otherwise.
pub const DEFAULT_HEADLESS_TIMEOUT_S: f64 = 600.0;

/// A reply line longer than this is refused as a bad reply. The engine's own cap is 65536 bytes.
pub const MAX_REPLY_BYTES: usize = 8 * 1024 * 1024;

/// Pause between connection attempts, as `wpctl` does.
const RETRY_EVERY: Duration = Duration::from_millis(250);
/// How long one connection attempt may take. On Windows a refused loopback connection is retried by
/// the system for about two seconds before it fails; a listening port answers within a millisecond,
/// so there is nothing to gain by waiting that long.
const CONNECT_TIMEOUT: Duration = Duration::from_millis(300);
/// The engine clamps every `timeout_s` to this many seconds.
const SERVER_TIMEOUT_MAX_S: f64 = 3600.0;
/// Extra seconds granted on top of a call's own `timeout_s`, for the frame that writes the reply.
const TIMEOUT_MARGIN_S: f64 = 30.0;
/// After `map.load`: how long the old engine process is left to go away before reconnecting.
const RELAUNCH_PAUSE_S: f64 = 1.5;
/// After `map.load`: how long the new engine process is given to open the port.
const RELAUNCH_WINDOW_S: f64 = 120.0;
/// After `map.load`: the `timeout_s` sent with `engine.wait_ready` when the call named none.
const RELAUNCH_READY_S: i64 = 300;
/// No wait is longer than this (about thirty years), so no duration arithmetic can overflow.
const MAX_SECONDS: f64 = 1.0e9;
/// How much of an unusable reply an error message quotes.
const PREVIEW_CHARS: usize = 200;
/// The most output kept from one headless run.
const MAX_CAPTURE_BYTES: usize = 64 * 1024 * 1024;
/// After the engine process is stopped: how long each output reader gets to finish.
const KILL_GRACE: Duration = Duration::from_millis(100);
/// After the engine process ends by itself: how long each output reader gets to finish.
const EXIT_GRACE: Duration = Duration::from_secs(1);

/// Counts params files, so two calls in one process never share a file name.
static PARAMS_FILE_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Seconds as a `Duration`; negative and NaN become zero, huge and infinite become `MAX_SECONDS`.
fn seconds(value: f64) -> Duration {
    if value.is_nan() || value <= 0.0 {
        Duration::ZERO
    } else if value >= MAX_SECONDS {
        Duration::from_secs(MAX_SECONDS as u64)
    } else {
        Duration::from_secs_f64(value)
    }
}

/// A duration as seconds for a message: `630`, `0.3`.
fn show_seconds(limit: Duration) -> String {
    let value = limit.as_secs_f64();
    if value.fract() == 0.0 {
        format!("{value:.0}")
    } else {
        format!("{value:.3}").trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

/// The first `PREVIEW_CHARS` characters of `text`, with `...` when something was cut.
fn preview(text: &str) -> String {
    let mut out: String = text.chars().take(PREVIEW_CHARS).collect();
    if text.chars().nth(PREVIEW_CHARS).is_some() {
        out.push_str("...");
    }
    out
}

/// Params as the object the engine expects: `null` becomes `{}`, anything else that is not an object is refused.
fn object_params(params: Json) -> Result<Json, HostError> {
    if params.is_null() {
        return Ok(Json::Obj(Vec::new()));
    }
    if params.as_obj().is_some() {
        return Ok(params);
    }
    Err(HostError::new(HostErrorKind::Unsupported, "params must be a JSON object")
        .with_hint("pass key and value pairs, or nothing at all"))
}

/// Takes the value under `key` out of an object, leaving `null` there.
fn take_key(object: &mut Json, key: &str) -> Option<Json> {
    match object {
        Json::Obj(entries) => entries.iter_mut().find(|(name, _)| name == key).map(|(_, value)| std::mem::take(value)),
        _ => None,
    }
}

/// True when `result` is an object whose `key` is `true`.
fn flag(result: &Json, key: &str) -> bool {
    result.get(key).and_then(Json::as_bool) == Some(true)
}

// ---------------------------------------------------------------------------------------------
// The live engine
// ---------------------------------------------------------------------------------------------

/// The live engine, reached over its JSON-RPC port on 127.0.0.1.
///
/// Nothing is opened until the first call. The connection is then kept: the engine serves any
/// number of requests on one connection, strictly in order. After any failure other than an
/// error the engine itself reported, the connection is dropped, so a late reply can never answer
/// a later request; the next call opens a new one. A kept connection that the engine closed in
/// the meantime (it quit, or relaunched for another client) is noticed before a request is sent
/// and replaced.
#[derive(Debug)]
pub struct TcpHost {
    port: u16,
    wait: Duration,
    read_timeout: Duration,
    relaunch_pause: Duration,
    relaunch_window: Duration,
    stream: Option<TcpStream>,
    connected_before: bool,
    next_id: i64,
}

impl TcpHost {
    /// A host for the engine on `127.0.0.1:port`. It connects lazily, on the first call.
    pub fn new(port: u16) -> TcpHost {
        TcpHost {
            port,
            wait: Duration::ZERO,
            read_timeout: seconds(DEFAULT_READ_TIMEOUT_S),
            relaunch_pause: seconds(RELAUNCH_PAUSE_S),
            relaunch_window: seconds(RELAUNCH_WINDOW_S),
            stream: None,
            connected_before: false,
            next_id: 1,
        }
    }

    /// Keeps retrying the first connection for this many seconds, every 250 ms, for an engine
    /// that is still starting. The default is 0: one attempt. Once a connection has been made,
    /// a later reconnect is always one attempt.
    pub fn with_wait(mut self, seconds_to_wait: f64) -> TcpHost {
        self.wait = seconds(seconds_to_wait);
        self
    }

    /// How many seconds to wait for one reply line (default `DEFAULT_READ_TIMEOUT_S`). A call
    /// whose params carry their own `timeout_s` is given at least that long plus 30 s whatever
    /// this is set to, because the engine may take that long before it answers at all.
    pub fn with_read_timeout(mut self, seconds_to_wait: f64) -> TcpHost {
        self.read_timeout = seconds(seconds_to_wait).max(Duration::from_millis(1));
        self
    }

    /// What happens after `map.load` relaunches the engine: pause this long, then retry the
    /// connection for up to `window_seconds`. The defaults are 1.5 and 120, the values `wpctl`
    /// uses; tests shorten them.
    pub fn with_relaunch_timing(mut self, pause_seconds: f64, window_seconds: f64) -> TcpHost {
        self.relaunch_pause = seconds(pause_seconds);
        self.relaunch_window = seconds(window_seconds);
        self
    }

    /// The port this host talks to.
    pub fn port(&self) -> u16 {
        self.port
    }

    /// Drops the connection, if there is one. The next call reconnects.
    pub fn close(&mut self) {
        self.stream = None;
    }

    /// How long one reply may take: the read timeout, stretched for a call that names its own `timeout_s`.
    fn reply_limit(&self, timeout_s: Option<f64>) -> Duration {
        match timeout_s {
            Some(own) if own.is_finite() && own > 0.0 => {
                self.read_timeout.max(seconds(own.min(SERVER_TIMEOUT_MAX_S) + TIMEOUT_MARGIN_S))
            }
            _ => self.read_timeout,
        }
    }

    /// Makes sure there is a usable connection, retrying a new one for up to `window`.
    fn ensure_connected(&mut self, window: Duration) -> Result<(), HostError> {
        if let Some(stream) = &self.stream {
            if is_idle(stream) {
                return Ok(());
            }
            // The engine closed this connection since the last call, or sent something nobody asked
            // for. Nothing of this call has been sent on it, so starting over on a new one is safe.
            self.stream = None;
        }
        let address = SocketAddr::from((Ipv4Addr::LOCALHOST, self.port));
        let started = Instant::now();
        loop {
            match TcpStream::connect_timeout(&address, CONNECT_TIMEOUT) {
                Ok(stream) => {
                    // The engine writes a reply and its newline as two packets; without this the
                    // next small request can sit behind them (wire.md 1.3). A failure only costs speed.
                    let _ = stream.set_nodelay(true);
                    self.stream = Some(stream);
                    self.connected_before = true;
                    return Ok(());
                }
                Err(error) => {
                    let waited = started.elapsed();
                    if waited >= window {
                        return Err(no_server(self.port, &error, window));
                    }
                    thread::sleep(RETRY_EVERY.min(window.saturating_sub(waited)));
                }
            }
        }
    }

    /// One request and its reply. Any failure but an engine error drops the connection.
    fn exchange(&mut self, method: &str, params: Json, limit: Duration, window: Duration) -> Result<Json, HostError> {
        let outcome = self.round_trip(method, params, limit, window);
        if let Err(error) = &outcome {
            if error.kind != HostErrorKind::Engine {
                self.close();
            }
        }
        outcome
    }

    fn round_trip(&mut self, method: &str, params: Json, limit: Duration, window: Duration) -> Result<Json, HostError> {
        self.ensure_connected(window)?;
        let id = self.next_id;
        self.next_id = if id == i64::MAX { 1 } else { id + 1 };
        let line = request_line(id, method, params);
        let Some(stream) = self.stream.as_mut() else {
            return Err(HostError::new(HostErrorKind::Io, format!("{method}: the connection was lost before the request was sent")));
        };
        if let Err(error) = send(stream, &line, limit) {
            return Err(match transport_kind(error.kind()) {
                HostErrorKind::Gone => gone(method, 0),
                HostErrorKind::Timeout => timed_out(method, limit),
                kind => HostError::new(kind, format!("sending {method} failed: {error}")),
            });
        }
        let reply = read_line(stream, limit, method)?;
        interpret(&reply, id)
    }

    /// After `map.load` answered `relaunch: true`: the engine is restarting itself on the same
    /// port. Does what `wpctl` does (wire.md 4.4): pause, reconnect with retry, then
    /// `engine.wait_ready`, so that the caller's next call finds a ready engine.
    fn follow_relaunch(&mut self, own_timeout: Option<Json>) -> Result<(), HostError> {
        self.close();
        thread::sleep(self.relaunch_pause);
        let timeout = own_timeout.unwrap_or(Json::Int(RELAUNCH_READY_S));
        let limit = self.reply_limit(timeout.as_f64());
        let started = Instant::now();
        loop {
            let window = self.relaunch_window.saturating_sub(started.elapsed());
            let params = Json::obj([("timeout_s", timeout.clone())]);
            let error = match self.exchange("engine.wait_ready", params, limit, window) {
                Ok(_) => return Ok(()),
                Err(error) => error,
            };
            match error.kind {
                // The engine's own answer (for example -32002, not ready in time) goes to the caller unchanged.
                HostErrorKind::Engine => return Err(error),
                // The old process was still listening and died on us (wire.md 4.4): try again inside the window.
                HostErrorKind::Gone if started.elapsed() < self.relaunch_window => thread::sleep(RETRY_EVERY),
                HostErrorKind::Gone | HostErrorKind::NoServer => {
                    let message = format!(
                        "map.load restarted the engine, but it did not come back on 127.0.0.1:{} within {} s ({})",
                        self.port,
                        show_seconds(self.relaunch_window),
                        error.message
                    );
                    return Err(HostError::new(HostErrorKind::Gone, message)
                        .with_hint("look at the engine's own output: the new process prints SERVE listening when its port is open"));
                }
                _ => {
                    let message = format!("map.load restarted the engine, then engine.wait_ready failed: {}", error.message);
                    return Err(HostError { message, ..error });
                }
            }
        }
    }
}

impl Host for TcpHost {
    /// Sends `{"jsonrpc":"2.0","id":N,"method":..,"params":{..}}` and one `\n`, reads one reply
    /// line and returns its `result`, or its `error` as `HostErrorKind::Engine`. `Json::Null`
    /// params are sent as `{}`; any other non-object is refused before anything is sent.
    fn call(&mut self, method: &str, params: Json) -> Result<Json, HostError> {
        let params = object_params(params)?;
        let own_timeout = params.get("timeout_s").filter(|value| value.as_f64().is_some()).cloned();
        let limit = self.reply_limit(own_timeout.as_ref().and_then(Json::as_f64));
        let window = if self.connected_before { Duration::ZERO } else { self.wait };
        let result = self.exchange(method, params, limit, window)?;
        if flag(&result, "quitting") {
            // The engine exits five frames from now; anything sent on this connection would get no reply.
            self.close();
        }
        if method == "map.load" && flag(&result, "relaunch") {
            self.follow_relaunch(own_timeout)?;
        }
        Ok(result)
    }

    fn describe(&self) -> String {
        let state = if self.stream.is_some() { "connected" } else { "not connected" };
        format!("engine at 127.0.0.1:{} ({state})", self.port)
    }
}

/// True when a kept connection is still open and has nothing unread waiting on it.
fn is_idle(stream: &TcpStream) -> bool {
    if stream.set_nonblocking(true).is_err() {
        return false;
    }
    let mut probe = [0u8; 1];
    let idle = matches!(stream.peek(&mut probe), Err(ref error) if error.kind() == io::ErrorKind::WouldBlock);
    stream.set_nonblocking(false).is_ok() && idle
}

/// The request line, newline included.
fn request_line(id: i64, method: &str, params: Json) -> String {
    let request = Json::Obj(vec![
        (String::from("jsonrpc"), Json::Str(String::from("2.0"))),
        (String::from("id"), Json::Int(id)),
        (String::from("method"), Json::Str(method.to_string())),
        (String::from("params"), params),
    ]);
    let mut line = request.write();
    line.push('\n');
    line
}

/// Writes the whole request with one call.
fn send(stream: &mut TcpStream, line: &str, limit: Duration) -> io::Result<()> {
    stream.set_write_timeout(Some(limit.max(Duration::from_millis(1))))?;
    stream.write_all(line.as_bytes())?;
    stream.flush()
}

/// Which kind of host error a socket error is.
fn transport_kind(kind: io::ErrorKind) -> HostErrorKind {
    match kind {
        io::ErrorKind::ConnectionReset
        | io::ErrorKind::ConnectionAborted
        | io::ErrorKind::BrokenPipe
        | io::ErrorKind::UnexpectedEof
        | io::ErrorKind::NotConnected => HostErrorKind::Gone,
        io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock => HostErrorKind::Timeout,
        _ => HostErrorKind::Io,
    }
}

fn no_server(port: u16, error: &io::Error, window: Duration) -> HostError {
    let waited = if window.is_zero() { String::new() } else { format!(" after trying for {} s", show_seconds(window)) };
    HostError::new(HostErrorKind::NoServer, format!("no server on 127.0.0.1:{port}{waited}: {error}")).with_hint(format!(
        "start the engine with: worldplanner --serve {port} (it prints SERVE listening 127.0.0.1:{port} once the port is open)"
    ))
}

fn gone(method: &str, partial: usize) -> HostError {
    let partial = if partial == 0 { String::new() } else { format!(" ({partial} bytes of an unfinished line had arrived)") };
    HostError::new(HostErrorKind::Gone, format!("the engine closed the connection before answering {method}{partial}"))
        .with_hint("the engine quit, relaunched or crashed; the next call reconnects")
}

fn timed_out(method: &str, limit: Duration) -> HostError {
    HostError::new(HostErrorKind::Timeout, format!("no answer to {method} within {} s; the call may still be running in the engine", show_seconds(limit)))
        .with_hint("give the host a longer read timeout, or pass a larger timeout_s with the call")
}

fn bad_reply(what: &str, line: &str) -> HostError {
    HostError::new(HostErrorKind::BadReply, format!("{what}: {}", preview(line)))
        .with_hint("the engine answers each request with one JSON-RPC line; is this the engine's agent port?")
}

/// Reads bytes until a `\n` and returns the line without it. The reply can arrive in many pieces.
fn read_line(stream: &mut TcpStream, limit: Duration, method: &str) -> Result<String, HostError> {
    let started = Instant::now();
    let mut line: Vec<u8> = Vec::new();
    let mut chunk = vec![0u8; 64 * 1024];
    loop {
        let left = limit.saturating_sub(started.elapsed());
        if left.is_zero() {
            return Err(timed_out(method, limit));
        }
        if let Err(error) = stream.set_read_timeout(Some(left.max(Duration::from_millis(1)))) {
            return Err(HostError::new(HostErrorKind::Io, format!("cannot set the read timeout: {error}")));
        }
        match stream.read(&mut chunk) {
            Ok(0) => return Err(gone(method, line.len())),
            Ok(count) => {
                let fresh = chunk.get(..count).unwrap_or(&[]);
                let end = fresh.iter().position(|&byte| byte == b'\n');
                line.extend_from_slice(fresh.get(..end.unwrap_or(fresh.len())).unwrap_or(fresh));
                if line.len() > MAX_REPLY_BYTES {
                    let message = format!("the reply to {method} is longer than 8 MB; it was not read to its end");
                    return Err(HostError::new(HostErrorKind::BadReply, message));
                }
                if end.is_some() {
                    break;
                }
            }
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) => {
                return Err(match transport_kind(error.kind()) {
                    HostErrorKind::Timeout => timed_out(method, limit),
                    HostErrorKind::Gone => gone(method, line.len()),
                    kind => HostError::new(kind, format!("reading the answer to {method} failed: {error}")),
                });
            }
        }
    }
    String::from_utf8(line).map_err(|error| bad_reply("the reply is not valid UTF-8", &String::from_utf8_lossy(error.as_bytes())))
}

/// Turns one reply line into the call's outcome. The reply must be an object carrying the request's id.
fn interpret(line: &str, id: i64) -> Result<Json, HostError> {
    let mut reply = match Json::parse(line) {
        Ok(reply) => reply,
        Err(error) => return Err(bad_reply(&format!("the reply is not JSON ({error})"), line)),
    };
    if reply.as_obj().is_none() {
        return Err(bad_reply("the reply is not a JSON object", line));
    }
    if reply.get("id").and_then(Json::as_i64) != Some(id) {
        let got = reply.get("id").map_or_else(|| String::from("no id"), |value| format!("id {value}"));
        return Err(bad_reply(&format!("the reply carries {got} but the request was id {id}"), line));
    }
    if let Some(error) = take_key(&mut reply, "error").filter(|error| !error.is_null()) {
        let code = error.get("code").and_then(Json::as_i64);
        let message = error.get("message").and_then(Json::as_str);
        let (Some(code), Some(message)) = (code, message) else {
            return Err(bad_reply("the reply's error has no integer code and text message", line));
        };
        let hint = error.get("data").and_then(|data| data.get("hint")).and_then(Json::as_str).unwrap_or("");
        return Err(HostError::engine(code, message, hint));
    }
    match take_key(&mut reply, "result") {
        Some(result) => Ok(result),
        None => Err(bad_reply("the reply has neither result nor error", line)),
    }
}

// ---------------------------------------------------------------------------------------------
// The headless engine
// ---------------------------------------------------------------------------------------------

/// The engine's headless one-shot forms: `worldplanner --anim <method> @params.json` and
/// `worldplanner --animator <method> @params.json` (wire.md 7). No window, no server, one
/// process per call. It runs the `rig.*`, `anim.*`, `animator.*` and `gait.*` methods; every
/// other method needs the live engine and is refused as `Unsupported`.
#[derive(Clone, Debug)]
pub struct ProcHost {
    exe: PathBuf,
    asset_root: Option<PathBuf>,
    timeout: Duration,
}

impl ProcHost {
    /// A headless host that runs the engine executable at `exe` (the path of `worldplanner.exe`).
    pub fn new(exe: impl Into<PathBuf>) -> ProcHost {
        ProcHost { exe: exe.into(), asset_root: None, timeout: seconds(DEFAULT_HEADLESS_TIMEOUT_S) }
    }

    /// Sets `BEVY_ASSET_ROOT` for the engine process: the folder relative paths resolve against.
    pub fn with_asset_root(mut self, dir: impl Into<PathBuf>) -> ProcHost {
        self.asset_root = Some(dir.into());
        self
    }

    /// How many seconds one run may take before the process is stopped and the call fails with
    /// `Timeout` (default `DEFAULT_HEADLESS_TIMEOUT_S`).
    pub fn with_timeout(mut self, seconds_to_wait: f64) -> ProcHost {
        self.timeout = seconds(seconds_to_wait).max(Duration::from_millis(1));
        self
    }

    /// Starts the engine with `args`, captures both output streams and waits for it to end.
    fn run(&self, method: &str, args: &[OsString]) -> Result<Finished, HostError> {
        let mut command = Command::new(&self.exe);
        command.args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        if let Some(root) = &self.asset_root {
            command.env("BEVY_ASSET_ROOT", root);
        }
        let mut child = match command.spawn() {
            Ok(child) => child,
            Err(error) => {
                return Err(HostError::new(HostErrorKind::Io, format!("cannot start {}: {error}", self.exe.display()))
                    .with_hint("give the path of worldplanner.exe"));
            }
        };
        // Both streams are drained on their own threads, so a chatty engine can never block on a full pipe.
        let stdout = child.stdout.take().map(Capture::start);
        let stderr = child.stderr.take().map(Capture::start);
        let (Some(Ok(stdout)), Some(Ok(stderr))) = (stdout, stderr) else {
            let _ = child.kill();
            let _ = child.wait();
            return Err(HostError::new(HostErrorKind::Io, format!("{method}: cannot capture the engine's output")));
        };
        let started = Instant::now();
        let mut nap = Duration::from_millis(1);
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) if started.elapsed() < self.timeout => {
                    thread::sleep(nap);
                    nap = (nap * 2).min(Duration::from_millis(20));
                }
                Ok(None) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    // A process the engine started may still hold the pipes open: wait a moment, not for ever.
                    let _ = stdout.finish(KILL_GRACE);
                    let _ = stderr.finish(KILL_GRACE);
                    let message = format!("{method} did not finish within {} s; the engine process was stopped", show_seconds(self.timeout));
                    return Err(HostError::new(HostErrorKind::Timeout, message).with_hint("give the headless host a longer timeout"));
                }
                Err(error) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(HostError::new(HostErrorKind::Io, format!("{method}: waiting for the engine process failed: {error}")));
                }
            }
        };
        Ok(Finished { code: status.code(), stdout: stdout.finish(EXIT_GRACE), stderr: stderr.finish(EXIT_GRACE) })
    }
}

impl Host for ProcHost {
    /// Runs one headless method. The params go through a temporary `@file`, which is deleted
    /// afterwards; the result is the last non-empty line the engine printed on stdout.
    fn call(&mut self, method: &str, params: Json) -> Result<Json, HostError> {
        let params = object_params(params)?;
        headless_form(method)?;
        let file = ParamsFile::create(&params.write())?;
        let args = headless_args(method, file.path())?;
        let finished = self.run(method, &args)?;
        drop(file);
        if finished.stdout.len() >= MAX_CAPTURE_BYTES {
            return Err(HostError::new(HostErrorKind::BadReply, format!("{method}: the engine printed more than 64 MB")));
        }
        let stdout = String::from_utf8_lossy(&finished.stdout);
        headless_reply(&stdout, finished.code).map_err(|mut error| {
            if error.kind != HostErrorKind::Engine {
                let stderr = String::from_utf8_lossy(&finished.stderr);
                if let Some(last) = stderr.lines().map(str::trim).rfind(|line| !line.is_empty()) {
                    error.message.push_str("; the last stderr line: ");
                    error.message.push_str(&preview(last));
                }
            }
            error
        })
    }

    fn describe(&self) -> String {
        format!("headless engine {} (one process per call)", self.exe.display())
    }
}

/// Which headless form runs `method`: `--anim` for `rig.*` and `anim.*`, `--animator` for
/// `animator.*` and for `gait.*` (wire.md 6 and 7.2: the server does not forward `gait.*`, so
/// the command line is the only way to reach those methods).
fn headless_form(method: &str) -> Result<&'static str, HostError> {
    if method.starts_with("rig.") || method.starts_with("anim.") {
        Ok("--anim")
    } else if method.starts_with("animator.") || method.starts_with("gait.") {
        Ok("--animator")
    } else {
        Err(HostError::new(
            HostErrorKind::Unsupported,
            format!("{method}: the headless host runs only the rig.*, anim.*, animator.* and gait.* methods"),
        )
        .with_hint("every other method needs the running engine: start worldplanner --serve <port> and connect to that port"))
    }
}

/// The arguments of one headless run: the form (`--anim` or `--animator`), the method, and
/// `@` followed by the path of the file that holds the params JSON. A method no headless form
/// can run is `Unsupported`.
pub fn headless_args(method: &str, params_file: &Path) -> Result<Vec<OsString>, HostError> {
    let form = headless_form(method)?;
    let mut file = OsString::from("@");
    file.push(params_file.as_os_str());
    Ok(vec![OsString::from(form), OsString::from(method), file])
}

/// Turns what a headless run printed and its exit code into the call's outcome (wire.md 7.1).
/// Only the last non-empty stdout line counts. Exit 0: that line is the bare result. Exit 1
/// (the method failed) and 2 (bad params): the line is `{"error":"<text>"}`, returned as an
/// engine error with that text and no code or hint. Any other exit code, or none (the process
/// was killed), is `Gone`: 101 is a crash.
pub fn headless_reply(stdout: &str, exit_code: Option<i32>) -> Result<Json, HostError> {
    let last = stdout.lines().map(str::trim).rfind(|line| !line.is_empty());
    match exit_code {
        Some(0) => match last {
            Some(line) => Json::parse(line).map_err(|error| {
                HostError::new(
                    HostErrorKind::BadReply,
                    format!("the engine exited with code 0 but its last output line is not JSON ({error}): {}", preview(line)),
                )
            }),
            None => Err(HostError::new(HostErrorKind::BadReply, "the engine exited with code 0 but printed nothing")),
        },
        Some(code @ (1 | 2)) => {
            let message = last
                .and_then(|line| Json::parse(line).ok())
                .and_then(|reply| reply.get("error").and_then(Json::as_str).map(str::to_string));
            match (message, last) {
                (Some(message), _) => Err(HostError { kind: HostErrorKind::Engine, code: None, message, hint: None }),
                (None, Some(line)) => Err(HostError::new(
                    HostErrorKind::BadReply,
                    format!("the engine exited with code {code} but its last output line is not {{\"error\": \"...\"}}: {}", preview(line)),
                )),
                (None, None) => Err(HostError::new(
                    HostErrorKind::BadReply,
                    format!("the engine exited with code {code} and printed nothing (code 2 without output means bad arguments)"),
                )),
            }
        }
        Some(code) => {
            let crash = if code == 101 { " (101 is a crash: the engine panicked)" } else { "" };
            Err(HostError::new(HostErrorKind::Gone, format!("the engine process ended with exit code {code}{crash} and no usable answer")))
        }
        None => Err(HostError::new(HostErrorKind::Gone, "the engine process was killed before it answered")),
    }
}

/// What one headless run left behind.
struct Finished {
    code: Option<i32>,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

/// The params of one headless call in a file of its own; the file is deleted when this is dropped.
struct ParamsFile(PathBuf);

impl ParamsFile {
    /// Writes `text` (UTF-8, no byte order mark) to a new file in the temp folder, named with
    /// this process's id and a counter. An existing file is never reused or overwritten.
    fn create(text: &str) -> Result<ParamsFile, HostError> {
        let dir = std::env::temp_dir();
        let pid = std::process::id();
        for _ in 0..64 {
            let number = PARAMS_FILE_COUNTER.fetch_add(1, Ordering::Relaxed);
            let path = dir.join(format!("ea_goal_{pid}_{number}.json"));
            match std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(mut file) => {
                    let guard = ParamsFile(path);
                    if let Err(error) = file.write_all(text.as_bytes()).and_then(|()| file.flush()) {
                        return Err(HostError::new(HostErrorKind::Io, format!("cannot write the params file {}: {error}", guard.0.display())));
                    }
                    return Ok(guard);
                }
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => {
                    return Err(HostError::new(HostErrorKind::Io, format!("cannot create the params file {}: {error}", path.display())));
                }
            }
        }
        Err(HostError::new(HostErrorKind::Io, format!("cannot find a free params file name in {}", dir.display())))
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for ParamsFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// One output stream of the engine process, drained on its own thread.
struct Capture {
    data: Arc<Mutex<Vec<u8>>>,
    done: mpsc::Receiver<()>,
    reader: thread::JoinHandle<()>,
}

impl Capture {
    /// Starts draining `pipe`. At most `MAX_CAPTURE_BYTES` are kept; the rest is read and dropped.
    fn start<R: Read + Send + 'static>(mut pipe: R) -> io::Result<Capture> {
        let data = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&data);
        let (tell, done) = mpsc::channel();
        let reader = thread::Builder::new().name(String::from("ea_goal output reader")).spawn(move || {
            let mut chunk = [0u8; 8192];
            loop {
                match pipe.read(&mut chunk) {
                    Ok(0) => break,
                    Ok(count) => {
                        let mut held = sink.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
                        let room = MAX_CAPTURE_BYTES.saturating_sub(held.len());
                        held.extend_from_slice(chunk.get(..count.min(room)).unwrap_or(&[]));
                    }
                    Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                    Err(_) => break,
                }
            }
            let _ = tell.send(());
        })?;
        Ok(Capture { data, done, reader })
    }

    /// Waits up to `grace` for the stream to end, then returns what was captured. A stream that
    /// has not ended by then (a process the engine started still holds it) is left to its thread.
    fn finish(self, grace: Duration) -> Vec<u8> {
        match self.done.recv_timeout(grace) {
            Ok(()) | Err(RecvTimeoutError::Disconnected) => {
                let _ = self.reader.join();
            }
            Err(RecvTimeoutError::Timeout) => {}
        }
        let mut held = self.data.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        std::mem::take(&mut *held)
    }
}
