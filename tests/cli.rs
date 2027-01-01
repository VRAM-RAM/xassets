//! End-to-end CLI tests against a local mock Forgejo repository.

use std::{
    collections::BTreeMap,
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    path::PathBuf,
    process::{Child, Command, Output, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

const TOKEN: &str = "secret-token";

fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn decode_base64(input: &str) -> Vec<u8> {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut buffer = Vec::new();
    let mut accumulator: u32 = 0;
    let mut bits = 0u8;
    for byte in input.bytes() {
        if byte == b'=' {
            break;
        }
        let Some(value) = TABLE.iter().position(|candidate| *candidate == byte) else {
            continue;
        };
        accumulator = (accumulator << 6) | value as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            buffer.push(((accumulator >> bits) & 0xff) as u8);
        }
    }
    buffer
}

struct MockServer {
    port: u16,
    state: Arc<Mutex<MockState>>,
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

#[derive(Default)]
struct MockState {
    files: BTreeMap<String, Vec<u8>>,
    authenticated_requests: usize,
    rejected_requests: usize,
}

impl MockServer {
    fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind mock server");
        listener
            .set_nonblocking(true)
            .expect("nonblocking listener");
        let port = listener.local_addr().unwrap().port();
        let state = Arc::new(Mutex::new(MockState::default()));
        let stop = Arc::new(AtomicBool::new(false));
        let thread_state = Arc::clone(&state);
        let thread_stop = Arc::clone(&stop);
        let handle = thread::spawn(move || {
            while !thread_stop.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((stream, _)) => serve(stream, port, &thread_state),
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(5));
                    }
                    Err(_) => break,
                }
            }
        });
        Self {
            port,
            state,
            stop,
            handle: Some(handle),
        }
    }

    fn base(&self) -> String {
        format!("http://127.0.0.1:{}/vram/da_assets", self.port)
    }

    fn insert(&self, path: &str, bytes: &[u8]) {
        self.state
            .lock()
            .unwrap()
            .files
            .insert(path.to_string(), bytes.to_vec());
    }

    fn bytes(&self, path: &str) -> Option<Vec<u8>> {
        self.state.lock().unwrap().files.get(path).cloned()
    }

    fn state(&self) -> std::sync::MutexGuard<'_, MockState> {
        self.state.lock().unwrap()
    }
}

impl Drop for MockServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

struct HttpRequest {
    method: String,
    target: String,
    headers: BTreeMap<String, String>,
    body: Vec<u8>,
}

fn read_request(stream: &mut TcpStream) -> Option<HttpRequest> {
    stream.set_read_timeout(Some(Duration::from_secs(5))).ok()?;
    let mut buffer = Vec::new();
    let mut temp = [0u8; 4096];
    let header_end = loop {
        let read = stream.read(&mut temp).ok()?;
        if read == 0 {
            return None;
        }
        buffer.extend_from_slice(&temp[..read]);
        if let Some(position) = buffer.windows(4).position(|window| window == b"\r\n\r\n") {
            break position;
        }
    };
    let header_text = String::from_utf8_lossy(&buffer[..header_end]).to_string();
    let mut lines = header_text.split("\r\n");
    let request_line = lines.next()?;
    let mut parts = request_line.split_whitespace();
    let method = parts.next()?.to_string();
    let target = parts.next()?.split('?').next()?.to_string();
    let mut headers = BTreeMap::new();
    for line in lines {
        if let Some((key, value)) = line.split_once(':') {
            headers.insert(key.trim().to_ascii_lowercase(), value.trim().to_string());
        }
    }
    let content_length = headers
        .get("content-length")
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(0);
    let body_start = header_end + 4;
    let mut body = buffer[body_start..].to_vec();
    while body.len() < content_length {
        let read = stream.read(&mut temp).ok()?;
        if read == 0 {
            break;
        }
        body.extend_from_slice(&temp[..read]);
    }
    body.truncate(content_length);
    Some(HttpRequest {
        method,
        target,
        headers,
        body,
    })
}

fn respond(stream: &mut TcpStream, status: u16, reason: &str, content_type: &str, body: &[u8]) {
    let header = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(header.as_bytes());
    let _ = stream.write_all(body);
    let _ = stream.flush();
}

