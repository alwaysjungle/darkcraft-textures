//! The wire client against a scripted server on 127.0.0.1:0, and the headless host.
//!
//! Every server here is a thread that owns a listener on a port the system picked and plays one
//! script. Results come back through the join handle or a channel, and every thread is joined.
//! The reply texts are the exact strings of wire.md 9.2 (keys sorted, as the engine writes them).

use std::ffi::OsString;
use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::sync::mpsc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use ea_goal::host::{Host, HostError, HostErrorKind};
use ea_goal::json::Json;
use ea_goal::rpc::{DEFAULT_PORT, ProcHost, TcpHost, headless_args, headless_reply};

/// One accepted connection on the server side.
type Conn = BufReader<TcpStream>;

/// The result of `engine.ping` in wire.md 9.2.
const PONG: &str = "{\"api\":1,\"git\":\"abc\",\"pong\":true,\"version\":\"0.1.0\"}";

/// Binds 127.0.0.1:0 and runs `script` with the listener on a thread. Returns the port and the thread.
fn serve<T, F>(script: F) -> (u16, JoinHandle<T>)
where
    T: Send + 'static,
    F: FnOnce(TcpListener) -> T + Send + 'static,
{
    let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind 127.0.0.1:0");
    let port = listener.local_addr().expect("the listener's address").port();
    (port, thread::spawn(move || script(listener)))
}

/// A port nothing listens on: bound once, read, and released.
fn free_port() -> u16 {
    let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind 127.0.0.1:0");
    listener.local_addr().expect("the listener's address").port()
}

/// Accepts one connection. Gives up after ten seconds, so a client that never connects fails the test instead of hanging it.
fn accept(listener: &TcpListener) -> Conn {
    listener.set_nonblocking(true).expect("a non-blocking listener");
    let started = Instant::now();
    loop {
        match listener.accept() {
            Ok((stream, _)) => {
                stream.set_nonblocking(false).expect("a blocking connection");
                stream.set_read_timeout(Some(Duration::from_secs(10))).expect("a read timeout");
                stream.set_write_timeout(Some(Duration::from_secs(10))).expect("a write timeout");
                return BufReader::new(stream);
            }
            Err(error) if error.kind() == ErrorKind::WouldBlock => {
                assert!(started.elapsed() < Duration::from_secs(10), "no client connected within 10 s");
                thread::sleep(Duration::from_millis(2));
            }
            Err(error) => panic!("accept failed: {error}"),
        }
    }
}

/// Reads one request line, its newline included.
fn read_request(conn: &mut Conn) -> String {
    let mut line = String::new();
    conn.read_line(&mut line).expect("a request line");
    line
}

/// Writes one reply the way the engine does: the text, then the newline as a second write.
fn reply(conn: &mut Conn, text: &str) {
    reply_raw(conn, text.as_bytes());
}

/// The same for bytes that need not be text.
fn reply_raw(conn: &mut Conn, bytes: &[u8]) {
    let stream = conn.get_mut();
    stream.write_all(bytes).expect("write the reply");
    stream.write_all(b"\n").expect("write the newline");
    stream.flush().expect("flush the reply");
}

/// The id of a request line.
fn request_id(line: &str) -> i64 {
    let request = Json::parse(line).expect("the request is JSON");
    request.get("id").and_then(Json::as_i64).expect("the request has an integer id")
}

/// A success reply in the engine's key order.
fn ok_reply(id: i64, result: &str) -> String {
    format!("{{\"id\":{id},\"jsonrpc\":\"2.0\",\"result\":{result}}}")
}

/// A host for the scripted server; five seconds are plenty for any reply a script sends.
fn host(port: u16) -> TcpHost {
    TcpHost::new(port).with_read_timeout(5.0)
}

fn connected(port: u16) -> String {
    format!("engine at 127.0.0.1:{port} (connected)")
}

fn not_connected(port: u16) -> String {
    format!("engine at 127.0.0.1:{port} (not connected)")
}

/// Answers one call with `text`, then a second call on the SAME connection, and returns the first call's error.
fn engine_error_for(text: &'static str) -> HostError {
    let (port, server) = serve(move |listener| {
        let mut conn = accept(&listener);
        read_request(&mut conn);
        reply(&mut conn, text);
        let id = request_id(&read_request(&mut conn));
        reply(&mut conn, &ok_reply(id, "true"));
    });
    let mut host = host(port);
    let error = host.call("foo.bar", Json::Null).expect_err("the engine reported an error");
    assert_eq!(host.describe(), connected(port), "an engine error keeps the connection");
    assert_eq!(host.call("engine.ping", Json::Null).expect("the same connection still works"), Json::Bool(true));
    host.close();
    server.join().expect("the server thread");
    error
}

/// Answers one call with `bad`, then serves a second call on a NEW connection, and returns the first call's error.
fn unusable_reply(bad: &[u8]) -> HostError {
    let bad = bad.to_vec();
    let (port, server) = serve(move |listener| {
        let mut first = accept(&listener);
        read_request(&mut first);
        reply_raw(&mut first, &bad);
        let mut second = accept(&listener);
        let id = request_id(&read_request(&mut second));
        reply(&mut second, &ok_reply(id, "true"));
        id
    });
    let mut host = host(port);
    let error = host.call("engine.ping", Json::Null).expect_err("the reply is unusable");
    assert_eq!(host.describe(), not_connected(port), "an unusable reply drops the connection");
    assert_eq!(host.call("engine.ping", Json::Null).expect("the next call uses a new connection"), Json::Bool(true));
    host.close();
    assert_eq!(server.join().expect("the server thread"), 2);
    error
}

// ---- the request -----------------------------------------------------------------------------

