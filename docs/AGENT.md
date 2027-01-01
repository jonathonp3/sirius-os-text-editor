# Agent support

Sagitta can expose its live editor state to agents over a local Unix socket and
through a stdio MCP server. This lets an agent read and edit the documents that
are actually open in Sagitta, including unsaved buffers, rather than editing
files behind the editor's back.

## Requirements

- Sagitta must be open. The MCP server lists tools even when Sagitta is closed,
  but tool calls return an error until the editor is running.
- The agent and Sagitta run as the same user.

## MCP server

Run Sagitta in MCP mode instead of opening a window:

```bash
sagitta --mcp
```

The process speaks newline-delimited JSON-RPC over standard input/output using
the Model Context Protocol stdio transport. It connects to the running editor on:

```text
$XDG_RUNTIME_DIR/sirius-sagitta.sock
```

Set `SIRIUS_AGENT_SOCKET` to use a different socket path for both the editor
and the MCP process. The socket is created with mode `0600`.

Configure it as a stdio MCP server using the Sagitta executable and the `--mcp`
argument. For an AppImage installation, the same command is:

```bash
/path/to/Sagitta-<version>.AppImage --mcp
```

The MCP server name is `sagitta`; tools therefore appear as
`mcp__sagitta__<tool>` in hosts that use that convention.

## Tools

| Tool | Purpose |
| --- | --- |
| `list_documents` | List open documents with stable ids, paths, active/modified state, cursor and selection offsets, line counts, and language. |
| `read_document` | Read the full text and metadata of an open document. The active document is used unless `id` or `path` is supplied. |
| `open_document` | Open a file or focus an already-open file, optionally revealing a 1-based line. |
| `apply_edits` | Apply one or more non-overlapping replacements to an open document in one undo group. Does not save. |
| `save_document` | Save the active document, or the document selected by `id`. A supplied `path` performs Save As. |
| `activate_document` | Focus an open document, optionally selected by `id` or `path`. |

### Edit model

`start` and `end` are character offsets, not byte offsets, and `end` is
exclusive. An empty replacement deletes the range. Multiple edits in one call
must not overlap; they are sorted and applied from the end of the buffer so
earlier offsets remain valid.

The edits update the real GtkSourceView buffer:
- the normal modified marker and tab title update;
- the whole call is one undo group, so Ctrl+Z reverses it;
- external-change detection and save handling keep working;
- nothing is written to disk until `save_document` succeeds.

Tool results are returned as MCP text content containing JSON. Errors set
`isError` to `true` with a readable message.

## Direct control protocol

The agent socket accepts newline-delimited JSON-RPC 2.0 with these methods:

| Method | Purpose |
| --- | --- |
| `system.hello` | Return app name, version, protocol number, and capabilities. |
| `agent.describe` | Return the server identity and the MCP tool definitions. |
| `agent.call` | Invoke a tool with `{ "name": "...", "arguments": { ... } }` and return an MCP `CallToolResult`. |

This direct protocol is intended for local tooling and tests. The MCP server is
the normal agent-facing interface.

## Safety

- The socket is local to the user and is not reachable over the network.
- Agent operations run on the GTK main thread, so UI state and buffer updates
  stay consistent.
- The tools do not open save or close dialogs. A save to an existing path
  overwrites that path, so an agent should place outputs deliberately when
  using Save As.
- User-only choices such as discard confirmation remain the user's
  responsibility; there is no tool that bypasses an unsaved-changes prompt.