fn serve(mut stream: TcpStream, port: u16, state: &Arc<Mutex<MockState>>) {
    let Some(request) = read_request(&mut stream) else {
        return;
    };
    let HttpRequest {
        method,
        target,
        headers,
        body,
    } = request;
    let authorized = headers
        .get("authorization")
        .is_some_and(|value| value == &format!("token {TOKEN}"));
    if !authorized {
        state.lock().unwrap().rejected_requests += 1;
        respond(
            &mut stream,
            401,
            "Unauthorized",
            "text/plain",
            b"missing token",
        );
        return;
    }
    state.lock().unwrap().authenticated_requests += 1;

    if target == "/vram/da_assets/raw/config.json" {
        let config = json!({
            "version": 1,
            "dl": format!("http://127.0.0.1:{port}/download/{{type}}/{{name}}")
        });
        respond(
            &mut stream,
            200,
            "OK",
            "application/json",
            config.to_string().as_bytes(),
        );
        return;
    }
    if let Some(path) = target.strip_prefix("/download/") {
        let bytes = state.lock().unwrap().files.get(path).cloned();
        match bytes {
            Some(bytes) => respond(&mut stream, 200, "OK", "application/octet-stream", &bytes),
            None => respond(
                &mut stream,
                404,
                "Not Found",
                "text/plain",
                b"missing asset",
            ),
        }
        return;
    }
    if let Some(path) = target.strip_prefix("/api/v1/repos/vram/da_assets/contents/") {
        match method.as_str() {
            "GET" => {
                let file = state.lock().unwrap().files.get(path).cloned();
                if let Some(bytes) = file {
                    let name = path.rsplit('/').next().unwrap_or(path);
                    let object = json!({
                        "type": "file",
                        "name": name,
                        "path": path,
                        "sha": sha256_hex(&bytes),
                    });
                    respond(
                        &mut stream,
                        200,
                        "OK",
                        "application/json",
                        object.to_string().as_bytes(),
                    );
                    return;
                }
                let prefix = format!("{path}/");
                let entries: Vec<Value> = state
                    .lock()
                    .unwrap()
                    .files
                    .keys()
                    .filter_map(|key| key.strip_prefix(&prefix))
                    .filter(|rest| !rest.contains('/'))
                    .map(|name| {
                        json!({"type": "file", "name": name, "path": format!("{prefix}{name}")})
                    })
                    .collect();
                if entries.is_empty() {
                    respond(
                        &mut stream,
                        404,
                        "Not Found",
                        "text/plain",
                        b"missing directory",
                    );
                } else {
                    respond(
                        &mut stream,
                        200,
                        "OK",
                        "application/json",
                        json!(entries).to_string().as_bytes(),
                    );
                }
            }
            "POST" | "PUT" => {
                let payload: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
                let Some(content) = payload.get("content").and_then(Value::as_str) else {
                    respond(
                        &mut stream,
                        422,
                        "Unprocessable Entity",
                        "text/plain",
                        b"missing content",
                    );
                    return;
                };
                let bytes = decode_base64(content);
                let mut guard = state.lock().unwrap();
                if method == "POST" {
                    if guard.files.contains_key(path) {
                        respond(&mut stream, 409, "Conflict", "text/plain", b"file exists");
                    } else {
                        guard.files.insert(path.to_string(), bytes);
                        respond(&mut stream, 201, "Created", "application/json", b"{}");
                    }
                } else {
                    let expected = payload.get("sha").and_then(Value::as_str);
                    let current = guard.files.get(path).map(|existing| sha256_hex(existing));
                    if expected != current.as_deref() {
                        respond(
                            &mut stream,
                            422,
                            "Unprocessable Entity",
                            "text/plain",
                            b"sha mismatch",
                        );
                    } else {
                        guard.files.insert(path.to_string(), bytes);
                        respond(&mut stream, 200, "OK", "application/json", b"{}");
                    }
                }
            }
            _ => respond(
                &mut stream,
                405,
                "Method Not Allowed",
                "text/plain",
                b"unsupported",
            ),
        }
        return;
    }
    respond(
        &mut stream,
        404,
        "Not Found",
        "text/plain",
        b"unknown route",
    );
}