/// A call sends one line: the request object in a fixed key order, one LF, no CR, nothing after it.
#[test]
fn a_call_sends_exactly_one_request_line_ending_in_one_newline() {
    let (port, server) = serve(|listener| {
        let mut conn = accept(&listener);
        let line = read_request(&mut conn);
        reply(&mut conn, &ok_reply(1, PONG));
        let mut rest = Vec::new();
        conn.read_to_end(&mut rest).expect("the client closes");
        (line, rest)
    });
    let mut host = host(port);
    let params = Json::obj([("limit", Json::Int(8192)), ("name", Json::Str(String::from("a\nb \u{e9}")))]);
    host.call("engine.ping", params).expect("the call");
    host.close();
    let (line, rest) = server.join().expect("the server thread");
    assert_eq!(line, "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"engine.ping\",\"params\":{\"limit\":8192,\"name\":\"a\\nb \u{e9}\"}}\n");
    assert_eq!(line.matches('\n').count(), 1);
    assert!(line.ends_with('\n') && !line.contains('\r'));
    assert!(rest.is_empty(), "nothing follows the request line");
    let request = Json::parse(&line).expect("the request is JSON");
    assert_eq!(request.get("jsonrpc").and_then(Json::as_str), Some("2.0"));
    assert_eq!(request.get("id"), Some(&Json::Int(1)));
    assert_eq!(request.get("method").and_then(Json::as_str), Some("engine.ping"));
    assert_eq!(request.get("params").and_then(|params| params.get("limit")), Some(&Json::Int(8192)));
    assert_eq!(request.as_obj().map(<[(String, Json)]>::len), Some(4));
}

/// Ids start at 1 and go up by one per request.
#[test]
fn request_ids_count_up_from_one() {
    let (port, server) = serve(|listener| {
        let mut conn = accept(&listener);
        let mut ids = Vec::new();
        for _ in 0..3 {
            let id = request_id(&read_request(&mut conn));
            reply(&mut conn, &ok_reply(id, "null"));
            ids.push(id);
        }
        ids
    });
    let mut host = host(port);
    for _ in 0..3 {
        assert_eq!(host.call("engine.ping", Json::Null).expect("the call"), Json::Null);
    }
    host.close();
    assert_eq!(server.join().expect("the server thread"), [1, 2, 3]);
}

/// `Json::Null` params go out as an empty object.
#[test]
fn null_params_are_sent_as_an_empty_object() {
    let (port, server) = serve(|listener| {
        let mut conn = accept(&listener);
        let line = read_request(&mut conn);
        reply(&mut conn, &ok_reply(request_id(&line), "true"));
        line
    });
    let mut host = host(port);
    host.call("engine.status", Json::Null).expect("the call");
    host.close();
    let line = server.join().expect("the server thread");
    assert_eq!(line, "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"engine.status\",\"params\":{}}\n");
}

/// Params that are not an object are refused before any connection is made.
#[test]
fn params_that_are_not_an_object_are_refused_without_connecting() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind 127.0.0.1:0");
    listener.set_nonblocking(true).expect("a non-blocking listener");
    let port = listener.local_addr().expect("the listener's address").port();
    let mut host = host(port);
    for bad in [Json::Arr(vec![]), Json::Int(1), Json::Float(1.5), Json::Bool(true), Json::Str(String::from("{}"))] {
        let error = host.call("engine.ping", bad).expect_err("refused");
        assert_eq!(error.kind, HostErrorKind::Unsupported);
        assert!(error.message.contains("params must be a JSON object"), "{error}");
    }
    assert_eq!(host.describe(), not_connected(port));
    match listener.accept() {
        Err(error) if error.kind() == ErrorKind::WouldBlock => {}
        other => panic!("the host connected although nothing may be sent: {other:?}"),
    }
}

// ---- replies ---------------------------------------------------------------------------------

/// The `result` of a success reply comes back unchanged.
#[test]
fn a_result_is_returned_unchanged() {
    let (port, server) = serve(|listener| {
        let mut conn = accept(&listener);
        read_request(&mut conn);
        reply(&mut conn, "{\"id\":1,\"jsonrpc\":\"2.0\",\"result\":{\"api\":1,\"git\":\"abc\",\"pong\":true,\"version\":\"0.1.0\"}}");
    });
    let mut host = host(port);
    assert_eq!(host.describe(), not_connected(port));
    let result = host.call("engine.ping", Json::Null).expect("the call");
    assert_eq!(result.write(), PONG);
    assert_eq!(host.describe(), connected(port));
    assert_eq!(host.port(), port);
    host.close();
    assert_eq!(host.describe(), not_connected(port));
    server.join().expect("the server thread");
}

/// The reply is read by key, so any key order and any spacing work.
#[test]
fn a_reply_is_read_by_key_whatever_the_key_order() {
    let (port, server) = serve(|listener| {
        let mut conn = accept(&listener);
        read_request(&mut conn);
        reply(&mut conn, " {\"result\": {\"pong\": true}, \"jsonrpc\": \"2.0\", \"id\": 1}\r");
        read_request(&mut conn);
        reply(&mut conn, "{\"jsonrpc\":\"2.0\",\"error\":{\"message\":\"no method foo.bar\",\"data\":{\"hint\":\"h\"},\"code\":-32601},\"id\":2}");
        read_request(&mut conn);
        reply(&mut conn, "{\"error\":null,\"result\":[1,2],\"id\":3}");
    });
    let mut host = host(port);
    assert_eq!(host.call("engine.ping", Json::Null).expect("the call").write(), "{\"pong\":true}");
    let error = host.call("foo.bar", Json::Null).expect_err("an engine error");
    assert_eq!(error, HostError::engine(-32601, "no method foo.bar", "h"));
    assert_eq!(host.call("list", Json::Null).expect("a null error is no error").write(), "[1,2]");
    host.close();
    server.join().expect("the server thread");
}

