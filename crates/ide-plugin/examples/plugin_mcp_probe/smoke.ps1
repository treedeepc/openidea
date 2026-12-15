[CmdletBinding()]
param(
    [Parameter(Mandatory=$true)][string]$PluginDir,
    [Parameter(Mandatory=$true)][string]$Wasm,
    [string]$Executable,
    [string]$OutputDir
)
$ErrorActionPreference = 'Stop'
if (-not $Executable) {
    $Executable = Join-Path $PSScriptRoot '..\..\..\..\target\debug\examples\plugin_mcp_probe.exe'
}
$script:rpcId = 0
$script:responses = [System.Collections.Generic.List[object]]::new()
$script:checks = [System.Collections.Generic.List[string]]::new()
if (-not $OutputDir) {
    $OutputDir = Join-Path (Split-Path (Split-Path (Resolve-Path $Executable))) ('atlas-mcp-smoke-' + [guid]::NewGuid().ToString('N'))
}
if (Test-Path $OutputDir) { throw 'OutputDir must be new so this probe never replaces an earlier fixture.' }
$null = New-Item -ItemType Directory -Path $OutputDir
$fixture = Join-Path $OutputDir 'project'
$member = Join-Path $OutputDir 'member'
$null = New-Item -ItemType Directory -Path (Join-Path $fixture 'src'),(Join-Path $fixture 'spare'),(Join-Path $fixture 'target'),$member
$utf8 = [System.Text.UTF8Encoding]::new($false)
function Write-Fixture([string]$Relative, [string]$Text) {
    [System.IO.File]::WriteAllText((Join-Path $fixture $Relative), $Text, $utf8)
}
$originalLib = @'
pub mod worker;

pub fn entry() -> u32 {
    helper() + worker::leaf()
}

pub fn helper() -> u32 {
    1
}
'@
Write-Fixture 'Cargo.toml' @'
[package]
name = "atlas-mcp-probe"
version = "0.1.0"
edition = "2024"
'@
Write-Fixture 'src\lib.rs' $originalLib
Write-Fixture 'src\worker.rs' "pub fn leaf() -> u32 { 2 }"
Write-Fixture 'src\workflow.py' @'
def py_entry():
    return py_helper()

def py_helper():
    return 3
