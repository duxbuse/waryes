param(
  [string]$ScriptPath = (Join-Path $PSScriptRoot 'afk-ralph.ps1')
)

$content = Get-Content -LiteralPath $ScriptPath -Raw
$failures = @()

if ($content -notmatch 'local issue files') {
  $failures += 'Implementation prompt must require Ralph to read local issue files before deciding completion.'
}

if ($content -notmatch 'Write-AuditRejectionHandoff') {
  $failures += 'Audit rejection must have a wrapper-owned issue handoff writer.'
}

if ($content -notmatch '<failed_issue>' -or $content -notmatch '<audit_comment>') {
  $failures += 'Audit prompt must require structured failed issue and audit comment tags.'
}

if ($content -notmatch 'Add-Content\s+-LiteralPath\s+\$issuePath') {
  $failures += 'Audit handoff must append the structured comment to the failed issue file.'
}

if ($content -notmatch '<promise>ISSUE_COMPLETE</promise>' -or $content -notmatch '<completed_issue>') {
  $failures += 'Implementation prompt must support issue-level completion with a completed issue path.'
}

if ($content -notmatch 'issue completion auditor' -or $content -notmatch '<promise>ISSUE_VALIDATED</promise>') {
  $failures += 'Wrapper must run an issue-level audit before continuing after an issue is completed.'
}

if ($content -notmatch '<breakdown_required>' -or $content -notmatch 'Invoke-IssueBreakdownIfRequested') {
  $failures += 'Audit rejection must be able to request an automated issue breakdown.'
}

if ($content -notmatch 'issue breakdown planner' -or $content -notmatch '<promise>BREAKDOWN_COMPLETE</promise>') {
  $failures += 'Wrapper must run a breakdown-only planning pass when an audit requests a split.'
}

if ($content -match '\[string\]\$CommitMessage') {
  $failures += 'Wrapper should auto-generate commit messages instead of exposing a CommitMessage parameter.'
}

if ($content -notmatch 'function Get-CommitMessage' -or $content -notmatch 'Commit-ValidatedChanges -Root \$repoRoot -PrdPath \$resolvedPrdPath') {
  $failures += 'Wrapper must generate its own commit message before running the validation commit.'
}

if ($content -match 'Split-Path -Leaf \(Split-Path -LiteralPath \$PrdPath -Parent\)') {
  $failures += 'Commit message helper must not nest Split-Path -LiteralPath -Parent because it is ambiguous in PowerShell.'
}

if ($content -notmatch '\[System\.IO\.Path\]::GetDirectoryName' -or $content -notmatch '\[System\.IO\.Path\]::GetFileName') {
  $failures += 'Commit message helper must derive the PRD slug using .NET path helpers.'
}

if ($content -match 'Issue complete after \$i iteration\(s\)\..*?exit 0') {
  $failures += 'Issue-only completion on the final iteration must not exit 0 because PRD work remains.'
}

if ($content -notmatch 'AFK Ralph partial issue progress' -or $content -notmatch 'Validated issue progress exhausted the configured iteration budget') {
  $failures += 'Wrapper must report validated issue-only progress as partial progress when iterations are exhausted.'
}

if ($content -notmatch 'Audit rejected issue completion after the final iteration' -or $content -notmatch 'Issue audit rejected completion. Continuing to next iteration with audit handoff comments.') {
  $failures += 'Issue audit rejection must continue while iterations remain and only fail after the final iteration.'
}

if ($content -notmatch 'Audit rejected PRD completion after the final iteration' -or $content -notmatch 'PRD audit rejected completion. Continuing to next iteration with audit handoff comments.') {
  $failures += 'PRD audit rejection must continue while iterations remain and only fail after the final iteration.'
}

if ($content -notmatch 'Last Ralph Final Response') {
  $failures += 'No-proof reports must include the last unrecognized Ralph response.'
}

if ($content -notmatch 'repoFullPathWithSeparator' -or $content -notmatch 'StartsWith\(\$repoFullPathWithSeparator') {
  $failures += 'Repo path resolution must compare against a normalized repo root with a trailing separator.'
}

if ($content -match 'Invoke-Expression') {
  $failures += 'Verification commands must not use Invoke-Expression.'
}

if ($content -notmatch 'Command Output' -or $content -notmatch 'Command Error') {
  $failures += 'Verification failure reports must include captured stdout and stderr.'
}

if ($content -match 'CommandTimeoutSeconds') {
  $failures += 'Wrapper should rely on idle-output timeout instead of exposing a wall-clock CommandTimeoutSeconds.'
}

if ($content -notmatch 'function Invoke-ProcessWithIdleTimeout') {
  $failures += 'Wrapper must run spawned commands through an idle-timeout-aware helper.'
}

if ($content -notmatch '\.WaitForExit\(1000\)' -or $content -match '\$deadline = ') {
  $failures += 'Spawned commands must wait in one-second polling intervals without a wall-clock deadline.'
}

if ($content -notmatch 'UseShellExecute = \$false') {
  $failures += 'Spawned commands must use ProcessStartInfo without shell execution so output can be captured safely.'
}

if ($content -notmatch 'Stop-ProcessTree') {
  $failures += 'Idle-timed-out commands must stop the launched process tree.'
}