/// An error reply becomes an engine error with the engine's code, message and hint, and the connection stays.
#[test]
fn an_engine_error_carries_its_code_message_and_hint() {
    let error = engine_error_for(
        "{\"error\":{\"code\":-32601,\"data\":{\"hint\":\"docs/AGENT_API.md lists the methods\"},\"message\":\"no method foo.bar\"},\"id\":1,\"jsonrpc\":\"2.0\"}",
    );
    assert_eq!(error.kind, HostErrorKind::Engine);
    assert_eq!(error.code, Some(-32601));
    assert_eq!(error.message, "no method foo.bar");
    assert_eq!(error.hint.as_deref(), Some("docs/AGENT_API.md lists the methods"));
}

/// The engine writes `"hint":""` in a few places: that is no hint.
#[test]
fn an_engine_error_with_an_empty_hint_has_no_hint() {
    let error = engine_error_for("{\"error\":{\"code\":-32004,\"data\":{\"hint\":\"\"},\"message\":\"no player\"},\"id\":1,\"jsonrpc\":\"2.0\"}");
    assert_eq!(error, HostError { kind: HostErrorKind::Engine, code: Some(-32004), message: String::from("no player"), hint: None });
}

/// An error object without `data` is still an engine error, without a hint.
#[test]
fn an_engine_error_without_data_has_no_hint() {
    let error = engine_error_for("{\"error\":{\"code\":-32000,\"message\":\"boom\"},\"id\":1,\"jsonrpc\":\"2.0\"}");
    assert_eq!(error, HostError { kind: HostErrorKind::Engine, code: Some(-32000), message: String::from("boom"), hint: None });
}

/// A reply over the size cap arrives as the engine's -32001 error, word for word (wire.md 2.4).
#[test]
fn the_over_cap_error_is_an_engine_error_with_the_engines_own_text() {
    let error = engine_error_for(
        "{\"error\":{\"code\":-32001,\"data\":{\"hint\":\"pass \\\"limit\\\": <bytes> (up to 65536) or ask for less\"},\"message\":\"reply is 5120 bytes, over the 4096 byte cap\"},\"id\":1,\"jsonrpc\":\"2.0\"}",
    );
    assert_eq!(error.kind, HostErrorKind::Engine);
    assert_eq!(error.code, Some(-32001));
    assert_eq!(error.message, "reply is 5120 bytes, over the 4096 byte cap");
    assert_eq!(error.hint.as_deref(), Some("pass \"limit\": <bytes> (up to 65536) or ask for less"));
    assert_eq!(error.to_string(), "reply is 5120 bytes, over the 4096 byte cap (code -32001) [hint: pass \"limit\": <bytes> (up to 65536) or ask for less]");
}

/// A reply with another id is not the answer to this request.
#[test]
fn a_reply_with_the_wrong_id_is_a_bad_reply() {
    let error = unusable_reply(b"{\"id\":99,\"jsonrpc\":\"2.0\",\"result\":true}");
    assert_eq!(error.kind, HostErrorKind::BadReply);
    assert!(error.message.contains("id 99") && error.message.contains("id 1"), "{error}");
    assert!(error.message.contains("{\"id\":99,\"jsonrpc\":\"2.0\",\"result\":true}"), "the message quotes the line: {error}");
    let error = unusable_reply(b"{\"id\":null,\"jsonrpc\":\"2.0\",\"result\":true}");
    assert_eq!(error.kind, HostErrorKind::BadReply);
    let error = unusable_reply(b"{\"jsonrpc\":\"2.0\",\"result\":true}");
    assert_eq!(error.kind, HostErrorKind::BadReply);
    assert!(error.message.contains("no id"), "{error}");
}

/// A line that is not JSON is a bad reply, and at most 200 characters of it are quoted.
#[test]
fn a_reply_that_is_not_json_is_a_bad_reply() {
    let error = unusable_reply(b"hello there");
    assert_eq!(error.kind, HostErrorKind::BadReply);
    assert!(error.message.contains("hello there"), "{error}");
    assert_eq!(error.code, None);
    let error = unusable_reply("x".repeat(5000).as_bytes());
    assert_eq!(error.kind, HostErrorKind::BadReply);
    assert!(error.message.contains(&"x".repeat(200)) && !error.message.contains(&"x".repeat(201)), "{error}");
    assert_eq!(unusable_reply(b"").kind, HostErrorKind::BadReply);
    assert_eq!(unusable_reply(b"\xff\xfe{}").kind, HostErrorKind::BadReply);
}

/// JSON that is not a JSON-RPC reply is a bad reply too.
#[test]
fn a_reply_that_is_json_but_not_a_json_rpc_reply_is_a_bad_reply() {
    assert_eq!(unusable_reply(b"[1,2]").kind, HostErrorKind::BadReply);
    let error = unusable_reply(b"{\"id\":1,\"jsonrpc\":\"2.0\"}");
    assert_eq!(error.kind, HostErrorKind::BadReply);
    assert!(error.message.contains("neither result nor error"), "{error}");
    assert_eq!(unusable_reply(b"{\"id\":1,\"error\":{\"message\":\"no code\"}}").kind, HostErrorKind::BadReply);
    assert_eq!(unusable_reply(b"{\"id\":1,\"error\":\"just text\"}").kind, HostErrorKind::BadReply);
}