'@
$unicodeName = ([char]0x8BFB).ToString() + ([char]0x53D6).ToString()
[System.IO.File]::AppendAllText((Join-Path $fixture 'src\workflow.py'),("`n`ndef " + $unicodeName + "():`n    return 4`n"),$utf8)
Write-Fixture 'spare\extra.rs' 'pub fn not_selected() {}'
Write-Fixture 'target\ignored.rs' 'pub fn excluded_build_output() {}'
Write-Fixture '.env.rs' 'pub fn sensitive_fixture_marker() {}'
$pressureSource = [System.Text.StringBuilder]::new()
for ($probeIndex = 0; $probeIndex -lt 1000; $probeIndex += 1) {
    $probeName = 'pressure_' + $probeIndex.ToString('D4')
    $probeBody = if ($probeIndex -lt 999) { 'pressure_' + ($probeIndex + 1).ToString('D4') + '()' } else { '1' }
    $null = $pressureSource.AppendLine('pub fn ' + $probeName + '() -> u32 { ' + $probeBody + ' }')
}
Write-Fixture 'src\pressure.rs' $pressureSource.ToString()
[System.IO.File]::WriteAllText((Join-Path $member 'foreign.rs'), 'pub fn foreign_project_marker() {}', $utf8)
$junction = Join-Path $fixture 'attached'
$null = & cmd /c mklink /J $junction $member
if ($LASTEXITCODE -ne 0) { throw 'Cannot create fixture junction.' }
$discoveryPath = Join-Path $OutputDir 'server.json'
$reportPath = Join-Path $OutputDir 'report.json'
$stdoutPath = Join-Path $OutputDir 'server.stdout.log'
$stderrPath = Join-Path $OutputDir 'server.stderr.log'
$report = [ordered]@{
    success=$false; startedAt=[DateTime]::UtcNow.ToString('o')
    pluginDir=$PluginDir; wasm=$Wasm; fixture=$fixture
    wasmSha256=(Get-FileHash $Wasm -Algorithm SHA256).Hash.ToLowerInvariant()
    checks=$script:checks; responses=$script:responses
    note='Real ide-plugin Wasm runtime and ide-mcp HTTP transport with a filesystem fixture. User GUI and installed plugin are not modified.'
}
$process = $null
function Assert-Probe([bool]$Condition, [string]$Name) {
    if (-not $Condition) { throw "Assertion failed: $Name" }
    $script:checks.Add($Name)
}
function Send-Rpc([string]$Method, [hashtable]$Parameters) {
    $script:rpcId += 1
    $request = [ordered]@{jsonrpc='2.0';id=$script:rpcId;method=$Method;params=$Parameters}
    $watch = [System.Diagnostics.Stopwatch]::StartNew()
    # Windows PowerShell 5 otherwise decodes JSON without a charset as Latin-1.
    $payload = [System.Text.Encoding]::UTF8.GetBytes(($request | ConvertTo-Json -Depth 64 -Compress))
    $http = Invoke-WebRequest -UseBasicParsing -Uri $script:uri -Method Post -Headers $script:headers -ContentType 'application/json; charset=utf-8' -Body $payload -TimeoutSec 20
    $response = [System.Text.Encoding]::UTF8.GetString($http.RawContentStream.ToArray()) | ConvertFrom-Json
    $watch.Stop()
    $script:responses.Add([ordered]@{request=$request;durationMs=$watch.Elapsed.TotalMilliseconds;response=$response})
    return $response
}
function Call-Tool([string]$Name, [hashtable]$Arguments) {
    $reply = Send-Rpc 'tools/call' @{name=('treedeep_atlas__' + $Name);arguments=$Arguments}
    if ($reply.error -or $reply.result.isError) { throw ("Tool failed: " + $Name + ' ' + ($reply | ConvertTo-Json -Depth 20 -Compress)) }
    if ($reply.result.structuredContent) { return $reply.result.structuredContent }
    return ($reply.result.content[0].text | ConvertFrom-Json)
}
function Expect-ToolError([string]$Name, [hashtable]$Arguments, [string]$Contains, [string]$Check) {
    $reply = Send-Rpc 'tools/call' @{name=('treedeep_atlas__' + $Name);arguments=$Arguments}
    $text = $reply | ConvertTo-Json -Depth 40 -Compress
    Assert-Probe ([bool]($reply.error -or $reply.result.isError)) $Check
    if ($Contains) { Assert-Probe ($text.Contains($Contains)) ($Check + ' code') }
}
try {
    $arguments = @($PluginDir,$Wasm,$fixture,$discoveryPath) | ForEach-Object { '"' + $_ + '"' }
    $process = Start-Process -FilePath $Executable -ArgumentList $arguments -PassThru -NoNewWindow -RedirectStandardOutput $stdoutPath -RedirectStandardError $stderrPath
    $wait = [System.Diagnostics.Stopwatch]::StartNew()
    while (-not (Test-Path $discoveryPath)) {
        if ($process.HasExited) { throw "Probe server exited before ready; inspect server.stderr.log." }
        if ($wait.Elapsed.TotalSeconds -gt 180) { throw 'Probe startup exceeded 180 seconds.' }
        Start-Sleep -Milliseconds 200
    }
    $connection = Get-Content -Raw $discoveryPath | ConvertFrom-Json
    $script:uri = 'http://127.0.0.1:' + $connection.port + '/mcp'
    $script:headers = @{Authorization=('Bearer ' + $connection.token);'X-OpenIDEA-Project'=$fixture}
    $unauthorizedStatus = 0
    try {
        $null = Invoke-WebRequest -UseBasicParsing -Uri $script:uri -Method Post -ContentType 'application/json' -Body '{"jsonrpc":"2.0","id":0,"method":"tools/list"}' -TimeoutSec 10
    } catch {
        if ($_.Exception.Response) { $unauthorizedStatus = [int]$_.Exception.Response.StatusCode } else { throw }
    }
    Assert-Probe ($unauthorizedStatus -eq 401) 'HTTP transport requires bearer authentication'
    $initialized = Send-Rpc 'initialize' @{protocolVersion='2025-06-18';capabilities=@{};clientInfo=@{name='atlas-external-smoke';version='1.0'}}
    Assert-Probe ($initialized.result.protocolVersion -eq '2025-06-18') 'MCP initialize protocol'
    $listed = Send-Rpc 'tools/list' @{}
    foreach ($name in @('atlas_status','atlas_analyze_file','atlas_query','atlas_get_callers','atlas_get_callees')) {
        Assert-Probe (@($listed.result.tools | Where-Object name -eq ('treedeep_atlas__' + $name)).Count -eq 1) ('discover ' + $name)
    }
    Assert-Probe (@($listed.result.tools | Where-Object { -not $_.annotations.readOnlyHint }).Count -eq 0) 'probe exposes only read-only tools'
    $status = Call-Tool 'atlas_status' @{}
    $projectId = [string]$status.projectId
    Assert-Probe (-not [string]::IsNullOrEmpty($projectId)) 'automatic project identity'
    Assert-Probe ($status.sourceKind -eq 'disk' -and $status.readOnly) 'disk-source and read-only declaration'
    Assert-Probe ($status.coverage.complete -eq $false -and $status.coverage.totalFilesExact -eq $false) 'incomplete coverage never implies absence'
    $cold = Call-Tool 'atlas_query' @{projectId=$projectId;query='entry';exact=$true}
    Assert-Probe (@($cold.nodes).Count -eq 0 -and -not $cold.coverage.complete) 'cold query is explicitly incomplete'
    $diskHash = (Get-FileHash (Join-Path $fixture 'src\lib.rs') -Algorithm SHA256).Hash
    $first = Call-Tool 'atlas_analyze_file' @{projectId=$projectId;path='src/lib.rs';limit=100}
    Assert-Probe (@($first.nodes | Where-Object name -eq 'entry').Count -eq 1) 'active Rust file analysis'
    Assert-Probe (@($first.nodes | Where-Object name -eq 'unsaved_buffer_only').Count -eq 0) 'unsaved editor fixture does not override disk bytes'
    $second = Call-Tool 'atlas_analyze_file' @{projectId=$projectId;path='src/worker.rs';limit=100}
    Assert-Probe (@($second.nodes | Where-Object name -eq 'leaf').Count -eq 1) 'second Rust file analysis'
    $python = Call-Tool 'atlas_analyze_file' @{projectId=$projectId;path='src/workflow.py';limit=100}
    Assert-Probe (@($python.nodes | Where-Object name -eq 'py_entry').Count -eq 1) 'Python file analysis'
    Assert-Probe (@($python.nodes | Where-Object name -eq $unicodeName).Count -eq 1) 'UTF-8 symbol survives Wasm and HTTP response decoding'
    $entryQuery = Call-Tool 'atlas_query' @{projectId=$projectId;query='entry';exact=$true;kind='function';language='rust';scope='src';limit=100}
    $entry = @($entryQuery.nodes | Where-Object name -eq 'entry')[0]
    Assert-Probe ($null -ne $entry) 'kind language directory exact query filters'
    $helperQuery = Call-Tool 'atlas_query' @{projectId=$projectId;query='helper';exact=$true;limit=100}
    $helper = @($helperQuery.nodes | Where-Object name -eq 'helper')[0]
    Assert-Probe ($null -ne $helper) 'helper symbol discovered'
    $callees = Call-Tool 'atlas_get_callees' @{projectId=$projectId;nodeId=$entry.id;limit=100}
    Assert-Probe (@($callees.edges | Where-Object { $_.from -eq $entry.id -and $_.to -eq $helper.id }).Count -gt 0) 'direct callees direction'
    $callers = Call-Tool 'atlas_get_callers' @{projectId=$projectId;nodeId=$helper.id;limit=100}
    Assert-Probe (@($callers.edges | Where-Object { $_.from -eq $entry.id -and $_.to -eq $helper.id }).Count -gt 0) 'direct callers direction'
    Assert-Probe (@($callers.edges | Where-Object { $_.source -and $_.citation -and $_.confidence }).Count -gt 0) 'call relation source evidence and confidence'
    $cached = Call-Tool 'atlas_query' @{projectId=$projectId;query='helper';exact=$true}
    Assert-Probe ([bool]$cached.cacheHit) 'unchanged disk inputs reuse private snapshot'
    Assert-Probe ((Get-FileHash (Join-Path $fixture 'src\lib.rs') -Algorithm SHA256).Hash -eq $diskHash) 'read tools preserve disk source'
    Assert-Probe (-not (Test-Path (Join-Path $fixture '.atlas'))) 'read tools create no Atlas archive'
    $pinned = [string]$cached.snapshotId
    Write-Fixture 'src\lib.rs' ($originalLib.Replace('    1','    9'))
    $changed = Call-Tool 'atlas_status' @{projectId=$projectId}
    Assert-Probe ([bool]$changed.stale -and -not $changed.currentSnapshotValid) 'status reports changed disk without silently claiming fresh cache'
    Expect-ToolError 'atlas_query' @{projectId=$projectId;snapshotId=$pinned;query='helper'} 'STALE_SOURCE' 'pinned snapshot refuses changed source'
    $fresh = Call-Tool 'atlas_query' @{projectId=$projectId;query='helper';exact=$true}
    Assert-Probe ($fresh.snapshotId -ne $pinned -and -not $fresh.stale) 'unpinned query reparses changed disk'
    Expect-ToolError 'atlas_query' @{projectId=$projectId;snapshotId=$pinned;query='helper'} 'STALE_SNAPSHOT' 'old snapshot identity is rejected'
    Expect-ToolError 'atlas_status' @{projectId='wrong-project'} 'PROJECT_MISMATCH' 'wrong project identity is rejected'
    Expect-ToolError 'atlas_status' @{projectPath=$member} '' 'HTTP projectPath cannot route to an unregistered project'
    Expect-ToolError 'atlas_analyze_file' @{projectId=$projectId;path='../member/foreign.rs'} '' 'parent traversal is rejected'
    Expect-ToolError 'atlas_analyze_file' @{projectId=$projectId;path=(Join-Path $member 'foreign.rs')} '' 'absolute outside path is rejected'
    Expect-ToolError 'atlas_analyze_file' @{projectId=$projectId;path='attached/foreign.rs'} '' 'junction into another project is rejected'
    Expect-ToolError 'atlas_analyze_file' @{projectId=$projectId;path='.env.rs'} 'SENSITIVE_PATH' 'sensitive path is rejected'
    Expect-ToolError 'atlas_analyze_file' @{projectId=$projectId;path='target/ignored.rs'} 'FILE_EXCLUDED' 'project exclude is enforced'
    Expect-ToolError 'atlas_query' @{projectId=$projectId;query='helper';limit=0} '' 'host schema rejects invalid pagination'
    $after = Call-Tool 'atlas_query' @{projectId=$projectId;query='foreign_project_marker';exact=$true}
    Assert-Probe (@($after.nodes).Count -eq 0) 'external project content absent after rejected reads'
    $pressure = Call-Tool 'atlas_analyze_file' @{projectId=$projectId;path='src/pressure.rs';resetScope=$true;limit=100}
    Assert-Probe ($pressure.total -ge 1000) '1000-function Rust pressure case completes within ordinary Wasm limits'
    Assert-Probe ($pressure.truncated -and @($pressure.nodes).Count -eq 100) 'pressure result respects pagination'
    $pressureQuery = Call-Tool 'atlas_query' @{projectId=$projectId;query='pressure_0000';exact=$true}
    Assert-Probe (@($pressureQuery.nodes | Where-Object name -eq 'pressure_0000').Count -eq 1) 'pressure snapshot remains queryable'
    $report.pressure = [ordered]@{functions=1000;sourceBytes=(Get-Item (Join-Path $fixture 'src\pressure.rs')).Length;totalNodes=$pressure.total;totalEdges=$pressure.totalEdges;fuelLimit=5000000000;wallLimitMs=5000;memoryLimitBytes=268435456;exactFuelConsumed='not exposed by Runtime public API'}
    Assert-Probe (-not (Test-Path (Join-Path $fixture '.atlas'))) 'all calls leave persistent archive absent'
    $report.success = $true
} catch {
    $report.error = $_.Exception.Message
    Write-Output ('Probe failed: ' + $report.error)
} finally {
    if ($process -and -not $process.HasExited) {
        [System.IO.File]::WriteAllText([System.IO.Path]::ChangeExtension($discoveryPath,'.stop'),'stop',$utf8)
        if (-not $process.WaitForExit(5000)) { $process.Kill(); $process.WaitForExit() }
    }
    $report.finishedAt = [DateTime]::UtcNow.ToString('o')
    [System.IO.File]::WriteAllText($reportPath,($report | ConvertTo-Json -Depth 80),$utf8)
    Write-Output ([ordered]@{success=$report.success;checks=$script:checks.Count;requests=$script:responses.Count;report=$reportPath;stdout=$stdoutPath;stderr=$stderrPath} | ConvertTo-Json -Compress)
}
if (-not $report.success) { exit 1 }
