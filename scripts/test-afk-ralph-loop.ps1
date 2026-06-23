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

if ($failures.Count -gt 0) {
  $failures | ForEach-Object { Write-Error $_ }
  exit 1
}

Write-Output 'AFK Ralph loop safeguards are present.'