/// A reply of 60000 bytes, far over one read, arrives whole.
#[test]
fn a_60000_byte_reply_arrives_whole() {
    let (port, server) = serve(|listener| {
        let mut conn = accept(&listener);
        let id = request_id(&read_request(&mut conn));
        let line = ok_reply(id, &format!("{{\"blob\":\"{}\"}}", "0123456789".repeat(6000)));
        reply(&mut conn, &line);
        line.len()
    });
    let mut host = host(port);
    let result = host.call("scene.digest", Json::obj([("limit", Json::Int(65536))])).expect("the call");
    let blob = result.get("blob").and_then(Json::as_str).expect("the blob");
    assert_eq!(blob.len(), 60_000);
    assert!(blob == "0123456789".repeat(6000));
    host.close();
    assert!(server.join().expect("the server thread") > 60_000);
}

/// A reply that trickles in, even split inside a character, is put back together.
#[test]
fn a_reply_written_in_small_pieces_with_pauses_is_put_back_together() {
    let (port, server) = serve(|listener| {
        let mut conn = accept(&listener);
        let id = request_id(&read_request(&mut conn));
        let text = ok_reply(id, "{\"text\":\"h\u{e9}llo \u{4e16}\u{754c} \u{1F600}\",\"xs\":[1,2,3]}");
        let stream = conn.get_mut();
        stream.set_nodelay(true).expect("no delay, so every piece is its own packet");
        let mut pieces = 0;
        for piece in text.as_bytes().chunks(5) {
            stream.write_all(piece).expect("write a piece");
            stream.flush().expect("flush a piece");
            thread::sleep(Duration::from_millis(10));
            pieces += 1;
        }
        thread::sleep(Duration::from_millis(40));
        stream.write_all(b"\n").expect("write the newline");
        pieces
    });
    let mut host = host(port);
    let result = host.call("engine.ping", Json::Null).expect("the call");
    assert_eq!(result.get("text").and_then(Json::as_str), Some("h\u{e9}llo \u{4e16}\u{754c} \u{1F600}"));
    assert_eq!(result.get("xs").map(Json::write), Some(String::from("[1,2,3]")));
    host.close();
    assert!(server.join().expect("the server thread") > 10);
}

/// A line that never ends is refused once it passes 8 MB.
#[test]
fn a_reply_line_longer_than_8_mb_is_refused() {
    let (port, server) = serve(|listener| {
        let mut conn = accept(&listener);
        read_request(&mut conn);
        let block = vec![b'x'; 256 * 1024];
        let stream = conn.get_mut();
        for _ in 0..36 {
            if stream.write_all(&block).is_err() {
                break; // the client hung up, as it should
            }
        }
    });
    let mut host = host(port);
    let error = host.call("engine.ping", Json::Null).expect_err("the line is too long");
    assert_eq!(error.kind, HostErrorKind::BadReply);
    assert!(error.message.contains("8 MB"), "{error}");
    assert_eq!(host.describe(), not_connected(port));
    server.join().expect("the server thread");
}

// ---- the connection --------------------------------------------------------------------------

/// The second call reuses the connection the first one opened.
#[test]
fn two_calls_share_one_connection() {
    let (port, server) = serve(|listener| {
        let mut conn = accept(&listener);
        let first = request_id(&read_request(&mut conn));
        reply(&mut conn, &ok_reply(first, "\"one\""));
        let second = request_id(&read_request(&mut conn));
        reply(&mut conn, &ok_reply(second, "\"two\""));
        let mut rest = Vec::new();
        conn.read_to_end(&mut rest).expect("the client closes");
        (first, second)
    });
    let mut host = host(port);
    assert_eq!(host.call("a", Json::Null).expect("the first call").as_str(), Some("one"));
    assert_eq!(host.describe(), connected(port));
    assert_eq!(host.call("b", Json::Null).expect("the second call").as_str(), Some("two"));
    host.close();
    assert_eq!(server.join().expect("the server thread"), (1, 2));
}

/// A hundred calls in a row go over one connection, each answered under its own id.
#[test]
fn a_hundred_calls_in_a_row_use_one_connection() {
    let (port, server) = serve(|listener| {
        let mut conn = accept(&listener);
        let mut ids = Vec::new();
        for _ in 0..100 {
            let id = request_id(&read_request(&mut conn));
            reply(&mut conn, &ok_reply(id, PONG));
            ids.push(id);
        }
        ids
    });
    let mut host = host(port);
    let started = Instant::now();
    for _ in 0..100 {
        assert_eq!(host.call("engine.ping", Json::Null).expect("the call").write(), PONG);
    }
    println!("100 calls on one connection took {:?}", started.elapsed());
    host.close();
    assert_eq!(server.join().expect("the server thread"), (1..=100).collect::<Vec<i64>>());
}

/// The server going away before it answers is `Gone`, with or without half a line sent.
#[test]
fn the_server_closing_mid_call_is_gone() {
    let (port, server) = serve(|listener| {
        let mut first = accept(&listener);
        read_request(&mut first);
        drop(first);
        let mut second = accept(&listener);
        read_request(&mut second);
        second.get_mut().write_all(b"{\"id\":2,\"jsonrpc\":\"2.0\",\"resu").expect("half a reply");
        drop(second);
    });
    let mut host = host(port);
    let error = host.call("engine.ping", Json::Null).expect_err("no reply at all");
    assert_eq!(error.kind, HostErrorKind::Gone);
    assert_eq!(host.describe(), not_connected(port));
    let error = host.call("engine.ping", Json::Null).expect_err("half a reply");
    assert_eq!(error.kind, HostErrorKind::Gone);
    assert!(error.message.contains("unfinished line"), "{error}");
    assert_eq!(host.describe(), not_connected(port));
    server.join().expect("the server thread");
}

