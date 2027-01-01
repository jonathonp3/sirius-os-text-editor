use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use gtk4 as gtk;
use gtk4::prelude::*;
use serde_json::{json, Value};
use sourceview5::prelude::*;

use crate::{document_name, Document, Editor, CURRENT_EDITOR};

const APP_NAME: &str = "sagitta";
const JSON_RPC_VERSION: &str = "2.0";
const AGENT_PROTOCOL_VERSION: i64 = 1;

pub fn socket_path() -> PathBuf {
    if let Some(path) = std::env::var_os("SIRIUS_AGENT_SOCKET") {
        return PathBuf::from(path);
    }
    let runtime = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    runtime.join("sirius-sagitta.sock")
}

pub fn start() -> Result<(), String> {
    let path = socket_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| {
            format!(
                "could not create agent socket directory {}: {error}",
                parent.display()
            )
        })?;
    }
    if path.exists() {
        if UnixStream::connect(&path).is_ok() {
            return Err(format!("agent socket already in use at {}", path.display()));
        }
        let _ = fs::remove_file(&path);
    }
    let listener = UnixListener::bind(&path)
        .map_err(|error| format!("could not bind agent socket {}: {error}", path.display()))?;
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600))
        .map_err(|error| format!("could not secure agent socket {}: {error}", path.display()))?;
    thread::Builder::new()
        .name("sagitta-agent".into())
        .spawn(move || {
            for stream in listener.incoming() {
                match stream {
                    Ok(stream) => {
                        let _ = thread::Builder::new()
                            .name("sagitta-agent-client".into())
                            .spawn(move || {
                                let _ = serve_connection(stream);
                            });
                    }
                    Err(error) => eprintln!("sagitta agent accept failed: {error}"),
                }
            }
        })
        .map_err(|error| format!("could not start agent listener: {error}"))?;
    Ok(())
}

pub fn shutdown() {
    let _ = fs::remove_file(socket_path());
}

fn serve_connection(stream: UnixStream) -> std::io::Result<()> {
    let reader = BufReader::new(stream.try_clone()?);
    let mut writer = stream;
    for line in reader.lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let Some(response) = dispatch_on_main_thread(line) else {
            continue;
        };
        writer.write_all(response.as_bytes())?;
        writer.write_all(b"\n")?;
        writer.flush()?;
    }
    Ok(())
}

fn dispatch_on_main_thread(line: String) -> Option<String> {
    let (sender, receiver) = mpsc::sync_channel(1);
    gtk::glib::MainContext::default().invoke(move || {
        let _ = sender.send(handle_line(&line));
    });
    match receiver.recv_timeout(Duration::from_secs(30)) {
        Ok(response) => response,
        Err(_) => Some(rpc_error(
            Value::Null,
            -32603,
            "Sagitta did not answer the agent request".into(),
        )),
    }
}

fn handle_line(line: &str) -> Option<String> {
    let request: Value = match serde_json::from_str(line) {
        Ok(request) => request,
        Err(error) => {
            return Some(rpc_error(
                Value::Null,
                -32700,
                format!("parse error: {error}"),
            ));
        }
    };
    let id = request.get("id").cloned()?;
    let method = request.get("method").and_then(Value::as_str);
    let params = request.get("params").cloned().unwrap_or(Value::Null);
    let result = match method {
        Some("system.hello") => Ok(json!({
            "app": APP_NAME,
            "version": env!("CARGO_PKG_VERSION"),
            "protocol": AGENT_PROTOCOL_VERSION,
            "capabilities": ["documents"],
        })),
        Some("agent.describe") => Ok(json!({
            "server": {
                "name": APP_NAME,
                "version": env!("CARGO_PKG_VERSION"),
            },
            "tools": tool_definitions(),
        })),
        Some("agent.call") => Ok(call_tool(&params)),
        Some(other) => Err((-32601, format!("unknown method `{other}`"))),
        None => Err((-32600, "missing method".into())),
    };
    Some(match result {
        Ok(result) => rpc_result(id, result),
        Err((code, message)) => rpc_error(id, code, message),
    })
}

fn rpc_result(id: Value, result: Value) -> String {
    json!({
        "jsonrpc": JSON_RPC_VERSION,
        "id": id,
        "result": result,
    })
    .to_string()
}

fn rpc_error(id: Value, code: i64, message: String) -> String {
    json!({
        "jsonrpc": JSON_RPC_VERSION,
        "id": id,
        "error": { "code": code, "message": message },
    })
    .to_string()
}

