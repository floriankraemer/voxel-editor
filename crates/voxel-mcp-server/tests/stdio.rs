//! The shipped binary speaks MCP over stdio and creates its project file.

use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

const INITIALIZE: &str = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26","capabilities":{},"clientInfo":{"name":"test","version":"0"}}}"#;
const INITIALIZED: &str = r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#;

#[test]
fn answers_initialize_and_exits_when_the_client_leaves() {
    let dir = tempfile::tempdir().unwrap();
    let project = dir.path().join("served.vox");
    let mut server = Command::new(env!("CARGO_BIN_EXE_voxel-mcp-server"))
        .arg("--project")
        .arg(&project)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut stdin = server.stdin.take().unwrap();
    let mut stdout = BufReader::new(server.stdout.take().unwrap());

    writeln!(stdin, "{INITIALIZE}").unwrap();
    let mut reply = String::new();
    stdout.read_line(&mut reply).unwrap();
    writeln!(stdin, "{INITIALIZED}").unwrap();
    drop(stdin);

    assert!(reply.contains(r#""serverInfo""#), "{reply}");
    assert!(project.exists());
    assert!(server.wait().unwrap().success());
}
