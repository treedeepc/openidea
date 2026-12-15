//! A real Wasm + Streamable HTTP probe for an external plugin, with a filesystem fixture.
//! Usage: cargo run -p ide-plugin --example plugin_mcp_probe -- PACKAGE WASM PROJECT DISCOVERY
//! The probe uses ordinary runtime budgets, exposes only read-only tools, and stops when
//! DISCOVERY.with_extension("stop") exists (or after 30 minutes). It never loads user settings.
#[path = "plugin_mcp_probe/host.rs"]
mod probe_host;
use ide_extension::{Manifest, Package, ledger::Subject};
use ide_mcp::{McpServer, ServerOptions, Tool, ToolCallError, ToolRegistry};
use ide_plugin::{Invocation, Limits, PluginEngine, Runtime, RuntimeSetup};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

struct Declared {
    local_name: String,
    tool: Tool,
    validator: jsonschema::Validator,
}
struct Registry {
    root: PathBuf,
    runtime: Mutex<Runtime>,
    tools: Vec<Declared>,
    executor: tokio::runtime::Handle,
}
impl ToolRegistry for Registry {
    fn projects(&self) -> Vec<PathBuf> {
        vec![self.root.clone()]
    }
    fn tools(&self, project: &Path) -> Result<Vec<Tool>, String> {
        if project != self.root {
            return Err("project is outside the fixture".into());
        }
        Ok(self.tools.iter().map(|entry| entry.tool.clone()).collect())
    }
    fn call(
        &self,
        project: &Path,
        name: &str,
        arguments: &str,
        cancel: ide_mcp::CancellationToken,
    ) -> Result<String, ToolCallError> {
        if project != self.root {
            return Err(ToolCallError::Failed("project is outside the fixture".into()));
        }
        let entry = self
            .tools
            .iter()
            .find(|entry| entry.tool.name == name)
            .ok_or_else(|| ToolCallError::UnknownTool(name.into()))?;
        let mut args: Value = serde_json::from_str(arguments).map_err(|e| ToolCallError::Failed(e.to_string()))?;
        if !entry.validator.is_valid(&args)
            && let Some(object) = args.as_object_mut()
        {
            object.remove("projectPath");
        }
        if !entry.validator.is_valid(&args) {
            return Err(ToolCallError::Failed("MCP arguments do not match inputSchema".into()));
        }
        if cancel.is_cancelled() {
            return Err(ToolCallError::Failed("cancelled".into()));
        }
        let mut runtime = self.runtime.lock().map_err(|_| ToolCallError::Failed("probe runtime poisoned".into()))?;
        let handle = runtime.cancel_handle();
        let watcher = self.executor.spawn(async move {
            cancel.cancelled().await;
            handle.cancel_soft();
        });
        let started = Instant::now();
        let result = runtime.mcp_call(
            &entry.local_name,
            &args.to_string(),
            Invocation { client: None, workspace_root: Some(self.root.clone()), ..Default::default() },
        );
        watcher.abort();
        eprintln!("probe tool={} duration_ms={} ok={}", name, started.elapsed().as_millis(), result.is_ok());
        result.map_err(|e| ToolCallError::Failed(e.to_string()))
    }
}
#[tokio::main(flavor = "multi_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let [package_dir, wasm, project, discovery] = args.as_slice() else {
        return Err("usage: plugin_mcp_probe PACKAGE WASM PROJECT DISCOVERY".into());
    };
    let package_dir = dunce::canonicalize(package_dir)?;
    let root = dunce::canonicalize(project)?;
    let wasm = dunce::canonicalize(wasm)?;
    let manifest = Manifest::load(&package_dir)?;
    let package = Package::new(manifest, package_dir.clone());
    let mut tools = Vec::new();
    let prefix: String = package
        .id()
        .chars()
        .map(|c| if c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' { c } else { '_' })
        .collect();
    for declaration in package.manifest.contributes.get("mcpTools").and_then(|v| v.as_array()).into_iter().flatten() {
        if declaration.get("readOnly").and_then(|v| v.as_bool()) != Some(true) {
            continue;
        }
        let local_name = declaration.get("name").and_then(|v| v.as_str()).ok_or("missing tool name")?.to_owned();
        let schema_path = declaration.get("inputSchema").and_then(|v| v.as_str()).ok_or("missing inputSchema")?;
        let schema: Value = serde_json::from_str(&package.read_text(Path::new(schema_path))?)?;
        let validator = jsonschema::validator_for(&schema)?;
        let mut listed_schema = schema.clone();
        listed_schema["properties"]["projectPath"] =
            json!({"type":"string", "description":"Route to the fixture project."});
        tools.push(Declared {
            local_name: local_name.clone(),
            tool: Tool {
                name: format!("{prefix}__{local_name}"),
                description: declaration.get("description").and_then(|v| v.as_str()).unwrap_or_default().into(),
                input_schema: listed_schema,
                output_schema: None,
                read_only: true,
                destructive: declaration.get("destructive").and_then(|v| v.as_bool()).unwrap_or(false),
            },
            validator,
        });
    }
    let private = tempfile::tempdir()?;
    let member = root.parent().ok_or("fixture root has no parent")?.join("member");
    let members = if member.is_dir() { vec![dunce::canonicalize(member)?] } else { Vec::new() };
    let host = Arc::new(probe_host::ProbeHost {
        root: root.clone(),
        members,
        private: private.path().into(),
        package: package_dir.clone(),
        generation_state: Mutex::new((0, 0)),
    });
    let limits = Limits::default();
    let engine = PluginEngine::new()?;
    let component = engine.compile(&wasm)?;
    let mut runtime = Runtime::instantiate(
        &engine,
        &component,
        RuntimeSetup {
            plugin_id: package.id().into(),
            version: package.manifest.version.clone(),
            granted: package.manifest.capabilities.required.clone(),
            subject: Subject::Path(package_dir),
            host,
            limits,
        },
    )?;
    runtime.activate().map_err(|error| format!("plugin activation failed: {error}"))?;
    let registry = Arc::new(Registry {
        root: root.clone(),
        runtime: Mutex::new(runtime),
        tools,
        executor: tokio::runtime::Handle::current(),
    });
    let count = registry.tools.len();
    let server = McpServer::start_with(
        registry,
        Some(discovery.clone()),
        &tokio::runtime::Handle::current(),
        ServerOptions::default(),
    )?;
    println!(
        "{}",
        json!({"ready":true,"port":server.port(),"project":root,"tools":count,"fuel":limits.fuel,"timeoutMs":limits.timeout.as_millis(),"memoryBytes":limits.memory_bytes})
    );
    let stop = discovery.with_extension("stop");
    let started = Instant::now();
    while !stop.exists() && started.elapsed() < Duration::from_secs(1800) {
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    server.stop();
    Ok(())
}