/// No listener at all is `NoServer`, with the port and the way to start the engine.
#[test]
fn no_listener_on_the_port_is_no_server_with_a_start_hint() {
    let port = free_port();
    let mut host = TcpHost::new(port);
    let started = Instant::now();
    let error = host.call("engine.ping", Json::Null).expect_err("nothing listens");
    assert!(started.elapsed() < Duration::from_secs(8), "one attempt only");
    assert_eq!(error.kind, HostErrorKind::NoServer);
    assert!(error.message.contains(&format!("127.0.0.1:{port}")), "{error}");
    let hint = error.hint.expect("a hint");
    assert!(hint.contains(&format!("worldplanner --serve {port}")), "{hint}");
    assert_eq!(host.describe(), not_connected(port));
}

/// With a wait window the host keeps trying, and still gives up when the window is over.
#[test]
fn with_wait_gives_up_after_its_window() {
    let port = free_port();
    let mut host = TcpHost::new(port).with_wait(0.6);
    let started = Instant::now();
    let error = host.call("engine.ping", Json::Null).expect_err("nothing listens");
    let waited = started.elapsed();
    assert_eq!(error.kind, HostErrorKind::NoServer);
    assert!(waited >= Duration::from_millis(550) && waited < Duration::from_secs(10), "{waited:?}");
    assert!(error.message.contains("0.6 s"), "{error}");
}

/// A listener that only appears after a short delay is found inside the wait window.
#[test]
fn with_wait_keeps_trying_until_the_listener_appears() {
    let port = free_port();
    let server = thread::spawn(move || {
        thread::sleep(Duration::from_millis(150));
        let listener = TcpListener::bind(("127.0.0.1", port)).expect("bind the released port");
        let mut conn = accept(&listener);
        let id = request_id(&read_request(&mut conn));
        reply(&mut conn, &ok_reply(id, "true"));
        id
    });
    let mut host = TcpHost::new(port).with_wait(10.0).with_read_timeout(5.0);
    assert_eq!(host.call("engine.ping", Json::Null).expect("the call after the wait"), Json::Bool(true));
    host.close();
    assert_eq!(server.join().expect("the server thread"), 1, "the retries are one request");
}

/// A server that says nothing is a `Timeout`; the connection is dropped, so the late answer cannot reach the next call.
#[test]
fn a_silent_server_times_out_and_the_next_call_uses_a_fresh_connection() {
    let (port, server) = serve(|listener| {
        let mut first = accept(&listener);
        let late = request_id(&read_request(&mut first));
        let mut second = accept(&listener);
        let id = request_id(&read_request(&mut second));
        // The late answer goes to the connection the client gave up on.
        let _ = first.get_mut().write_all(format!("{}\n", ok_reply(late, "\"late\"")).as_bytes());
        reply(&mut second, &ok_reply(id, "\"fresh\""));
        (late, id)
    });
    let mut host = TcpHost::new(port).with_read_timeout(0.3);
    let started = Instant::now();
    let error = host.call("slow.job", Json::Null).expect_err("no reply in time");
    let waited = started.elapsed();
    assert_eq!(error.kind, HostErrorKind::Timeout);
    assert!(waited >= Duration::from_millis(250) && waited < Duration::from_secs(5), "{waited:?}");
    assert!(error.message.contains("0.3 s"), "{error}");
    assert_eq!(host.describe(), not_connected(port));
    let mut host = host.with_read_timeout(5.0);
    assert_eq!(host.call("engine.ping", Json::Null).expect("the next call").as_str(), Some("fresh"));
    host.close();
    assert_eq!(server.join().expect("the server thread"), (1, 2));
}

/// A kept connection that the engine closed in the meantime is replaced before the request is sent.
#[test]
fn a_connection_the_server_closed_while_idle_is_replaced_before_the_next_request() {
    let (closed, was_closed) = mpsc::channel();
    let (port, server) = serve(move |listener| {
        let mut first = accept(&listener);
        let a = request_id(&read_request(&mut first));
        reply(&mut first, &ok_reply(a, "1"));
        drop(first);
        closed.send(()).expect("tell the test");
        let mut second = accept(&listener);
        let b = request_id(&read_request(&mut second));
        reply(&mut second, &ok_reply(b, "2"));
        (a, b)
    });
    let mut host = host(port);
    assert_eq!(host.call("engine.ping", Json::Null).expect("the first call"), Json::Int(1));
    was_closed.recv_timeout(Duration::from_secs(10)).expect("the server closed the first connection");
    thread::sleep(Duration::from_millis(100)); // let the close cross the loopback
    assert_eq!(host.call("engine.ping", Json::Null).expect("the second call, on a new connection"), Json::Int(2));
    host.close();
    assert_eq!(server.join().expect("the server thread"), (1, 2));
}

/// `engine.quit` answers `{"quitting":true}`; the host returns it and closes by itself.
#[test]
fn the_quit_reply_is_returned_and_the_connection_is_closed() {
    let (port, server) = serve(|listener| {
        let mut conn = accept(&listener);
        let line = read_request(&mut conn);
        reply(&mut conn, &ok_reply(request_id(&line), "{\"quitting\":true}"));
        let mut rest = Vec::new();
        let closed = conn.read_to_end(&mut rest).is_ok() && rest.is_empty();
        (line, closed)
    });
    let mut host = host(port);
    let result = host.call("engine.quit", Json::Null).expect("the quit call");
    assert_eq!(result.write(), "{\"quitting\":true}");
    assert_eq!(host.describe(), not_connected(port));
    let (line, closed) = server.join().expect("the server thread");
    assert!(line.contains("\"method\":\"engine.quit\""), "{line}");
    assert!(closed, "the host closes the connection without being asked");
}

// ---- map.load relaunch -----------------------------------------------------------------------