fn call_tool(params: &Value) -> Value {
    let Some(name) = params.get("name").and_then(Value::as_str) else {
        return tool_error("agent.call requires a tool name".into());
    };
    let arguments = params
        .get("arguments")
        .filter(|arguments| !arguments.is_null())
        .cloned()
        .unwrap_or_else(|| json!({}));
    if !arguments.is_object() {
        return tool_error("tool arguments must be a JSON object".into());
    }
    let editor = match CURRENT_EDITOR.with(|slot| slot.borrow().clone()) {
        Some(editor) => editor,
        None => return tool_error("Sagitta is not ready".into()),
    };
    match call_editor_tool(&editor, name, &arguments) {
        Ok(result) => tool_result(result),
        Err(message) => tool_error(message),
    }
}

fn call_editor_tool(editor: &Rc<Editor>, name: &str, args: &Value) -> Result<Value, String> {
    match name {
        "list_documents" => tool_list_documents(editor),
        "read_document" => tool_read_document(editor, args),
        "open_document" => tool_open_document(editor, args),
        "apply_edits" => tool_apply_edits(editor, args),
        "save_document" => tool_save_document(editor, args),
        "activate_document" => tool_activate_document(editor, args),
        other => Err(format!("unknown tool `{other}`")),
    }
}

fn tool_result(value: Value) -> Value {
    let text = serde_json::to_string_pretty(&value).unwrap_or_else(|_| "{}".to_string());
    json!({
        "content": [{ "type": "text", "text": text }],
    })
}

fn tool_error(message: String) -> Value {
    json!({
        "content": [{ "type": "text", "text": message }],
        "isError": true,
    })
}

fn tool_list_documents(editor: &Rc<Editor>) -> Result<Value, String> {
    let documents = editor
        .documents
        .borrow()
        .iter()
        .map(|document| document_snapshot(editor, document))
        .collect::<Vec<_>>();
    Ok(json!({ "documents": documents }))
}

fn tool_read_document(editor: &Rc<Editor>, args: &Value) -> Result<Value, String> {
    let document = resolve_document(editor, args)?;
    let start = document.buffer.start_iter();
    let end = document.buffer.end_iter();
    let text = document.buffer.text(&start, &end, true).to_string();
    Ok(json!({
        "document": document_snapshot(editor, &document),
        "text": text,
    }))
}

fn tool_open_document(editor: &Rc<Editor>, args: &Value) -> Result<Value, String> {
    let path = args
        .get("path")
        .and_then(Value::as_str)
        .map(PathBuf::from)
        .ok_or_else(|| "`path` is required".to_string())?;
    if !path.is_file() {
        return Err(format!("`{}` is not a readable file", path.display()));
    }
    let line = args.get("line").and_then(Value::as_u64);
    let document = if let Some(document) = find_open_document(editor, &path) {
        document
    } else {
        editor
            .open_path(&path)
            .ok_or_else(|| format!("could not open `{}`", path.display()))?
    };
    activate_document(
        editor,
        &document,
        line.map(|line| line.clamp(1, u32::MAX as u64) as u32),
    );
    Ok(json!({ "document": document_snapshot(editor, &document) }))
}

fn tool_apply_edits(editor: &Rc<Editor>, args: &Value) -> Result<Value, String> {
    let document = resolve_document(editor, args)?;
    let edits = parse_edits(args)?;
    let char_count = document.buffer.char_count().max(0) as u64;
    let edits = validate_edits(edits, char_count)?;
    let applied = edits.len();
    document.buffer.begin_user_action();
    for edit in edits.iter().rev() {
        let start = edit.start as i32;
        let end = edit.end as i32;
        if !edit.text.is_empty() {
            let mut insert_at = document.buffer.iter_at_offset(start);
            document.buffer.insert(&mut insert_at, &edit.text);
        }
        let inserted_chars = edit.text.chars().count() as i32;
        let mut delete_start = document.buffer.iter_at_offset(start + inserted_chars);
        let mut delete_end = document.buffer.iter_at_offset(end + inserted_chars);
        document.buffer.delete(&mut delete_start, &mut delete_end);
    }
    document.buffer.end_user_action();
    editor.refresh_titles();
    Ok(json!({
        "applied": applied,
        "document": document_snapshot(editor, &document),
    }))
}

