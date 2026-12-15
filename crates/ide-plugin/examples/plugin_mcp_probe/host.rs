//! Filesystem-backed fixture for the real Wasm MCP probe. Non-read host calls fail immediately.
use ide_core::CancellationToken;
use ide_plugin::*;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub struct ProbeHost {
    pub root: PathBuf,
    pub members: Vec<PathBuf>,
    pub private: PathBuf,
    pub package: PathBuf,
    pub generation_state: Mutex<(u64, u64)>,
}
impl ProbeHost {
    fn files(
        &self,
        root: &Path,
        glob: &str,
        limit: usize,
        cancel: &CancellationToken,
        deadline: Instant,
    ) -> Result<Vec<String>, HostError> {
        let matcher = globset::GlobBuilder::new(glob)
            .literal_separator(true)
            .build()
            .map_err(|e| HostError::Invalid(e.to_string()))?
            .compile_matcher();
        let mut files = Vec::new();
        for base in std::iter::once(root.to_path_buf()).chain(self.member_roots(root)) {
            for entry in ignore::WalkBuilder::new(&base)
                .hidden(false)
                .follow_links(false)
                .filter_entry(|e| e.file_name() != ".git")
                .build()
                .flatten()
            {
                if cancel.is_cancelled() {
                    return Err(HostError::Cancelled);
                }
                if Instant::now() >= deadline {
                    return Err(HostError::Failed("file search timed out".into()));
                }
                if files.len() >= limit {
                    break;
                }
                if !entry.file_type().is_some_and(|kind| kind.is_file()) {
                    continue;
                }
                let Ok(relative) = entry.path().strip_prefix(&base) else {
                    continue;
                };
                if matcher.is_match(relative) {
                    files.push(ide_core::ipc_path::to_ipc(entry.path()));
                }
            }
        }
        files.sort();
        Ok(files)
    }
    fn generation(&self, root: &Path) -> Result<u64, HostError> {
        let files =
            self.files(root, "**/*", 10_000, &CancellationToken::new(), Instant::now() + Duration::from_secs(3))?;
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        for path in files {
            path.hash(&mut hash);
            if let Ok(meta) = std::fs::metadata(&path) {
                meta.len().hash(&mut hash);
                meta.modified().ok().hash(&mut hash);
            }
        }
        let fingerprint = hash.finish();
        let mut generation = self.generation_state.lock().unwrap();
        if generation.0 != fingerprint {
            *generation = (fingerprint, generation.1 + 1);
        }
        Ok(generation.1)
    }
}
#[allow(unused_variables)]
impl HostApi for ProbeHost {
    fn database_upsert(&self, root: &Path, source: ide_plugin::PluginDataSource) -> Result<(), HostError> {
        panic!("unexpected host call: database_upsert")
    }
    fn database_remove(&self, root: &Path, id: &str) -> Result<(), HostError> {
        panic!("unexpected host call: database_remove")
    }
    fn database_sources(&self, root: &Path) -> Result<Vec<String>, HostError> {
        panic!("unexpected host call: database_sources")
    }
    fn database_credential(&self, root: &Path, id: &str, password: String) -> Result<(), HostError> {
        panic!("unexpected host call: database_credential")
    }
    fn database_connect(
        &self,
        root: &Path,
        client: &str,
        id: &str,
        cancel: &CancellationToken,
        timeout: Duration,
    ) -> Result<(), HostError> {
        panic!("unexpected host call: database_connect")
    }
    fn lsp_request(
        &self,
        root: &Path,
        server: &str,
        method: &str,
        params: Option<String>,
        notify: bool,
        cancel: &CancellationToken,
        timeout: Duration,
    ) -> Result<String, HostError> {
        panic!("unexpected host call: lsp_request")
    }
    fn build_dependencies(
        &self,
        root: &Path,
        module: Option<&str>,
    ) -> Result<Vec<ide_plugin::DependencyNode>, HostError> {
        panic!("unexpected host call: build_dependencies")
    }
    fn build_sdks(&self, root: &Path, kind: Option<&str>) -> Result<Vec<ide_plugin::SdkInfo>, HostError> {
        panic!("unexpected host call: build_sdks")
    }
    fn build_artifacts(&self, root: &Path) -> Result<Vec<ide_plugin::ArtifactInfo>, HostError> {
        panic!("unexpected host call: build_artifacts")
    }
    fn mcp_stdio_command(&self, client: &str) -> Option<Vec<String>> {
        panic!("unexpected host call: mcp_stdio_command")
    }
    fn extension_contributions(&self, point: &str) -> Result<Vec<(String, String)>, HostError> {
        panic!("unexpected host call: extension_contributions")
    }
    fn register_run_target(
        &self,
        root: &Path,
        target: ide_plugin::PluginRunTarget,
        generation: Option<u64>,
    ) -> Result<(), HostError> {
        panic!("unexpected host call: register_run_target")
    }
    fn unregister_run_target(&self, root: &Path, id: &str) {
        panic!("unexpected host call: unregister_run_target")
    }
    fn start_run(
        &self,
        client: &str,
        config: &str,
        args: Vec<String>,
        options: ide_plugin::PluginRunStartOptions,
        cancel: &CancellationToken,
        timeout: Duration,
    ) -> Result<String, HostError> {
        panic!("unexpected host call: start_run")
    }
    fn open_terminal_session(
        &self,
        client: &str,
        key: String,
        title: String,
        cmd: ProcessCommand,
        cwd: Option<String>,
        cancel: &CancellationToken,
        timeout: Duration,
    ) -> Result<String, HostError> {
        panic!("unexpected host call: open_terminal_session")
    }
    fn write_terminal(
        &self,
        client: &str,
        key: &str,
        text: String,
        cancel: &CancellationToken,
        timeout: Duration,
    ) -> Result<(), HostError> {
        panic!("unexpected host call: write_terminal")
    }
    fn open_content_tab(
        &self,
        client: &str,
        tab: ide_plugin::ContentTab,
        cancel: &CancellationToken,
        timeout: Duration,
    ) -> Result<(), HostError> {
        panic!("unexpected host call: open_content_tab")
    }
    fn open_diff(&self, client: &str, diff: ide_plugin::FileDiff, file_name: Option<String>) -> Result<(), HostError> {
        panic!("unexpected host call: open_diff")
    }
    fn reply_content_tab(
        &self,
        client: &str,
        request: &str,
        reply: ide_plugin::ContentTabReply,
    ) -> Result<(), HostError> {
        panic!("unexpected host call: reply_content_tab")
    }
    fn open_editors(&self, client: &str) -> Result<Vec<ide_plugin::OpenEditor>, HostError> {
        Ok(Vec::new())
    }
    fn editor_open(
        &self,
        client: &str,
        path: &Path,
        selection: Option<ide_core::Range>,
        as_text: bool,
    ) -> Result<(), HostError> {
        panic!("unexpected host call: editor_open")
    }
    fn editor_ranges(
        &self,
        client: &str,
        path: &Path,
        ranges: Vec<ide_core::Range>,
        reveal: bool,
    ) -> Result<(), HostError> {
        panic!("unexpected host call: editor_ranges")
    }
    fn search_text(
        &self,
        client: Option<&str>,
        root: &Path,
        query: ide_plugin::TextQuery,
        limit: u32,
        cancel: &CancellationToken,
        deadline: Instant,
    ) -> Result<ide_plugin::TextSearch, HostError> {
        panic!("unexpected host call: search_text")
    }
    fn problems(&self, client: &str, path: Option<&Path>) -> Result<Vec<ide_plugin::FileProblems>, HostError> {
        panic!("unexpected host call: problems")
    }
    fn decorations(&self, path: Option<&Path>, set: &str, items: Vec<ide_plugin::Decoration>) -> Result<(), HostError> {
        panic!("unexpected host call: decorations")
    }
    fn file_decorations(
        &self,
        path: Option<&Path>,
        set: &str,
        item: Option<ide_plugin::FileDecoration>,
    ) -> Result<(), HostError> {
        panic!("unexpected host call: file_decorations")
    }
    fn file_icon_decorations(&self, set: &str, items: Vec<(PathBuf, String)>) -> Result<(), HostError> {
        panic!("unexpected host call: file_icon_decorations")
    }
    fn fork_agent_session(&self, client: &str, agent: &str, session_id: &str, cwd: &Path) -> Result<String, HostError> {
        panic!("unexpected host call: fork_agent_session")
    }
    fn start_agent_task(
        &self,
        client: &str,
        provider: &str,
        prompt: &str,
        fork: Option<(&str, &Path)>,
    ) -> Result<String, HostError> {
        panic!("unexpected host call: start_agent_task")
    }
    fn vcs_log(
        &self,
        root: &Path,
        path: Option<&str>,
        limit: u32,
        cancel: &CancellationToken,
    ) -> Result<Vec<ide_plugin::CommitInfo>, HostError> {
        panic!("unexpected host call: vcs_log")
    }
    fn vcs_blame(
        &self,
        client: Option<&str>,
        root: &Path,
        path: &str,
    ) -> Result<Vec<ide_plugin::BlameLine>, HostError> {
        panic!("unexpected host call: vcs_blame")
    }
    fn vcs_diff(
        &self,
        root: &Path,
        path: Option<&str>,
        against: Option<&str>,
        cancel: &CancellationToken,
    ) -> Result<Option<String>, HostError> {
        panic!("unexpected host call: vcs_diff")
    }
    fn notify(
        &self,
        client: Option<&str>,
        level: NotificationLevel,
        title: String,
        body: String,
        actions: Vec<ide_plugin::NotificationAction>,
    ) -> Result<(), HostError> {
        panic!("unexpected host call: notify")
    }
    fn notify_project(
        &self,
        root: &Path,
        level: NotificationLevel,
        title: String,
        body: String,
        actions: Vec<ide_plugin::NotificationAction>,
    ) -> Result<(), HostError> {
        panic!("unexpected host call: notify_project")
    }
    fn copy_to_clipboard(&self, client: Option<&str>, text: String) -> Result<(), HostError> {
        panic!("unexpected host call: copy_to_clipboard")
    }
    fn read_clipboard(
        &self,
        client: &str,
        cancel: &CancellationToken,
    ) -> Result<ide_plugin::ClipboardContent, HostError> {
        panic!("unexpected host call: read_clipboard")
    }
    fn open_url(&self, client: Option<&str>, url: String) -> Result<(), HostError> {
        panic!("unexpected host call: open_url")
    }
    fn open_project(&self, client: Option<&str>, path: String, new_window: bool) -> Result<(), HostError> {
        panic!("unexpected host call: open_project")
    }
    fn ask(
        &self,
        client: Option<&str>,
        prompt: Prompt,
        cancel: &CancellationToken,
    ) -> Result<Option<Vec<String>>, HostError> {
        panic!("unexpected host call: ask")
    }
    fn reveal_view(&self, client: Option<&str>, view: &str, allow_dialogs: bool) -> Result<(), HostError> {
        panic!("unexpected host call: reveal_view")
    }
    fn set_view_badge(&self, client: Option<&str>, view: &str, badge: Option<String>) -> Result<(), HostError> {
        panic!("unexpected host call: set_view_badge")
    }
    fn open_settings(&self, client: Option<&str>, target: SettingsTarget) -> Result<(), HostError> {
        panic!("unexpected host call: open_settings")
    }
    fn owns_command(&self, id: &str) -> bool {
        panic!("unexpected host call: owns_command")
    }
    fn execute_command(
        &self,
        invocation: &Invocation,
        id: &str,
        arg: Option<String>,
        cancel: &CancellationToken,
        timeout: Duration,
    ) -> Result<Option<String>, HostError> {
        panic!("unexpected host call: execute_command")
    }
    fn output_write(&self, channel: &str, text: Option<&str>) -> Result<(), HostError> {
        panic!("unexpected host call: output_write")
    }
    fn output_reveal(&self, client: &str, channel: &str) -> Result<(), HostError> {
        panic!("unexpected host call: output_reveal")
    }
    fn require_api(&self, what: &str, minor: u64) -> Result<(), HostError> {
        Ok(())
    }
    fn status_item(&self, id: &str, item: Option<StatusItem>) {
        panic!("unexpected host call: status_item")
    }
    fn check_status_menu(&self, menu: &[ide_plugin::StatusMenuEntry]) -> Result<(), HostError> {
        panic!("unexpected host call: check_status_menu")
    }
    fn window_status_item(&self, client: &str, id: &str, item: Option<StatusItem>) -> Result<(), HostError> {
        panic!("unexpected host call: window_status_item")
    }
    fn console_rules(&self, rules: Vec<ide_plugin::ConsoleRule>) -> Result<(), HostError> {
        panic!("unexpected host call: console_rules")
    }
    fn set_context(&self, client: Option<&str>, key: &str, value: Option<String>) -> Result<(), HostError> {
        panic!("unexpected host call: set_context")
    }
    fn projects(&self) -> Vec<std::path::PathBuf> {
        std::iter::once(self.root.clone()).chain(self.members.clone()).collect()
    }
    fn member_roots(&self, root: &Path) -> Vec<std::path::PathBuf> {
        if root == self.root { self.members.clone() } else { Vec::new() }
    }
    fn symbols(
        &self,
        root: &Path,
        query: &str,
        limit: usize,
        cancel: &CancellationToken,
        deadline: Instant,
    ) -> Result<Vec<ide_plugin::SymbolInfo>, HostError> {
        panic!("unexpected host call: symbols")
    }
    fn buffer_text(&self, path: &Path) -> Option<String> {
        (path == self.root.join("src/lib.rs")).then(|| "pub fn unsaved_buffer_only() {}\n".to_owned())
    }
    fn document(&self, path: &Path) -> Option<(u64, String)> {
        None
    }
    fn apply_edits(
        &self,
        client: Option<&str>,
        path: &Path,
        version: u64,
        edits: Vec<ide_core::TextEdit>,
    ) -> Result<u64, HostError> {
        panic!("unexpected host call: apply_edits")
    }
    fn storage_get(&self, key: &str) -> Result<Option<String>, HostError> {
        Ok(None)
    }
    fn storage_set(&self, key: &str, value: Option<String>) -> Result<(), HostError> {
        panic!("unexpected host call: storage_set")
    }
    fn storage_keys(&self, prefix: &str) -> Result<Vec<String>, HostError> {
        Ok(Vec::new())
    }
    fn vcs_status(&self, root: &Path) -> Result<Option<RepositoryStatus>, HostError> {
        panic!("unexpected host call: vcs_status")
    }
    fn vcs_remotes(&self, root: &Path) -> Result<Vec<(String, String)>, HostError> {
        panic!("unexpected host call: vcs_remotes")
    }
    fn vcs_roots(&self, root: &Path) -> Result<Vec<String>, HostError> {
        panic!("unexpected host call: vcs_roots")
    }
    fn vcs_repository_at(&self, root: &Path, path: &str) -> Result<Option<ide_plugin::RepositoryInfo>, HostError> {
        panic!("unexpected host call: vcs_repository_at")
    }
    fn vcs_fetch(&self, root: &Path, cancel: &CancellationToken) -> Result<(), HostError> {
        panic!("unexpected host call: vcs_fetch")
    }
    fn pending_commit(
        &self,
        client: Option<&str>,
        cancel: &CancellationToken,
    ) -> Result<Option<CommitDraft>, HostError> {
        panic!("unexpected host call: pending_commit")
    }
    fn set_commit_message(&self, client: Option<&str>, revision: u64, message: String) -> Result<(), HostError> {
        panic!("unexpected host call: set_commit_message")
    }
    fn find_files(
        &self,
        root: &Path,
        glob: &str,
        limit: usize,
        cancel: &CancellationToken,
        deadline: Instant,
    ) -> Result<Vec<String>, HostError> {
        self.files(root, glob, limit, cancel, deadline)
    }
    fn publish_diagnostics(&self, path: &Path, items: Vec<ide_core::Diagnostic>) -> Result<(), HostError> {
        panic!("unexpected host call: publish_diagnostics")
    }
    fn fetch(&self, request: HttpRequest, cancel: &CancellationToken) -> Result<HttpResponse, HostError> {
        panic!("unexpected host call: fetch")
    }
    fn fetch_stream(&self, request: HttpRequest, cancel: &CancellationToken) -> Result<HttpStreamHead, HostError> {
        panic!("unexpected host call: fetch_stream")
    }
    fn http_stream_read(
        &self,
        id: u64,
        max: usize,
        timeout: Duration,
        cancel: &CancellationToken,
    ) -> Result<(Vec<u8>, bool), HostError> {
        panic!("unexpected host call: http_stream_read")
    }
    fn http_stream_close(&self, id: u64) {
        panic!("unexpected host call: http_stream_close")
    }
    fn websocket_connect(
        &self,
        root: &Path,
        request: ide_plugin::WebSocketRequest,
        timeout: Duration,
    ) -> Result<u64, HostError> {
        panic!("unexpected host call: websocket_connect")
    }
    fn websocket_send(&self, connection: u64, bytes: Vec<u8>) -> Result<(), HostError> {
        panic!("unexpected host call: websocket_send")
    }
    fn websocket_drain(&self, connection: u64, limit: usize) -> Result<ide_plugin::WebSocketBatch, HostError> {
        panic!("unexpected host call: websocket_drain")
    }
    fn websocket_close(&self, connection: u64) {
        panic!("unexpected host call: websocket_close")
    }
    fn net_ask(
        &self,
        subject: &ide_extension::ledger::Subject,
        client: Option<&str>,
        host: &str,
        cancel: &CancellationToken,
    ) -> Result<Option<bool>, HostError> {
        panic!("unexpected host call: net_ask")
    }
    fn secret_is_set(&self, name: &str) -> bool {
        false
    }
    fn secret_set(&self, name: &str, value: Option<&str>) -> Result<(), HostError> {
        panic!("unexpected host call: secret_set")
    }
    fn begin_loopback(&self, client: &str, path: &str) -> Result<(u64, String), HostError> {
        panic!("unexpected host call: begin_loopback")
    }
    fn begin_loopback_port(&self, client: &str, path: &str, port: u16) -> Result<(u64, String), HostError> {
        panic!("unexpected host call: begin_loopback_port")
    }
    fn wait_loopback(
        &self,
        client: &str,
        id: u64,
        timeout: Duration,
        cancel: &CancellationToken,
    ) -> Result<Option<String>, HostError> {
        panic!("unexpected host call: wait_loopback")
    }
    fn close_loopback(&self, id: u64) {
        panic!("unexpected host call: close_loopback")
    }
    fn ipc_connect(&self, name: &str, cancel: &CancellationToken, timeout: Duration) -> Result<u64, HostError> {
        panic!("unexpected host call: ipc_connect")
    }
    fn ipc_write(
        &self,
        id: u64,
        bytes: Vec<u8>,
        cancel: &CancellationToken,
        timeout: Duration,
    ) -> Result<(), HostError> {
        panic!("unexpected host call: ipc_write")
    }
    fn ipc_read(
        &self,
        id: u64,
        max: usize,
        timeout: Duration,
        cancel: &CancellationToken,
    ) -> Result<Vec<u8>, HostError> {
        panic!("unexpected host call: ipc_read")
    }
    fn ipc_close(&self, id: u64) {
        panic!("unexpected host call: ipc_close")
    }
    fn run_process(
        &self,
        cmd: ProcessCommand,
        cwd: Option<&Path>,
        stdin: Option<String>,
        cancel: &CancellationToken,
        timeout: Duration,
    ) -> Result<ProcessOutput, HostError> {
        panic!("unexpected host call: run_process")
    }
    fn run_process_with_options(
        &self,
        cmd: ProcessCommand,
        cwd: Option<&Path>,
        stdin: Option<String>,
        cancel: &CancellationToken,
        timeout: Duration,
        options: Option<ide_plugin::ProcessOptions>,
    ) -> Result<ProcessOutput, HostError> {
        panic!("unexpected host call: run_process_with_options")
    }
    fn subscribe(&self, kind: EventKind) {
        panic!("unexpected host call: subscribe")
    }
    fn subscribe_paths_with_options(
        &self,
        kind: &str,
        globs: Vec<String>,
        debounce_ms: Option<u32>,
    ) -> Result<(), HostError> {
        panic!("unexpected host call: subscribe_paths_with_options")
    }
    fn project_generation(&self, root: &Path) -> Result<u64, HostError> {
        self.generation(root)
    }
    fn unsubscribe(&self, kind: &str) {
        panic!("unexpected host call: unsubscribe")
    }
    fn start_process(&self, cmd: ProcessCommand, cwd: Option<&Path>, client: Option<&str>) -> Result<u64, HostError> {
        panic!("unexpected host call: start_process")
    }
    fn start_process_stream(
        &self,
        cmd: ProcessCommand,
        cwd: Option<&Path>,
        client: Option<&str>,
        options: Option<ide_plugin::ProcessOptions>,
    ) -> Result<u64, HostError> {
        panic!("unexpected host call: start_process_stream")
    }
    fn poll_process(&self, id: u64, max: usize) -> Result<ProcessChunk, HostError> {
        panic!("unexpected host call: poll_process")
    }
    fn write_process(
        &self,
        id: u64,
        text: &str,
        cancel: &CancellationToken,
        timeout: Duration,
    ) -> Result<(), HostError> {
        panic!("unexpected host call: write_process")
    }
    fn close_process_stdin(&self, id: u64) -> Result<(), HostError> {
        panic!("unexpected host call: close_process_stdin")
    }
    fn kill_process(&self, id: u64) -> Result<(), HostError> {
        panic!("unexpected host call: kill_process")
    }
    fn release_process(&self, id: u64) {
        panic!("unexpected host call: release_process")
    }
    fn wait_process(
        &self,
        id: u64,
        max: usize,
        timeout: Duration,
        cancel: &CancellationToken,
    ) -> Result<ProcessChunk, HostError> {
        panic!("unexpected host call: wait_process")
    }
    fn task_begin(&self, client: Option<&str>, title: String, cancellable: bool, cancel: CancellationToken) -> u64 {
        panic!("unexpected host call: task_begin")
    }
    fn task_report(&self, id: u64, done: u32, total: Option<u32>, message: Option<String>) {
        panic!("unexpected host call: task_report")
    }
    fn task_cancelled(&self, id: u64) -> bool {
        panic!("unexpected host call: task_cancelled")
    }
    fn task_end(&self, id: u64) {
        panic!("unexpected host call: task_end")
    }
    fn refresh_view(&self, view: &str) {
        panic!("unexpected host call: refresh_view")
    }
    fn refresh_project_view(
        &self,
        client: Option<&str>,
        root: Option<&Path>,
        view: &str,
        directory: Option<String>,
    ) -> Result<(), HostError> {
        panic!("unexpected host call: refresh_project_view")
    }
    fn select_in_project_view(&self, client: &str, view: &str, path: String, focus: bool) -> Result<(), HostError> {
        panic!("unexpected host call: select_in_project_view")
    }
    fn post_view_message(&self, client: Option<&str>, view: &str, message: String) -> Result<(), HostError> {
        panic!("unexpected host call: post_view_message")
    }
    fn open_terminal(
        &self,
        client: Option<&str>,
        title: String,
        program: &str,
        args: Vec<String>,
        cwd: Option<&Path>,
    ) -> Result<(), HostError> {
        panic!("unexpected host call: open_terminal")
    }
    fn open_location(&self, client: Option<&str>, path: &Path, line: u32, column: u32) -> Result<(), HostError> {
        panic!("unexpected host call: open_location")
    }
    fn open_log_tab(&self, client: &str, key: String, title: String, log: ServiceLog) -> Result<(), HostError> {
        panic!("unexpected host call: open_log_tab")
    }
    fn open_web_tab(&self, client: &str, tab: ide_plugin::WebTab) -> Result<(), HostError> {
        panic!("unexpected host call: open_web_tab")
    }
    fn update_web_tab(
        &self,
        client: Option<&str>,
        tab_id: &str,
        key: &str,
        patch: ide_plugin::WebTabPatch,
    ) -> Result<(), HostError> {
        panic!("unexpected host call: update_web_tab")
    }
    fn close_web_tab(&self, client: &str, tab_id: &str, key: &str) -> Result<(), HostError> {
        panic!("unexpected host call: close_web_tab")
    }
    fn post_tab_message(
        &self,
        client: Option<&str>,
        tab_id: &str,
        key: &str,
        message: String,
    ) -> Result<(), HostError> {
        panic!("unexpected host call: post_tab_message")
    }
    fn locale(&self) -> String {
        "en-US".into()
    }
    fn setting(&self, root: Option<&Path>, key: &str) -> Option<String> {
        None
    }
    fn read_text_file(&self, real: &Path, max: usize) -> Result<String, HostError> {
        let text = std::fs::read_to_string(real).map_err(|e| HostError::Failed(e.to_string()))?;
        if text.len() > max {
            return Err(HostError::Invalid("file too large".into()));
        }
        Ok(text)
    }
    fn plugin_dir(&self) -> Result<PathBuf, HostError> {
        Ok(self.private.clone())
    }
    fn install_dir(&self) -> Result<PathBuf, HostError> {
        Ok(self.package.clone())
    }
    fn write_text_file(&self, real: &Path, text: &str) -> Result<(), HostError> {
        panic!("unexpected host call: write_text_file")
    }
    fn write_bytes_file(&self, real: &Path, bytes: &[u8]) -> Result<(), HostError> {
        panic!("unexpected host call: write_bytes_file")
    }
}