/// After `relaunch: true` the host reconnects, waits for the new engine, and returns the first result.
#[test]
fn a_relaunch_reply_makes_the_host_reconnect_and_wait_until_the_engine_is_ready() {
    const LOADED: &str = "{\"map\":\"maps/arena\",\"port\":47800,\"relaunch\":true}";
    let (port, server) = serve(|listener| {
        let mut old = accept(&listener);
        let load = read_request(&mut old);
        reply(&mut old, &ok_reply(request_id(&load), LOADED));
        drop(old); // the old engine process goes away
        let mut new = accept(&listener); // the relaunched engine, on the same port
        let ready = read_request(&mut new);
        reply(&mut new, &ok_reply(request_id(&ready), "{\"ready\":true}"));
        let ping = read_request(&mut new); // the caller's next call arrives on that same connection
        reply(&mut new, &ok_reply(request_id(&ping), PONG));
        (load, ready, ping)
    });
    let mut host = host(port).with_relaunch_timing(0.05, 5.0);
    let params = Json::obj([("name", Json::Str(String::from("arena"))), ("timeout_s", Json::Int(45))]);
    let result = host.call("map.load", params).expect("map.load");
    assert_eq!(result.write(), LOADED, "the caller gets the map.load result, not the wait_ready one");
    assert_eq!(host.describe(), connected(port));
    assert_eq!(host.call("engine.ping", Json::Null).expect("the next call").write(), PONG);
    host.close();
    let (load, ready, ping) = server.join().expect("the server thread");
    assert_eq!(request_id(&load), 1);
    assert_eq!(ready, "{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"engine.wait_ready\",\"params\":{\"timeout_s\":45}}\n");
    assert_eq!(request_id(&ping), 3);
}

/// Without a `timeout_s` of its own, the wait after a relaunch asks for 300 seconds, as wpctl does.
#[test]
fn a_relaunch_without_a_timeout_param_waits_with_300_seconds() {
    let (port, server) = serve(|listener| {
        let mut old = accept(&listener);
        let load = read_request(&mut old);
        reply(&mut old, &ok_reply(request_id(&load), "{\"relaunch\":true}"));
        drop(old);
        let mut new = accept(&listener);
        let ready = read_request(&mut new);
        reply(&mut new, &ok_reply(request_id(&ready), "{\"ready\":true}"));
        ready
    });
    let mut host = host(port).with_relaunch_timing(0.05, 5.0);
    host.call("map.load", Json::obj([("name", Json::Str(String::from("arena")))])).expect("map.load");
    host.close();
    let ready = server.join().expect("the server thread");
    assert_eq!(ready, "{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"engine.wait_ready\",\"params\":{\"timeout_s\":300}}\n");
}

/// When the new engine reports that it is not ready, that engine error reaches the caller unchanged.
#[test]
fn an_engine_error_from_the_wait_after_a_relaunch_reaches_the_caller() {
    let (port, server) = serve(|listener| {
        let mut old = accept(&listener);
        let load = read_request(&mut old);
        reply(&mut old, &ok_reply(request_id(&load), "{\"relaunch\":true}"));
        drop(old);
        let mut new = accept(&listener);
        read_request(&mut new);
        reply(
            &mut new,
            "{\"error\":{\"code\":-32002,\"data\":{\"hint\":\"call again with a larger timeout_s; engine.status shows each subsystem\"},\"message\":\"not ready after 300 s (waiting on the start barrier)\"},\"id\":2,\"jsonrpc\":\"2.0\"}",
        );
    });
    let mut host = host(port).with_relaunch_timing(0.05, 5.0);
    let error = host.call("map.load", Json::Null).expect_err("the new engine is not ready");
    assert_eq!(error.kind, HostErrorKind::Engine);
    assert_eq!(error.code, Some(-32002));
    assert_eq!(error.message, "not ready after 300 s (waiting on the start barrier)");
    host.close();
    server.join().expect("the server thread");
}

/// When the engine never comes back after a relaunch, the call is `Gone` and says so.
#[test]
fn a_relaunch_that_never_comes_back_is_gone() {
    let (port, server) = serve(|listener| {
        let mut old = accept(&listener);
        let load = read_request(&mut old);
        reply(&mut old, &ok_reply(request_id(&load), "{\"relaunch\":true}"));
        // The listener is dropped here: nothing ever listens on the port again.
    });
    let mut host = host(port).with_relaunch_timing(0.05, 0.3);
    let error = host.call("map.load", Json::Null).expect_err("the engine does not come back");
    assert_eq!(error.kind, HostErrorKind::Gone);
    assert!(error.message.contains("map.load") && error.message.contains(&format!("127.0.0.1:{port}")), "{error}");
    assert_eq!(host.describe(), not_connected(port));
    server.join().expect("the server thread");
}

/// A `relaunch` key in the result of another method is only data.
#[test]
fn a_relaunch_flag_from_another_method_is_left_alone() {
    let (port, server) = serve(|listener| {
        let mut conn = accept(&listener);
        let first = request_id(&read_request(&mut conn));
        reply(&mut conn, &ok_reply(first, "{\"relaunch\":true}"));
        let second = request_id(&read_request(&mut conn));
        reply(&mut conn, &ok_reply(second, "true"));
        (first, second)
    });
    let mut host = host(port);
    assert_eq!(host.call("anim.clip.load", Json::Null).expect("the call").write(), "{\"relaunch\":true}");
    assert_eq!(host.call("engine.ping", Json::Null).expect("the same connection"), Json::Bool(true));
    host.close();
    assert_eq!(server.join().expect("the server thread"), (1, 2));
}