fn tool_save_document(editor: &Rc<Editor>, args: &Value) -> Result<Value, String> {
    let document = if let Some(id) = args.get("id") {
        let id = id
            .as_u64()
            .ok_or_else(|| "`id` must be a non-negative integer".to_string())?;
        editor
            .documents
            .borrow()
            .iter()
            .find(|document| document.id == id)
            .cloned()
            .ok_or_else(|| format!("no open document with id {id}"))?
    } else {
        editor
            .current_document()
            .ok_or_else(|| "no active document".to_string())?
    };
    let target = match args.get("path") {
        Some(Value::String(path)) => PathBuf::from(path),
        Some(_) => return Err("`path` must be a string".into()),
        None => document
            .path
            .borrow()
            .clone()
            .ok_or_else(|| "document has no path; provide `path` to save it".to_string())?,
    };
    editor.write_document_result(&document, &target)?;
    Ok(json!({ "document": document_snapshot(editor, &document) }))
}

fn tool_activate_document(editor: &Rc<Editor>, args: &Value) -> Result<Value, String> {
    let document = resolve_document(editor, args)?;
    activate_document(editor, &document, None);
    Ok(json!({ "document": document_snapshot(editor, &document) }))
}

fn activate_document(editor: &Rc<Editor>, document: &Rc<Document>, line: Option<u32>) {
    editor.tab_view.set_selected_page(&document.tab_page);
    editor.refresh_current();
    editor.window.present();
    document.view.grab_focus();
    if let Some(line) = line {
        editor.reveal_line(document, line);
    }
}

fn resolve_document(editor: &Rc<Editor>, args: &Value) -> Result<Rc<Document>, String> {
    if let Some(id) = args.get("id") {
        let id = id
            .as_u64()
            .ok_or_else(|| "`id` must be a non-negative integer".to_string())?;
        return editor
            .documents
            .borrow()
            .iter()
            .find(|document| document.id == id)
            .cloned()
            .ok_or_else(|| format!("no open document with id {id}"));
    }
    if let Some(path) = args.get("path") {
        let path = path
            .as_str()
            .ok_or_else(|| "`path` must be a string".to_string())?;
        return find_open_document(editor, Path::new(path))
            .ok_or_else(|| format!("document `{path}` is not open"));
    }
    editor
        .current_document()
        .ok_or_else(|| "no active document".to_string())
}

fn find_open_document(editor: &Rc<Editor>, target: &Path) -> Option<Rc<Document>> {
    let target = std::fs::canonicalize(target).unwrap_or_else(|_| target.to_path_buf());
    editor.documents.borrow().iter().find_map(|document| {
        let path = document.path.borrow().clone()?;
        let path = std::fs::canonicalize(&path).unwrap_or(path);
        (path == target).then(|| document.clone())
    })
}

fn document_snapshot(editor: &Rc<Editor>, document: &Rc<Document>) -> Value {
    let cursor = document.buffer.cursor_position();
    let cursor_iter = document.buffer.iter_at_offset(cursor);
    let selection = document
        .buffer
        .selection_bounds()
        .map(|(start, end)| json!({ "start": start.offset(), "end": end.offset() }));
    json!({
        "id": document.id,
        "path": document.path.borrow().as_ref().map(|path| path.display().to_string()),
        "name": document_name(document),
        "modified": document.buffer.is_modified(),
        "active": editor
            .current_document()
            .is_some_and(|active| Rc::ptr_eq(&active, document)),
        "cursor": cursor,
        "cursor_line": cursor_iter.line() + 1,
        "cursor_column": cursor_iter.line_offset() + 1,
        "selection": selection,
        "line_count": document.buffer.line_count(),
        "language": document.buffer.language().map(|language| language.id().to_string()),
    })
}

struct TextEdit {
    start: u64,
    end: u64,
    text: String,
}

fn parse_edits(args: &Value) -> Result<Vec<TextEdit>, String> {
    let edits = args
        .get("edits")
        .and_then(Value::as_array)
        .ok_or_else(|| "`edits` must be an array".to_string())?;
    edits
        .iter()
        .enumerate()
        .map(|(index, edit)| {
            let edit = edit
                .as_object()
                .ok_or_else(|| format!("edits[{index}] must be an object"))?;
            let start = edit
                .get("start")
                .and_then(Value::as_u64)
                .ok_or_else(|| format!("edits[{index}].start must be a non-negative integer"))?;
            let end = edit
                .get("end")
                .and_then(Value::as_u64)
                .ok_or_else(|| format!("edits[{index}].end must be a non-negative integer"))?;
            let text = edit
                .get("text")
                .and_then(Value::as_str)
                .ok_or_else(|| format!("edits[{index}].text must be a string"))?
                .to_string();
            Ok(TextEdit { start, end, text })
        })
        .collect()
}