struct TestRepo {
    root: PathBuf,
    xdg: PathBuf,
}

impl TestRepo {
    fn new() -> Self {
        static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!("xassets-cli-{}-{id}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let xdg = root.join("xdg");
        std::fs::create_dir_all(root.join(".git")).expect("git marker");
        std::fs::create_dir_all(&xdg).expect("xdg");
        Self { root, xdg }
    }

    fn run(&self, server: &MockServer, args: &[&str], stdin: Option<&str>) -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_xassets"));
        command
            .args(args)
            .current_dir(&self.root)
            .env("XDG_DATA_HOME", &self.xdg)
            .env("XASSETS_RAW_SOURCE_REPO", server.base())
            .env("TOKEN", TOKEN)
            .env_remove("NO_COLOR")
            .env("FORCE_COLOR", "1")
            .stdin(if stdin.is_some() {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if let Some(stdin) = stdin {
            let mut child: Child = command.spawn().expect("spawn xassets");
            child
                .stdin
                .take()
                .expect("stdin")
                .write_all(stdin.as_bytes())
                .expect("write stdin");
            child.wait_with_output().expect("wait xassets")
        } else {
            command.output().expect("run xassets")
        }
    }

    fn path(&self, relative: &str) -> PathBuf {
        self.root.join(relative)
    }
}

impl Drop for TestRepo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn succeed(output: Output) -> String {
    assert!(
        output.status.success(),
        "command failed ({:?})\nstdout:\n{}\nstderr:\n{}",
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

fn assert_failed(output: Output, needle: &str) -> String {
    assert!(!output.status.success(), "command unexpectedly succeeded");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        text.contains(needle),
        "expected `{needle}` in output:\n{text}"
    );
    text
}

#[test]
fn readme_is_created_and_updated_through_the_contents_api() {
    let server = MockServer::start();
    server.insert("models/tank.glb", b"remote-v1");
    let repo = TestRepo::new();

    succeed(repo.run(&server, &["readme", "-n", "Dune : Ascendancy"], None));
    let first = String::from_utf8(server.bytes("README.md").expect("README created")).unwrap();
    assert!(first.contains("**Dune : Ascendancy**"));
    assert!(first.contains("`models`"));
    assert!(first.contains("tank.glb"));

    server.insert("icons/flag.svg", b"icon-local");
    succeed(repo.run(&server, &["readme", "-n", "Dune : Ascendancy"], None));
    let second = String::from_utf8(server.bytes("README.md").expect("README updated")).unwrap();
    assert!(second.contains("tank.glb"));
    assert!(second.contains("flag.svg"));
    assert!(second.contains("2 assets"));
}

#[test]
fn full_asset_lifecycle_uses_forgejo_auth_and_checksum_indexes() {
    let server = MockServer::start();
    server.insert("models/tank.glb", b"remote-v1");
    let repo = TestRepo::new();

    succeed(repo.run(&server, &["init"], None));
    assert!(repo.path("indexes").is_dir());
    assert!(repo.xdg.join("xassets/tmp").is_dir());

    let fetched = succeed(repo.run(&server, &["fetch"], None));
    assert!(fetched.contains("\u{1b}["), "fetch table should be colored");
    assert!(fetched.contains("tank.glb"));
    assert!(fetched.contains("models"));
    assert!(fetched.contains("no"));

    let added = succeed(repo.run(&server, &["add", "tank.glb", "--type", "models"], None));
    assert!(added.contains("Added tank.glb"));
    assert!(repo.path("models/tank.glb").is_file());
    let cks_path = repo.path("indexes/models/ta/nk/tank.glb.cks");
    assert_eq!(
        std::fs::read_to_string(&cks_path).unwrap(),
        sha256_hex(b"remote-v1")
    );

    let listed = succeed(repo.run(&server, &["list"], None));
    assert!(listed.contains("\u{1b}["), "list table should be colored");
    assert!(listed.contains("tank.glb"));
    assert!(listed.contains("yes"));
    assert!(listed.contains(&sha256_hex(b"remote-v1")[..12]));

    // Local modification is rejected by push unless --force is used.
    std::fs::write(repo.path("models/tank.glb"), b"local-v2").unwrap();
    assert_failed(
        repo.run(&server, &["push", "tank.glb", "--type", "models"], None),
        "Checksum mismatch",
    );
    assert_eq!(server.bytes("models/tank.glb"), Some(b"remote-v1".to_vec()));

    succeed(repo.run(
        &server,
        &["push", "tank.glb", "--type", "models", "--force"],
        None,
    ));
    assert_eq!(server.bytes("models/tank.glb"), Some(b"local-v2".to_vec()));
    assert_eq!(
        std::fs::read_to_string(&cks_path).unwrap(),
        sha256_hex(b"local-v2")
    );

    // push --all pushes local files and creates missing indexes.
    std::fs::create_dir_all(repo.path("icons")).unwrap();
    std::fs::write(repo.path("icons/flag.svg"), b"icon-local").unwrap();
    succeed(repo.run(&server, &["push", "--all"], None));
    assert_eq!(server.bytes("icons/flag.svg"), Some(b"icon-local".to_vec()));
    assert_eq!(
        std::fs::read_to_string(repo.path("indexes/icons/fl/ag/flag.svg.cks")).unwrap(),
        sha256_hex(b"icon-local")
    );

    let fetched = succeed(repo.run(&server, &["fetch"], None));
    assert!(fetched.contains("flag.svg"));

    // remove keeps the checksum; pull restores a missing file.
    succeed(repo.run(&server, &["remove", "tank.glb", "--type", "models"], None));
    assert!(!repo.path("models/tank.glb").exists());
    assert!(cks_path.exists());
    succeed(repo.run(&server, &["pull"], None));
    assert_eq!(
        std::fs::read(repo.path("models/tank.glb")).unwrap(),
        b"local-v2"
    );

    // restore overwrites a corrupted local file with the verified remote copy.
    std::fs::write(repo.path("models/tank.glb"), b"corrupted").unwrap();
    succeed(repo.run(&server, &["restore"], None));
    assert_eq!(
        std::fs::read(repo.path("models/tank.glb")).unwrap(),
        b"local-v2"
    );

    // Changing the remote without updating the index requires --force.
    server.insert("models/tank.glb", b"remote-v3");
    std::fs::remove_file(repo.path("models/tank.glb")).unwrap();
    assert_failed(repo.run(&server, &["pull"], None), "Checksum mismatch");
    assert!(!repo.path("models/tank.glb").exists());
    succeed(repo.run(&server, &["pull", "--force"], None));
    assert_eq!(
        std::fs::read(repo.path("models/tank.glb")).unwrap(),
        b"remote-v3"
    );
    assert_eq!(
        std::fs::read_to_string(&cks_path).unwrap(),
        sha256_hex(b"remote-v3")
    );

    // delete removes the local file and its checksum; remove --all keeps checksums.
    succeed(repo.run(&server, &["delete", "flag.svg", "--type", "icons"], None));
    assert!(!repo.path("icons/flag.svg").exists());
    assert!(!repo.path("indexes/icons/fl/ag/flag.svg.cks").exists());
    succeed(repo.run(&server, &["remove", "--all"], None));
    assert!(!repo.path("models/tank.glb").exists());
    assert!(cks_path.exists());

    // clear needs confirmation and removes local files plus all checksums.
    succeed(repo.run(&server, &["pull"], None));
    let aborted = succeed(repo.run(&server, &["clear"], Some("n\n")));
    assert!(aborted.contains("Clear aborted"));
    assert!(repo.path("models/tank.glb").exists());
    assert!(cks_path.exists());
    succeed(repo.run(&server, &["clear", "--yes"], None));
    assert!(!repo.path("models/tank.glb").exists());
    assert!(!repo.path("indexes").exists());

    // Invalid asset names never reach the remote.
    assert_failed(repo.run(&server, &["add", "../evil.png"], None), "invalid");

    let state = server.state();
    assert!(state.authenticated_requests > 0);
    assert_eq!(state.rejected_requests, 0);
}