/// The default port is the engine's, and a new host has not connected to anything.
#[test]
fn a_new_host_names_its_port_and_is_not_connected() {
    assert_eq!(DEFAULT_PORT, 47800);
    let host = TcpHost::new(DEFAULT_PORT).with_wait(1.0).with_read_timeout(2.0);
    assert_eq!(host.port(), 47800);
    assert_eq!(host.describe(), "engine at 127.0.0.1:47800 (not connected)");
}

// ---- the headless host: pure pieces ------------------------------------------------------------

fn args(form: &str, method: &str) -> Vec<OsString> {
    vec![OsString::from(form), OsString::from(method), OsString::from("@C:/tmp/p.json")]
}

/// `rig.*` and `anim.*` run through `--anim`, with the params as `@file`.
#[test]
fn headless_args_use_the_anim_form_for_rig_and_anim_methods() {
    let file = Path::new("C:/tmp/p.json");
    assert_eq!(headless_args("rig.describe", file).expect("rig"), args("--anim", "rig.describe"));
    assert_eq!(headless_args("anim.clip.save", file).expect("anim"), args("--anim", "anim.clip.save"));
}

/// `animator.*` runs through `--animator`; so does `gait.*`, which the server does not forward (wire.md 7.2).
#[test]
fn headless_args_use_the_animator_form_for_animator_and_gait_methods() {
    let file = Path::new("C:/tmp/p.json");
    assert_eq!(headless_args("animator.solve", file).expect("animator"), args("--animator", "animator.solve"));
    assert_eq!(headless_args("animator.selftest", file).expect("selftest"), args("--animator", "animator.selftest"));
    assert_eq!(headless_args("gait.fit", file).expect("gait"), args("--animator", "gait.fit"));
}

/// A method that needs the running engine is refused, and the message names the families that work.
#[test]
fn headless_args_refuse_live_only_methods_and_name_the_families_that_work() {
    for method in ["engine.ping", "map.load", "scene.digest", "animation.x", "rigs.list", "anim", "selftest", ""] {
        let error = headless_args(method, Path::new("p.json")).expect_err(method);
        assert_eq!(error.kind, HostErrorKind::Unsupported, "{method}");
        for family in ["rig.*", "anim.*", "animator.*"] {
            assert!(error.message.contains(family), "{error}");
        }
        assert!(error.hint.is_some_and(|hint| hint.contains("--serve")));
    }
}

/// On exit code 0 the last non-empty stdout line is the result, whatever came before it.
#[test]
fn headless_reply_returns_the_last_non_empty_line_on_exit_0() {
    let out = "loading the rig\r\n{\"decoy\":1}\r\n{\"rig\":\"mannequin\",\"bones\":52}\r\n\r\n  \r\n";
    assert_eq!(headless_reply(out, Some(0)).expect("a result").write(), "{\"rig\":\"mannequin\",\"bones\":52}");
    assert_eq!(headless_reply("{\"ok\":true}", Some(0)).expect("no newline at the end").write(), "{\"ok\":true}");
    let fit = headless_reply("{\"error\":0.25,\"iterations\":12}\n", Some(0)).expect("exit 0 decides: this is a result");
    assert_eq!(fit.get("error"), Some(&Json::Float(0.25)));
}

/// Exit codes 1 and 2 carry `{"error":"text"}`: an engine error with that text and no code or hint.
#[test]
fn headless_reply_turns_exit_1_and_2_into_an_engine_error_without_code_or_hint() {
    let failed = headless_reply("note\n{\"error\":\"no rig named x\"}\n", Some(1)).expect_err("exit 1");
    assert_eq!(failed, HostError { kind: HostErrorKind::Engine, code: None, message: String::from("no rig named x"), hint: None });
    let bad_params = headless_reply("{\"error\":\"params: expected value at line 1 column 1\"}\r\n", Some(2)).expect_err("exit 2");
    assert_eq!(bad_params.kind, HostErrorKind::Engine);
    assert_eq!((bad_params.code, bad_params.hint.clone()), (None, None));
    assert_eq!(bad_params.message, "params: expected value at line 1 column 1");
}

/// Output that does not fit the exit code is a bad reply that quotes what was printed.
#[test]
fn headless_reply_without_a_usable_line_is_a_bad_reply() {
    assert_eq!(headless_reply("", Some(0)).expect_err("nothing printed").kind, HostErrorKind::BadReply);
    let error = headless_reply("all done\n", Some(0)).expect_err("not JSON");
    assert_eq!(error.kind, HostErrorKind::BadReply);
    assert!(error.message.contains("all done"), "{error}");
    assert_eq!(headless_reply(" \r\n", Some(1)).expect_err("nothing printed").kind, HostErrorKind::BadReply);
    let error = headless_reply("", Some(2)).expect_err("the usage case");
    assert_eq!(error.kind, HostErrorKind::BadReply);
    assert!(error.message.contains("bad arguments"), "{error}");
    assert_eq!(headless_reply("{\"result\":1}\n", Some(1)).expect_err("no error key").kind, HostErrorKind::BadReply);
    assert_eq!(headless_reply("{\"error\":5}\n", Some(1)).expect_err("the error is not text").kind, HostErrorKind::BadReply);
}

/// Any other exit code, a crash (101) or a kill, is `Gone`, even when something was printed.
#[test]
fn headless_reply_treats_a_crash_or_a_kill_as_gone() {
    let crash = headless_reply("{\"ok\":true}\n", Some(101)).expect_err("a panic");
    assert_eq!(crash.kind, HostErrorKind::Gone);
    assert!(crash.message.contains("101") && crash.message.contains("crash"), "{crash}");
    assert_eq!(headless_reply("", Some(3)).expect_err("an unknown code").kind, HostErrorKind::Gone);
    assert_eq!(headless_reply("", None).expect_err("killed").kind, HostErrorKind::Gone);
}