fn validate_edits(mut edits: Vec<TextEdit>, char_count: u64) -> Result<Vec<TextEdit>, String> {
    for edit in &edits {
        if edit.start > edit.end {
            return Err("edit `start` must be less than or equal to `end`".into());
        }
        if edit.end > char_count {
            return Err(format!(
                "edit range {}..{} is outside the document ({} characters)",
                edit.start, edit.end, char_count
            ));
        }
        if edit.start > i32::MAX as u64 || edit.end > i32::MAX as u64 {
            return Err("edit offset exceeds the supported range".into());
        }
    }
    edits.sort_by_key(|edit| (edit.start, edit.end));
    for pair in edits.windows(2) {
        if pair[1].start < pair[0].end {
            return Err("edits must not overlap".into());
        }
    }
    Ok(edits)
}

fn tool_definitions() -> Value {
    json!([
        {
            "name": "list_documents",
            "description": "List the documents open in Sagitta with stable ids, paths, active/modified state, cursor and selection character offsets, line counts, and language.",
            "inputSchema": {
                "type": "object",
                "properties": {},
                "additionalProperties": false
            }
        },
        {
            "name": "read_document",
            "description": "Read the full text and metadata of an open Sagitta document. Provide `id` or `path`; defaults to the active document. Offsets are character offsets.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "id": { "type": "integer" },
                    "path": { "type": "string" }
                },
                "additionalProperties": false
            }
        },
        {
            "name": "open_document",
            "description": "Open a file in Sagitta, or focus it if already open. Optionally reveal a 1-based line. The Sagitta window must be open.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": { "type": "string" },
                    "line": { "type": "integer" }
                },
                "required": ["path"],
                "additionalProperties": false
            }
        },
        {
            "name": "apply_edits",
            "description": "Apply one or more non-overlapping text replacements to an open document, grouped into one undo step. `start` and `end` are character offsets with an exclusive end; empty text deletes. Does not save.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "id": { "type": "integer" },
                    "path": { "type": "string" },
                    "edits": {
                        "type": "array",
                        "items": {
                            "type": "object",
                            "properties": {
                                "start": { "type": "integer" },
                                "end": { "type": "integer" },
                                "text": { "type": "string" }
                            },
                            "required": ["start", "end", "text"],
                            "additionalProperties": false
                        }
                    }
                },
                "required": ["edits"],
                "additionalProperties": false
            }
        },
        {
            "name": "save_document",
            "description": "Save an open document. If `path` is provided, save to that path (Save As); otherwise use the document's current path. Provide `id` to save a non-active document. Does not open a dialog.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "id": { "type": "integer" },
                    "path": { "type": "string" }
                },
                "additionalProperties": false
            }
        },
        {
            "name": "activate_document",
            "description": "Focus an open Sagitta document, optionally by `id` or `path`; defaults to the active document.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "id": { "type": "integer" },
                    "path": { "type": "string" }
                },
                "additionalProperties": false
            }
        }
    ])
}

pub fn run_mcp() -> gtk::glib::ExitCode {
    let stdin = std::io::stdin();
    let mut input = BufReader::new(stdin.lock());
    let stdout = std::io::stdout();
    let mut output = stdout.lock();
    let mut line = String::new();
    loop {
        line.clear();
        match input.read_line(&mut line) {
            Ok(0) => break,
            Ok(_) => {}
            Err(error) => {
                eprintln!("sagitta mcp: could not read stdin: {error}");
                return gtk::glib::ExitCode::FAILURE;
            }
        }
        if line.trim().is_empty() {
            continue;
        }
        let Some(response) = handle_mcp_line(&line) else {
            continue;
        };
        if writeln!(output, "{response}").is_err() || output.flush().is_err() {
            break;
        }
    }
    gtk::glib::ExitCode::SUCCESS
}