if ($content -notmatch 'TimedOut' -or $content -notmatch 'AFK Ralph command idle timeout') {
  $failures += 'Idle-timeout failures must be reported explicitly instead of looking like ordinary command failures.'
}

if ($content -notmatch 'CommandHeartbeatSeconds') {
  $failures += 'Wrapper must expose a command heartbeat interval so long waits are visible.'
}

if ($content -notmatch 'CommandIdleTimeoutSeconds') {
  $failures += 'Wrapper must expose an idle-output timeout for stuck child commands.'
}

if ($content -notmatch 'AFK Ralph command policy failure') {
  $failures += 'Wrapper must report policy/read-only nested Codex failures explicitly.'
}

if ($content -match 'if \(\$[^\r\n]+\.FailedFast\)\s*\{\s*Exit-CommandCancellation') {
  $failures += 'Policy fail-fast branches must use Exit-CommandPolicyFailure, not the Ctrl+C cancellation reporter.'
}

if ($content -notmatch '\[string\]\$CodexSandboxMode') {
  $failures += 'Wrapper must expose CodexSandboxMode as an optional override instead of hardcoding workspace-write.'
}

if ($content -match 'codex exec --sandbox workspace-write') {
  $failures += 'Wrapper must not hardcode --sandbox workspace-write because Windows Codex exec downgrades that mode to read-only.'
}

if ($content -notmatch 'sandbox: read-only' -or $content -notmatch 'blocked by policy') {
  $failures += 'Wrapper must fail fast on nested Codex read-only sandbox or policy-blocked command output.'
}

if ($content -notmatch 'Keep shell commands on one physical line') {
  $failures += 'Implementation prompt must forbid multiline shell commands because they can trigger nested command policy blocks.'
}

if ($content -notmatch 'function Test-IgnorableBlockedPolicyLine' -or $content -notmatch 'Get-Content.*MEMORY' -or $content -notmatch 'Get-ChildItem.*extensions' -or $content -notmatch 'raw_memories\.md') {
  $failures += 'Wrapper must ignore automatic nested memory-discovery policy blocks while still failing fast on real policy blocks.'
}

if ($content -notmatch '\^\\s\*sandbox:\\s\*read-only\\s\*\$') {
  $failures += 'Read-only sandbox fail-fast detection must match the Codex header line, not echoed prompt text.'
}

if ($content -match 'BeginErrorReadLine' -or $content -match 'BeginOutputReadLine') {
  $failures += 'Wrapper must not use async DataReceived event handlers because they make Windows PowerShell exit with code 2 in this terminal path.'
}

if ($content -notmatch 'Read-AfkRalphProcessOutputFile') {
  $failures += 'Wrapper must poll redirected output files while commands run so fail-fast detection can work without async event handlers.'
}

if ($content -notmatch 'CancelKeyPress') {
  $failures += 'Wrapper must handle Ctrl+C through Console.CancelKeyPress.'
}

if ($content -notmatch 'TreatControlCAsInput') {
  $failures += 'Wrapper must also poll Ctrl+C as console input while waiting on child processes.'
}

if ($content -notmatch 'Test-AfkRalphCancellationInput') {
  $failures += 'Wrapper must check for Ctrl+C input during command waits.'
}

if ($content -notmatch 'AfkRalphActiveProcessId') {
  $failures += 'Wrapper must track the active child process so Ctrl+C can stop it.'
}

if ($content -notmatch 'AFK Ralph command cancellation') {
  $failures += 'Wrapper must report user cancellation explicitly.'
}

if ($content -notmatch 'function Exit-ControlledCommandFailure' -or $content -notmatch '\.Canceled' -or $content -notmatch 'Exit-CommandCancellation') {
  $failures += 'Idle timeout, policy, and Ctrl+C process outcomes must be routed through one explicit helper.'
}

if ($content -notmatch 'ExitOnIdleTimeout\s+\$false' -or $content -notmatch 'Implementation iteration idle timed out\. Continuing to next iteration\.') {
  $failures += 'Implementation-agent idle timeout must end only the current iteration and continue when iteration budget remains.'
}

if ($content -notmatch 'New-ControlledProcessResult' -or $content -notmatch '-ExitCode 130') {
  $failures += 'Cancelled commands must return exit code 130.'
}
if ($content -notmatch 'Write-Host "Running \$Label' -or $content -notmatch 'Write-Host "Waiting on \$Label') {
  $failures += 'Wrapper must print heartbeat messages directly to the terminal while a command is still running.'
}

if ($content -match 'timeout in') {
  $failures += 'Heartbeat output should report idle duration, not remaining wall-clock timeout.'
}
if ($content -match 'Start-Process[^\r\n]*\s-Wait') {

  $failures += 'Wrapper must not use unbounded Start-Process -Wait for commands that can hang.'
}
if ($content -notmatch 'Restore-EnvironmentVariable' -or $content -notmatch 'finally\s*\{[\s\S]*Restore-EnvironmentVariable') {
  $failures += 'Temporary Codex/OpenAI credential removal must be restored in a finally block.'
}

if ($failures.Count -gt 0) {
  $failures | ForEach-Object { Write-Error $_ }
  exit 1
}

Write-Output 'AFK Ralph loop safeguards are present.'