// ---- the headless host: running a process ------------------------------------------------------

/// What the headless host refuses, it refuses before any process is started.
#[test]
fn the_headless_host_refuses_bad_calls_before_starting_anything() {
    let missing = std::env::temp_dir().join("ea_goal_wire_test_no_such_engine.exe");
    let mut host = ProcHost::new(&missing).with_timeout(5.0);
    assert!(host.describe().contains("ea_goal_wire_test_no_such_engine.exe"));
    let error = host.call("engine.ping", Json::Null).expect_err("a live-only method");
    assert_eq!(error.kind, HostErrorKind::Unsupported);
    let error = host.call("rig.describe", Json::Arr(vec![])).expect_err("params that are not an object");
    assert_eq!(error.kind, HostErrorKind::Unsupported);
    assert!(error.message.contains("params must be a JSON object"), "{error}");
    let error = host.call("rig.describe", Json::Null).expect_err("no such executable");
    assert_eq!(error.kind, HostErrorKind::Io);
    assert!(error.message.contains("cannot start"), "{error}");
}

/// A fresh folder holding one `engine.cmd` made of `lines`.
#[cfg(windows)]
fn script(name: &str, lines: &[&str]) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("ea_goal_wire_test_{}_{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create the script folder");
    std::fs::write(dir.join("engine.cmd"), format!("{}\r\n", lines.join("\r\n"))).expect("write the script");
    dir
}

/// The params travel as an `@file` that is deleted afterwards, and the LAST stdout line is the result.
#[cfg(windows)]
#[test]
fn the_headless_host_runs_a_script_and_parses_its_last_line() {
    let dir = script(
        "echo",
        &[
            "@echo off",
            ">\"%~dp0args.txt\" echo %1 %2 %~3",
            ">\"%~dp0root.txt\" echo %BEVY_ASSET_ROOT%",
            "echo warming up",
            "echo {\"decoy\":true}",
            "set \"file=%~3\"",
            "type \"%file:~1%\"",
            "echo.",
        ],
    );
    let mut host = ProcHost::new(dir.join("engine.cmd")).with_asset_root(&dir).with_timeout(30.0);
    let params = Json::obj([("rig", Json::Str(String::from("mannequin"))), ("n", Json::Int(3)), ("note", Json::Str(String::from("a b")))]);
    let result = host.call("rig.describe", params.clone()).expect("the script runs");
    assert_eq!(result.first_difference(&params, false), None, "the last line is the params file the script echoed");
    let passed = std::fs::read_to_string(dir.join("args.txt")).expect("the arguments the script saw");
    let passed = passed.trim();
    let file = passed.strip_prefix("--anim rig.describe @").unwrap_or_else(|| panic!("unexpected arguments: {passed}"));
    let file = Path::new(file);
    assert_eq!(file.parent(), Some(std::env::temp_dir().as_path()), "{passed}");
    let name = file.file_name().and_then(|name| name.to_str()).expect("a file name");
    assert!(name.starts_with(&format!("ea_goal_{}_", std::process::id())) && name.ends_with(".json"), "{name}");
    assert!(!file.exists(), "the params file is deleted after the call");
    let root = std::fs::read_to_string(dir.join("root.txt")).expect("the asset root the script saw");
    assert_eq!(Path::new(root.trim()), dir.as_path());
    let _ = std::fs::remove_dir_all(&dir);
}

/// An `{"error": ...}` line with exit code 1 comes back as the engine's error.
#[cfg(windows)]
#[test]
fn the_headless_host_reports_a_failed_method_as_an_engine_error() {
    let dir = script("fail", &["@echo off", "echo animator: animator.solve solve 12 ms 1>&2", "echo {\"error\":\"no move named x\"}", "exit /b 1"]);
    let mut host = ProcHost::new(dir.join("engine.cmd")).with_timeout(30.0);
    let error = host.call("animator.solve", Json::Null).expect_err("the method failed");
    assert_eq!(error, HostError { kind: HostErrorKind::Engine, code: None, message: String::from("no move named x"), hint: None });
    let _ = std::fs::remove_dir_all(&dir);
}

/// A process that never ends is stopped when the timeout fires.
#[cfg(windows)]
#[test]
fn the_headless_host_stops_a_script_that_never_ends() {
    let dir = script("spin", &["@echo off", "echo started", ":spin", "goto spin"]);
    let mut host = ProcHost::new(dir.join("engine.cmd")).with_timeout(0.5);
    let started = Instant::now();
    let error = host.call("anim.clip.save", Json::Null).expect_err("the script never ends");
    let waited = started.elapsed();
    assert_eq!(error.kind, HostErrorKind::Timeout);
    assert!(waited >= Duration::from_millis(450) && waited < Duration::from_secs(8), "{waited:?}");
    assert!(error.message.contains("0.5 s"), "{error}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A process the engine started that outlives it and holds the output pipes does not hold the call.
#[cfg(windows)]
#[test]
fn the_headless_host_does_not_wait_for_a_grandchild_that_holds_the_pipes() {
    let dir = script("grandchild", &["@echo off", "ping -n 4 127.0.0.1 >nul"]);
    let mut host = ProcHost::new(dir.join("engine.cmd")).with_timeout(0.3);
    let started = Instant::now();
    let error = host.call("rig.describe", Json::Null).expect_err("the script outlives the timeout");
    let waited = started.elapsed();
    assert_eq!(error.kind, HostErrorKind::Timeout);
    assert!(waited < Duration::from_millis(2000), "the call returned only after the grandchild ended: {waited:?}");
    let _ = std::fs::remove_dir_all(&dir);
}
