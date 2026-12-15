# Plugin MCP runtime probe

This development probe loads an external plugin's actual Wasm component into
OpenIDEA's `ide-plugin::Runtime` and serves its declared read-only tools through
`ide-mcp::McpServer`. The PowerShell client calls that server over HTTP.

The fixture supplies project discovery, disk files, a deliberately different
unsaved editor buffer, and empty settings/storage. Any unexpected host operation
fails immediately. The normal 5-second, 5,000,000,000-fuel, 256-MiB runtime limits
remain in effect. Tool input schemas are read from the package and validated.

This exercises the actual protocol, WIT imports, Wasm execution budgets, and
project file sandbox. It does not load the desktop, the user's installed plugins,
the full `PluginHost` actor/lifecycle, or live IDE settings.

## Build

From this OpenIDEA worktree:

```powershell
cargo test -p ide-plugin --lib mcp_scope --locked --offline
cargo build -p ide-plugin --example plugin_mcp_probe --locked --offline
```

Build the plugin's `wasm32-wasip2` release component in its own checkout first.
The Wasm argument below is explicit so a stale `dist/plugin.wasm` cannot be
picked accidentally.

## Code Atlas smoke test

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File crates\ide-plugin\examples\plugin_mcp_probe\smoke.ps1 `
  -PluginDir C:\Users\zhougm\Work\OideaProject\plugins\treedeep-atlas `
  -Wasm C:\Users\zhougm\Work\OideaProject\plugins\treedeep-atlas\target\wasm32-wasip2\release\openidea_plugin_treedeep_atlas.wasm
```

The script creates a new fixture directory and starts one probe process. It
checks tool discovery, project identity, Rust and Python analysis, symbol
filters, direct callers/callees with evidence, content-based cache invalidation,
snapshot errors, project/path isolation, excludes, and the absence of persistent
Atlas writes. The fixture includes a Windows junction to an attached project.
The host fixture presents an unsaved buffer for `src/lib.rs`; analyzed symbols
must come from disk. HTTP requests without a bearer token and routes to an
unregistered project must fail. A final pressure case analyzes 1,000 Rust
functions with calls under the ordinary runtime limits, then queries that
snapshot. The public Runtime API does not expose exact fuel consumption, so the
report records the enforced fuel limit and observed durations.

The output names `report.json` and the server logs. The report includes the
Wasm SHA-256, exact JSON-RPC requests/responses, per-request durations, and each
assertion. It excludes the bearer token. The discovery file is owner-only and
removed when the server stops. The script stops only its own process.

## Generic manual probe

```text
plugin_mcp_probe.exe PACKAGE_DIRECTORY WASM_FILE PROJECT_DIRECTORY DISCOVERY_JSON
```

A sibling directory named `member`, if present, is exposed to the filesystem
fixture as an attached project. This deliberately checks that the MCP runtime
does not implicitly read it.

The listener uses a random loopback port and random bearer token. Read the
discovery file locally when configuring a client; keep the token out of reports.
Create `DISCOVERY_JSON` with its extension replaced by `.stop` to stop the
probe. It also exits after 30 minutes.

The fixture's file discovery uses an ignore-aware filesystem walk; it does not
simulate the desktop's asynchronously populated project index.
