//! The bridge between the Lisp and whatever runs the engine's methods.
//!
//! A `Host` takes a method name and a params object and gives back the engine's result or its
//! error, unchanged. The Lisp never talks to a socket or a process itself: every engine call goes
//! through one of these, so the same program runs against the live engine (`rpc::TcpHost`), the
//! headless one-shot forms (`rpc::ProcHost`), the in-process hook (stage B) or a test double.

use crate::json::Json;

/// Why an engine call failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostErrorKind {
    /// The engine answered with a JSON-RPC error object. `code`, `message` and `hint` are the engine's own.
    Engine,
    /// Nothing is listening on the port (after the whole `--wait` window).
    NoServer,
    /// The connection ended before a full reply line arrived (the engine quit, relaunched or crashed).
    Gone,
    /// No reply line arrived inside the read timeout. The call may still be running in the engine.
    Timeout,
    /// A reply line arrived but it is not a JSON-RPC reply.
    BadReply,
    /// Another socket or process error.
    Io,
    /// This host cannot run this method at all (for example a live-only method on the headless host).
    Unsupported,
}

impl HostErrorKind {
    /// The lower-case word used in error values and messages: `engine`, `no-server`, `gone`, ...
    pub fn word(self) -> &'static str {
        match self {
            HostErrorKind::Engine => "engine",
            HostErrorKind::NoServer => "no-server",
            HostErrorKind::Gone => "gone",
            HostErrorKind::Timeout => "timeout",
            HostErrorKind::BadReply => "bad-reply",
            HostErrorKind::Io => "io",
            HostErrorKind::Unsupported => "unsupported",
        }
    }
}

/// A failed engine call. For `HostErrorKind::Engine` the three text fields are exactly what the
/// engine sent: its `error.code`, `error.message` and `error.data.hint` (an empty hint becomes `None`).
#[derive(Clone, Debug, PartialEq)]
pub struct HostError {
    pub kind: HostErrorKind,
    pub code: Option<i64>,
    pub message: String,
    pub hint: Option<String>,
}

impl HostError {
    pub fn new(kind: HostErrorKind, message: impl Into<String>) -> HostError {
        HostError { kind, code: None, message: message.into(), hint: None }
    }

    /// An error the engine itself reported.
    pub fn engine(code: i64, message: impl Into<String>, hint: impl Into<String>) -> HostError {
        let hint = hint.into();
        HostError {
            kind: HostErrorKind::Engine,
            code: Some(code),
            message: message.into(),
            hint: if hint.is_empty() { None } else { Some(hint) },
        }
    }

    pub fn with_hint(mut self, hint: impl Into<String>) -> HostError {
        let hint = hint.into();
        self.hint = if hint.is_empty() { None } else { Some(hint) };
        self
    }
}

impl std::fmt::Display for HostError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.code {
            Some(code) => write!(f, "{} (code {})", self.message, code)?,
            None => write!(f, "{}", self.message)?,
        }
        if let Some(hint) = &self.hint {
            write!(f, " [hint: {hint}]")?;
        }
        Ok(())
    }
}

impl std::error::Error for HostError {}

/// Something that can run an engine method.
///
/// `params` is always a JSON object. The result is the engine's `result` value on success.
pub trait Host {
    fn call(&mut self, method: &str, params: Json) -> Result<Json, HostError>;

    /// One line saying what this host talks to, for the listener's status line.
    fn describe(&self) -> String {
        String::from("a host")
    }
}

/// The host used when there is no engine at all: every call fails with a clear message.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoHost;

impl Host for NoHost {
    fn call(&mut self, method: &str, _params: Json) -> Result<Json, HostError> {
        Err(HostError::new(
            HostErrorKind::Unsupported,
            format!("{method}: no engine is connected"),
        )
        .with_hint("start the engine with --serve, then run goal with --port <its port>"))
    }

    fn describe(&self) -> String {
        String::from("no engine")
    }
}