fn handle_mcp_line(line: &str) -> Option<String> {
    let request: Value = match serde_json::from_str(line) {
        Ok(request) => request,
        Err(error) => {
            return Some(rpc_error(
                Value::Null,
                -32700,
                format!("parse error: {error}"),
            ));
        }
    };
    let id = request.get("id").cloned()?;
    let method = request.get("method").and_then(Value::as_str);
    let params = request.get("params").cloned().unwrap_or(Value::Null);
    let result = match method {
        Some("initialize") => {
            let protocol_version = params
                .get("protocolVersion")
                .and_then(Value::as_str)
                .unwrap_or("2025-06-18")
                .to_string();
            Ok(json!({
                "protocolVersion": protocol_version,
                "capabilities": {
                    "tools": { "listChanged": false }
                },
                "serverInfo": {
                    "name": APP_NAME,
                    "version": env!("CARGO_PKG_VERSION")
                },
                "instructions": "Controls the live Sagitta editor. Open Sagitta first; edits apply to its open buffers and are undone with the normal editor undo."
            }))
        }
        Some("ping") => Ok(json!({})),
        Some("tools/list") => Ok(json!({ "tools": tool_definitions() })),
        Some("tools/call") => Ok(mcp_call_tool(&params)),
        Some(other) => Err((-32601, format!("unknown method `{other}`"))),
        None => Err((-32600, "missing method".into())),
    };
    Some(match result {
        Ok(result) => rpc_result(id, result),
        Err((code, message)) => rpc_error(id, code, message),
    })
}

fn mcp_call_tool(params: &Value) -> Value {
    let Some(name) = params.get("name").and_then(Value::as_str) else {
        return tool_error("tools/call requires a tool name".into());
    };
    let arguments = params
        .get("arguments")
        .filter(|arguments| !arguments.is_null())
        .cloned()
        .unwrap_or_else(|| json!({}));
    match app_call(
        "agent.call",
        json!({ "name": name, "arguments": arguments }),
    ) {
        Ok(result) => result,
        Err(error) => tool_error(error),
    }
}

fn app_call(method: &str, params: Value) -> Result<Value, String> {
    let path = socket_path();
    let stream = UnixStream::connect(&path).map_err(|_| {
        "Sagitta is not running. Open Sagitta before using its agent tools.".to_string()
    })?;
    stream
        .set_read_timeout(Some(Duration::from_secs(30)))
        .map_err(|error| format!("could not configure agent socket: {error}"))?;
    let mut reader = BufReader::new(
        stream
            .try_clone()
            .map_err(|error| format!("could not clone agent socket: {error}"))?,
    );
    let mut writer = stream;
    let request = json!({
        "jsonrpc": JSON_RPC_VERSION,
        "id": 1,
        "method": method,
        "params": params,
    });
    writeln!(writer, "{request}")
        .map_err(|error| format!("could not write to Sagitta: {error}"))?;
    writer
        .flush()
        .map_err(|error| format!("could not flush Sagitta request: {error}"))?;
    loop {
        let mut line = String::new();
        let read = reader
            .read_line(&mut line)
            .map_err(|error| format!("could not read from Sagitta: {error}"))?;
        if read == 0 {
            return Err("Sagitta closed the agent connection".into());
        }
        let response: Value = serde_json::from_str(line.trim())
            .map_err(|error| format!("invalid response from Sagitta: {error}"))?;
        if let Some(error) = response.get("error") {
            return Err(error
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("Sagitta rejected the request")
                .to_string());
        }
        if response.get("id").and_then(Value::as_i64) == Some(1) {
            return response
                .get("result")
                .cloned()
                .ok_or_else(|| "Sagitta response had no result".to_string());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edit_validation_orders_and_accepts_adjacent_ranges() {
        let edits = vec![
            TextEdit {
                start: 3,
                end: 4,
                text: "later".into(),
            },
            TextEdit {
                start: 0,
                end: 1,
                text: "earlier".into(),
            },
        ];
        let edits = validate_edits(edits, 10).unwrap();
        assert_eq!(edits[0].start, 0);
        assert_eq!(edits[1].start, 3);
    }

    #[test]
    fn edit_validation_rejects_overlaps_and_out_of_bounds() {
        let overlap = vec![
            TextEdit {
                start: 0,
                end: 4,
                text: String::new(),
            },
            TextEdit {
                start: 3,
                end: 5,
                text: String::new(),
            },
        ];
        assert!(validate_edits(overlap, 10).is_err());
        let out_of_bounds = vec![TextEdit {
            start: 0,
            end: 20,
            text: String::new(),
        }];
        assert!(validate_edits(out_of_bounds, 10).is_err());
    }
}
