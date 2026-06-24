param(
  [Parameter(Mandatory = $true)]
  [string]$PrdPath,
  [string]$ProgressPath = 'progress.txt',
  [int]$Iterations = 10,
  [string[]]$VerifyCommands = @(
    'bun run typecheck',
    'bun run test'
  ),
  [bool]$LlmReview = $true,
  [bool]$CommitOnValidated = $true
)

if ($Iterations -lt 1) {
  throw 'Iterations must be at least 1.'
}
$runStartedAt = Get-Date
$repoRoot = Split-Path $PSScriptRoot -Parent
$resolvedPrdPath = Resolve-Path -LiteralPath (Join-Path $repoRoot $PrdPath) -ErrorAction Stop
$prdDirectory = Split-Path $resolvedPrdPath -Parent
$resolvedProgressPath = Join-Path $prdDirectory $ProgressPath
if (-not (Test-Path -LiteralPath $resolvedProgressPath)) {
  New-Item -ItemType File -Path $resolvedProgressPath -Force | Out-Null
}

function Get-RelativePath {
  param(
    [string]$BasePath,
    [string]$TargetPath
  )

  $baseFullPath = [System.IO.Path]::GetFullPath($BasePath)
  if (-not $baseFullPath.EndsWith([System.IO.Path]::DirectorySeparatorChar)) {
    $baseFullPath += [System.IO.Path]::DirectorySeparatorChar
  }

  $baseUri = [System.Uri]::new($baseFullPath)
  $targetUri = [System.Uri]::new([System.IO.Path]::GetFullPath($TargetPath))
  $relativeUri = $baseUri.MakeRelativeUri($targetUri)
  $relativePath = [System.Uri]::UnescapeDataString($relativeUri.ToString()).Replace('/', [System.IO.Path]::DirectorySeparatorChar)

  if ([string]::IsNullOrWhiteSpace($relativePath)) {
    return '.'
  }

  return $relativePath
}

function Get-CommitMessage {
  param([string]$PrdPath)

  $fullPath = [System.IO.Path]::GetFullPath($PrdPath)
  $prdDirectory = [System.IO.Path]::GetDirectoryName($fullPath)
  $prdName = [System.IO.Path]::GetFileName($prdDirectory)
  if ([string]::IsNullOrWhiteSpace($prdName)) {
    $prdName = 'afk-ralph'
  }

  return "chore: update $prdName via AFK Ralph"
}

$relativeProgressPath = Get-RelativePath -BasePath $repoRoot -TargetPath $resolvedProgressPath

function Write-TotalRuntime {
  param([datetime]$StartedAt)

  $elapsed = (Get-Date) - $StartedAt
  Write-Output ("Total runtime: {0:hh\:mm\:ss}" -f $elapsed)
}

function Commit-ValidatedChanges {
  param(
    [string]$Root,
    [string]$PrdPath
  )

  if (-not $CommitOnValidated) {
    return
  }

  Push-Location $Root
  try {
    $status = git status --porcelain
    if (-not $status) {
      Write-Output 'No changes to commit after validation.'
      return
    }

    git add -A
    if ($LASTEXITCODE -ne 0) {
      throw 'git add failed after validation.'
    }

    $message = Get-CommitMessage -PrdPath $PrdPath
    git commit -m $message
    if ($LASTEXITCODE -ne 0) {
      throw 'git commit failed after validation.'
    }
  } finally {
    Pop-Location
  }
}
function Write-RalphReport {
  param(
    [string]$Title,
    [string]$Body
  )

  $reportDir = Join-Path $repoRoot '.scratch\afk-ralph-reports'
  New-Item -ItemType Directory -Force -Path $reportDir | Out-Null

  $timestamp = Get-Date -Format 'yyyyMMdd-HHmmss'
  $reportPath = Join-Path $reportDir "afk-ralph-$timestamp.md"
  $elapsed = (Get-Date) - $runStartedAt

  $content = @"
# $Title

- Timestamp: $(Get-Date -Format 'yyyy-MM-dd HH:mm:ss')
- Total runtime: $("{0:hh\:mm\:ss}" -f $elapsed)
- Repository: $repoRoot
- PRD: $PrdPath
- Progress: $relativeProgressPath

## Details

$Body
"@

  Set-Content -LiteralPath $reportPath -Value $content
  Write-Output "Ralph report: $reportPath"
}

function Get-TaggedBlock {
  param(
    [string]$Text,
    [string]$Tag
  )

  $pattern = "<$Tag>\s*(.*?)\s*</$Tag>"
  $match = [System.Text.RegularExpressions.Regex]::Match(
    $Text,
    $pattern,
    [System.Text.RegularExpressions.RegexOptions]::Singleline
  )

  if (-not $match.Success) {
    return ''
  }

  return $match.Groups[1].Value.Trim()
}

function Resolve-RepoPath {
  param([string]$Path)

  if ([string]::IsNullOrWhiteSpace($Path)) {
    return $null
  }

  $candidate = $Path.Trim()
  if (-not [System.IO.Path]::IsPathRooted($candidate)) {
    $candidate = Join-Path $repoRoot $candidate
  }

  $repoFullPath = [System.IO.Path]::GetFullPath($repoRoot)
  $repoFullPathWithSeparator = $repoFullPath
  if (-not $repoFullPathWithSeparator.EndsWith([System.IO.Path]::DirectorySeparatorChar)) {
    $repoFullPathWithSeparator += [System.IO.Path]::DirectorySeparatorChar
  }

  $candidateFullPath = [System.IO.Path]::GetFullPath($candidate)
  if ($candidateFullPath -ne $repoFullPath -and -not $candidateFullPath.StartsWith($repoFullPathWithSeparator, [System.StringComparison]::OrdinalIgnoreCase)) {
    return $null
  }

  return $candidateFullPath
}

function Get-FirstIncompleteIssuePath {
  $issueDir = Join-Path $prdDirectory 'issues'
  if (-not (Test-Path -LiteralPath $issueDir)) {
    return $null
  }

  $issueFiles = Get-ChildItem -LiteralPath $issueDir -Filter '*.md' | Sort-Object Name
  foreach ($issueFile in $issueFiles) {
    $issueContent = Get-Content -LiteralPath $issueFile.FullName -Raw
    $hasIncompleteStatus = $issueContent -match '(?m)^Status:\s*(?!completed\b).+'
    $hasUncheckedCriteria = $issueContent -match '(?m)^-\s+\[\s\]'
    if ($hasIncompleteStatus -or $hasUncheckedCriteria) {
      return $issueFile.FullName
    }
  }

  return $null
}

function Write-AuditRejectionHandoff {
  param(
    [string]$ReviewResult,
    [string]$RalphResult
  )

  $failedIssue = Get-TaggedBlock -Text $ReviewResult -Tag 'failed_issue'
  $auditComment = Get-TaggedBlock -Text $ReviewResult -Tag 'audit_comment'
  $issuePath = Resolve-RepoPath -Path $failedIssue

  if (-not $issuePath -or -not (Test-Path -LiteralPath $issuePath)) {
    $issuePath = Get-FirstIncompleteIssuePath
  }

  if (-not $issuePath) {
    return 'No incomplete issue file was found for the audit handoff.'
  }

  if ([string]::IsNullOrWhiteSpace($auditComment)) {
    $singleLineClaim = $RalphResult -replace "`r?`n", ' '
    $auditComment = @"
- Evidence gap: the completion audit rejected Ralph's completion claim but did not provide a structured audit comment.
- Ralph claim to re-check: $singleLineClaim
- Next run: inspect the PRD, progress log, and this issue's unchecked acceptance criteria before claiming completion.
"@
  }

  $relativeIssuePath = Get-RelativePath -BasePath $repoRoot -TargetPath $issuePath
  $handoff = @"

## AFK Ralph Audit Handoff

- Timestamp: $(Get-Date -Format 'yyyy-MM-dd HH:mm:ss')
- Source: automated audit rejection from ``scripts/afk-ralph.ps1``.
- Reported issue: ``$relativeIssuePath``

$auditComment
"@

  Add-Content -LiteralPath $issuePath -Value $handoff
  return "Audit handoff appended to $relativeIssuePath"
}
function Invoke-IssueBreakdownIfRequested {
  param(
    [string]$ReviewResult,
    [string]$RalphResult,
    [int]$Iteration
  )

  $breakdownRequired = Get-TaggedBlock -Text $ReviewResult -Tag 'breakdown_required'
  if ($breakdownRequired -notmatch '^(?i:true)$') {
    return 'Issue breakdown not requested by audit.'
  }

  $failedIssue = Get-TaggedBlock -Text $ReviewResult -Tag 'failed_issue'
  $issuePath = Resolve-RepoPath -Path $failedIssue
  if (-not $issuePath -or -not (Test-Path -LiteralPath $issuePath)) {
    $issuePath = Get-FirstIncompleteIssuePath
  }

  if (-not $issuePath) {
    return 'Issue breakdown requested, but no failed issue file could be resolved.'
  }

  $relativeIssuePath = Get-RelativePath -BasePath $repoRoot -TargetPath $issuePath
  $breakdownComment = Get-TaggedBlock -Text $ReviewResult -Tag 'breakdown_comment'
  if ([string]::IsNullOrWhiteSpace($breakdownComment)) {
    $breakdownComment = 'The audit determined this issue is too broad or mixed-scope for one AFK implementation pass.'
  }

  $breakdownPrompt = @"
You are the AFK Ralph issue breakdown planner.

Read @$PrdPath, @$relativeProgressPath, and @$relativeIssuePath.

The completion audit requested a breakdown because the failed issue is too broad, mixed-scope, or repeatedly failing for moving-target acceptance criteria.

Audit breakdown reason:
$breakdownComment

Your job is to split the failed issue into independently auditable local markdown issues under the same issues directory.

Rules:
- Do not implement product code.
- Do not run tests unless you need a quick static discovery command to identify file groups.
- Keep the parent issue as a summary, completed partial, or parent/split issue according to the evidence already present.
- Create child issue files in dependency order with stable names that sort after the parent and before later unrelated issues when practical.
- Each child issue must have Status: ready-for-agent, a narrow What to build section, concrete acceptance criteria, a Blocked by section, and a short Notes for AFK Ralph section.
- Each child issue must be small enough for one AFK Ralph implementation pass and one issue-level audit.
- Add or update a concise PRD progress note explaining the split.
- Preserve completed evidence; do not erase useful audit notes.
- Output exactly <promise>BREAKDOWN_COMPLETE</promise> when the issue split is written.
- If you cannot safely split it, output <promise>BREAKDOWN_BLOCKED</promise> with the exact reason.
"@

  $breakdownResultFile = Join-Path ([System.IO.Path]::GetTempPath()) "afk-ralph-breakdown-$PID-$Iteration.txt"
  Write-Output "Running issue breakdown planner: $relativeIssuePath"
  & codex exec --sandbox workspace-write --model gpt-5.5 --cd $repoRoot --output-last-message $breakdownResultFile $breakdownPrompt

  $breakdownExitCode = $LASTEXITCODE
  if ($breakdownExitCode -ne 0) {
    return "Issue breakdown planner failed to run for $relativeIssuePath with exit code $breakdownExitCode."
  }

  $breakdownResult = ''
  if (Test-Path $breakdownResultFile) {
    $breakdownResult = (Get-Content $breakdownResultFile -Raw).TrimEnd()
    Remove-Item $breakdownResultFile -ErrorAction SilentlyContinue
  }

  if ($breakdownResult -notmatch '<promise>BREAKDOWN_COMPLETE</promise>') {
    return @"
Issue breakdown planner did not complete for $relativeIssuePath.

## Breakdown Final Response

$breakdownResult
"@
  }

  return @"
Issue breakdown completed for $relativeIssuePath.

## Breakdown Final Response

$breakdownResult
"@
}
function Is-BreakdownComplete {
  param(
    [string]$BreakdownResult
  )

  return $BreakdownResult -match '<promise>BREAKDOWN_COMPLETE</promise>'
}
function Invoke-VerificationCommands {
  param(
    [string]$RalphResult
  )

  Push-Location (Join-Path $repoRoot 'web')
  try {
    $commandIndex = 0
    foreach ($verifyCommand in $VerifyCommands) {
      $commandIndex++
      Write-Output "Verifying completion: $verifyCommand"

      $stdoutFile = Join-Path ([System.IO.Path]::GetTempPath()) "afk-ralph-verify-$PID-$commandIndex.out"
      $stderrFile = Join-Path ([System.IO.Path]::GetTempPath()) "afk-ralph-verify-$PID-$commandIndex.err"
      $process = Start-Process -FilePath 'powershell' -ArgumentList @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-Command', $verifyCommand) -NoNewWindow -Wait -PassThru -RedirectStandardOutput $stdoutFile -RedirectStandardError $stderrFile
      $commandOutput = ''
      $commandError = ''
      if (Test-Path -LiteralPath $stdoutFile) {
        $commandOutput = Get-Content -LiteralPath $stdoutFile -Raw
        if ($null -eq $commandOutput) {
          $commandOutput = ''
        } else {
          $commandOutput = $commandOutput.TrimEnd()
        }
        Remove-Item -LiteralPath $stdoutFile -ErrorAction SilentlyContinue
      }
      if (Test-Path -LiteralPath $stderrFile) {
        $commandError = Get-Content -LiteralPath $stderrFile -Raw
        if ($null -eq $commandError) {
          $commandError = ''
        } else {
          $commandError = $commandError.TrimEnd()
        }
        Remove-Item -LiteralPath $stderrFile -ErrorAction SilentlyContinue
      }

      if (-not [string]::IsNullOrWhiteSpace($commandOutput)) {
        Write-Output $commandOutput
      }
      if (-not [string]::IsNullOrWhiteSpace($commandError)) {
        Write-Output $commandError
      }

      if ($process.ExitCode -ne 0) {
        $body = @"
Ralph claimed completion, but verification failed.

## Failed Command

```powershell
$verifyCommand
```

## Exit Code

$($process.ExitCode)

## Command Output

```text
$commandOutput
```

## Command Error

```text
$commandError
```

## Ralph Final Response

$RalphResult
"@
        Write-RalphReport -Title 'AFK Ralph verification failure' -Body $body
        Write-TotalRuntime -StartedAt $runStartedAt
        Write-Error "Ralph claimed completion, but verification failed: $verifyCommand"
        exit $process.ExitCode
      }
    }
  } finally {
    Pop-Location
  }
}

function Invoke-IssueCompletionAudit {
  param(
    [string]$IssuePath,
    [string]$RalphResult,
    [int]$Iteration
  )

  $relativeIssuePath = Get-RelativePath -BasePath $repoRoot -TargetPath $IssuePath

  if (-not $LlmReview) {
    return "Issue audit skipped for $relativeIssuePath because LlmReview is disabled."
  }

  $issueReviewPrompt = @"
You are the AFK Ralph issue completion auditor.

Read @$PrdPath, @$relativeProgressPath, and @$relativeIssuePath.
Inspect the current repo state and validation evidence.

Your job is to decide whether this one issue is genuinely complete. Do not decide whether the whole PRD is complete.

Rules:
- Do not trust status markers, progress notes, or Ralph's claims unless every acceptance criterion in @$relativeIssuePath is backed by current evidence.
- If this issue is valid, leave files unchanged and output exactly <promise>ISSUE_VALIDATED</promise>.
- If this issue is not valid, revert unsupported issue completion markers to the appropriate incomplete status, then output <promise>ISSUE_INVALID</promise> plus exactly one structured failed issue handoff.
- The invalid handoff must include:
<failed_issue>
$relativeIssuePath
</failed_issue>
<audit_comment>
- Evidence gap: the concrete unmet acceptance criterion.
- Remaining work: the smallest next implementation step.
- Suggested test: the focused failing or missing test the next run should add first.
- Verification: the command(s) that should pass after the fix.
</audit_comment>
<breakdown_required>true-or-false</breakdown_required>
<breakdown_comment>
Only explain why a breakdown is required when the failure is caused by broad scope, mixed concerns, or repeated moving-target acceptance criteria. Otherwise write not required.
</breakdown_comment>
- Set breakdown_required to true only when the failed issue should be split before another implementation attempt.- Sandbox, permission, command startup, or test execution failures are blockers, not validation evidence.
- Do not implement feature work in this audit. Only inspect evidence, correct progress markers, and provide the structured handoff.
"@

  $issueReviewResultFile = Join-Path ([System.IO.Path]::GetTempPath()) "afk-ralph-issue-review-$PID-$Iteration.txt"
  Write-Output "Running LLM issue completion audit: $relativeIssuePath"
  & codex exec --sandbox workspace-write --model gpt-5.5 --cd $repoRoot --output-last-message $issueReviewResultFile $issueReviewPrompt

  $issueReviewExitCode = $LASTEXITCODE
  if ($issueReviewExitCode -ne 0) {
    $body = @"
The LLM issue completion audit failed to run.

## Issue

$relativeIssuePath

## Exit Code

$issueReviewExitCode

## Ralph Final Response

$RalphResult
"@
    Write-RalphReport -Title 'AFK Ralph issue audit command failure' -Body $body
    Write-TotalRuntime -StartedAt $runStartedAt
    Write-Error "LLM issue completion audit failed to run."
    exit $issueReviewExitCode
  }

  $issueReviewResult = ''
  if (Test-Path $issueReviewResultFile) {
    $issueReviewResult = (Get-Content $issueReviewResultFile -Raw).TrimEnd()
    Remove-Item $issueReviewResultFile -ErrorAction SilentlyContinue
  }

  if ($issueReviewResult -notmatch '<promise>ISSUE_VALIDATED</promise>') {
    $handoffResult = Write-AuditRejectionHandoff -ReviewResult $issueReviewResult -RalphResult $RalphResult
    $breakdownResult = Invoke-IssueBreakdownIfRequested -ReviewResult $issueReviewResult -RalphResult $RalphResult -Iteration $Iteration
    $body = @"
The LLM issue completion audit did not validate the issue. It may have reverted unsupported progress markers.

## Issue

$relativeIssuePath

## Ralph Final Response

$RalphResult

## Audit Final Response

$issueReviewResult

## Audit Handoff Result

$handoffResult

## Issue Breakdown Result

$breakdownResult
"@
    Write-RalphReport -Title 'AFK Ralph issue audit rejected completion' -Body $body
    if ($Iteration -lt $Iterations) {
      if (Is-BreakdownComplete -BreakdownResult $breakdownResult) {
        Write-Output "Issue breakdown completed for $relativeIssuePath. Continuing to next iteration."
      } else {
        Write-Output "Issue audit rejected completion. Continuing to next iteration with audit handoff comments."
      }
      return "Issue audit rejected completion; retry scheduled"
    }

    Write-TotalRuntime -StartedAt $runStartedAt
    Write-Error "Audit rejected issue completion after the final iteration. Progress markers may have been reverted."
    exit 3
  }

  return "Issue audit validated $relativeIssuePath"
}
$prompt = @"
@$PrdPath @$relativeProgressPath
1. Read the selected PRD, progress file, and local issue files under the PRD's issues directory.
2. Find the highest-priority issue whose status is not `completed` or whose acceptance criteria still have unchecked boxes, then implement that single issue slice.
3. If any local issue file is incomplete, do not claim the PRD is complete.
4. Run your tests and type checks.
5. Update the PRD and the issue file you worked on with what was done and the exact remaining gap if anything is still incomplete.
6. Append your progress to $relativeProgressPath.
7. Do not run git add, git commit, git push, or any other git write command. The wrapper script owns commits after validation.
ONLY WORK ON A SINGLE TASK.
Do not mark any issue or PRD complete unless its acceptance criteria are actually verified.
If tests cannot run because of sandboxing, permissions, or tool startup errors, do not mark complete; output <promise>BLOCKED</promise> with the exact command and error.
If you complete one issue and any PRD work remains, output <promise>ISSUE_COMPLETE</promise> and include the issue path:
<completed_issue>
relative/path/to/the/completed-issue.md
</completed_issue>
If every local issue file is complete and all verification commands pass, output <promise>COMPLETE</promise>.
"@
$reviewPrompt = @"
You are the final AFK Ralph completion auditor.

Read @$PrdPath, @$relativeProgressPath, and the local issue files referenced by the PRD.
Inspect the current repo state and validation evidence.

Your job is to decide whether the PRD is genuinely complete.

Rules:
- Do not trust status markers, progress notes, or claims by earlier agents unless the acceptance criteria are backed by current evidence.
- If completion is valid, leave files unchanged and output exactly <promise>VALIDATED</promise>.
- If completion is not valid, revert unsupported completion/progress markers in the PRD and issue files to the appropriate incomplete status, then output <promise>INVALID</promise> plus exactly one structured failed issue handoff.
- The invalid handoff must include:
<failed_issue>
relative/path/to/the/issue.md
</failed_issue>
<audit_comment>
- Evidence gap: the concrete unmet acceptance criterion.
- Remaining work: the smallest next implementation step.
- Suggested test: the focused failing or missing test the next run should add first.
- Verification: the command(s) that should pass after the fix.
</audit_comment>
<breakdown_required>true-or-false</breakdown_required>
<breakdown_comment>
Only explain why a breakdown is required when the failure is caused by broad scope, mixed concerns, or repeated moving-target acceptance criteria. Otherwise write not required.
</breakdown_comment>
- Set breakdown_required to true only when the failed issue should be split before another implementation attempt.- Sandbox, permission, command startup, or test execution failures are blockers, not validation evidence.
- Do not implement feature work in this audit. Only inspect evidence, correct progress markers, and provide the structured handoff.
"@
function Restore-EnvironmentVariable {
  param(
    [string]$Name,
    [AllowNull()]
    [string]$Value
  )

  if ($null -eq $Value) {
    Remove-Item "Env:$Name" -ErrorAction SilentlyContinue
    return
  }

  Set-Item "Env:$Name" $Value
}

$previousCodexAccessToken = $env:CODEX_ACCESS_TOKEN
$previousOpenAiApiKey = $env:OPENAI_API_KEY
$lastRalphResult = ''

Remove-Item Env:CODEX_ACCESS_TOKEN -ErrorAction SilentlyContinue
Remove-Item Env:OPENAI_API_KEY -ErrorAction SilentlyContinue

try {
for ($i = 1; $i -le $Iterations; $i++) {
  $resultFile = Join-Path ([System.IO.Path]::GetTempPath()) "afk-ralph-$PID-$i.txt"

  & codex exec --sandbox workspace-write --model gpt-5.4-mini --cd $repoRoot --output-last-message $resultFile $prompt

  $exitCode = $LASTEXITCODE

  if ($exitCode -ne 0) {
    $body = @"
The implementation agent exited with code $exitCode during iteration $i.

No final response was available from Ralph.
"@
    Write-RalphReport -Title 'AFK Ralph command failure' -Body $body
    Write-TotalRuntime -StartedAt $runStartedAt
    exit $exitCode
  }

  $result = ''
  if (Test-Path $resultFile) {
    $result = (Get-Content $resultFile -Raw).TrimEnd()
    Remove-Item $resultFile -ErrorAction SilentlyContinue
  }
  $lastRalphResult = $result

  if ($result -match '<promise>ISSUE_COMPLETE</promise>') {
    $completedIssue = Get-TaggedBlock -Text $result -Tag 'completed_issue'
    $completedIssuePath = Resolve-RepoPath -Path $completedIssue

    if (-not $completedIssuePath -or -not (Test-Path -LiteralPath $completedIssuePath)) {
      $body = @"
Ralph claimed issue completion, but did not provide a valid completed issue path.

## Ralph Final Response

$result
"@
      Write-RalphReport -Title 'AFK Ralph issue completion missing issue path' -Body $body
      Write-TotalRuntime -StartedAt $runStartedAt
      Write-Error 'Ralph claimed issue completion without a valid <completed_issue> path.'
      exit 2
    }

    Invoke-VerificationCommands -RalphResult $result
    $issueAuditResult = Invoke-IssueCompletionAudit -IssuePath $completedIssuePath -RalphResult $result -Iteration $i
    Write-Output $issueAuditResult

    if ($i -eq $Iterations) {
      $relativeCompletedIssuePath = Get-RelativePath -BasePath $repoRoot -TargetPath $completedIssuePath
      $body = @"
Validated issue progress exhausted the configured iteration budget before the whole PRD was complete.

## Completed Issue

$relativeCompletedIssuePath

## Ralph Final Response

$result
"@
      Write-RalphReport -Title 'AFK Ralph partial issue progress' -Body $body
      Write-TotalRuntime -StartedAt $runStartedAt
      Write-Error "Validated issue progress exhausted the configured iteration budget before PRD completion."
      exit 2
    }

    continue
  }

  if ($result -match '<promise>COMPLETE</promise>') {
    Invoke-VerificationCommands -RalphResult $result

    if ($LlmReview) {
      $reviewResultFile = Join-Path ([System.IO.Path]::GetTempPath()) "afk-ralph-review-$PID-$i.txt"
      Write-Output 'Running LLM completion audit'
      & codex exec --sandbox workspace-write --model gpt-5.5 --cd $repoRoot --output-last-message $reviewResultFile $reviewPrompt

      $reviewExitCode = $LASTEXITCODE
      if ($reviewExitCode -ne 0) {
        $body = @"
The LLM completion audit failed to run.

## Exit Code

$reviewExitCode

## Ralph Final Response

$result
"@
        Write-RalphReport -Title 'AFK Ralph audit command failure' -Body $body
        Write-TotalRuntime -StartedAt $runStartedAt
        Write-Error "LLM completion audit failed to run."
        exit $reviewExitCode
      }

      $reviewResult = ''
      if (Test-Path $reviewResultFile) {
        $reviewResult = (Get-Content $reviewResultFile -Raw).TrimEnd()
        Remove-Item $reviewResultFile -ErrorAction SilentlyContinue
      }

      if ($reviewResult -notmatch '<promise>VALIDATED</promise>') {
        $handoffResult = Write-AuditRejectionHandoff -ReviewResult $reviewResult -RalphResult $result
        $breakdownResult = Invoke-IssueBreakdownIfRequested -ReviewResult $reviewResult -RalphResult $result -Iteration $i
        $body = @"
The LLM completion audit did not validate the PRD. It may have reverted unsupported progress markers.

## Ralph Final Response

$result

## Audit Final Response

$reviewResult

## Audit Handoff Result

$handoffResult

## Issue Breakdown Result

$breakdownResult
"@
        Write-RalphReport -Title 'AFK Ralph audit rejected completion' -Body $body
        if ($i -lt $Iterations) {
          if (Is-BreakdownComplete -BreakdownResult $breakdownResult) {
            Write-Output "Issue breakdown completed during PRD audit rejection. Continuing to next iteration."
          } else {
            Write-Output "PRD audit rejected completion. Continuing to next iteration with audit handoff comments."
          }
          continue
        }
        Write-TotalRuntime -StartedAt $runStartedAt
        Write-Error "Audit rejected PRD completion after the final iteration. Progress markers may have been reverted."
        exit 3
      }
    }

    Commit-ValidatedChanges -Root $repoRoot -PrdPath $resolvedPrdPath
    Write-Output "PRD complete after $i iterations."
    Write-TotalRuntime -StartedAt $runStartedAt
    exit 0
  }

  if ($result -match '<promise>BLOCKED</promise>') {
    $body = @"
Ralph reported a blocker during iteration $i.

## Ralph Final Response

$result
"@
    Write-RalphReport -Title 'AFK Ralph blocker' -Body $body
    Write-TotalRuntime -StartedAt $runStartedAt
    Write-Error "Ralph reported a blocker instead of completion."
    exit 2
  }
}

$body = @"
Ralph stopped after $Iterations iteration(s) without proving completion.

The last iteration did not output <promise>ISSUE_COMPLETE</promise>, <promise>COMPLETE</promise>, or <promise>BLOCKED</promise>.

## Last Ralph Final Response

$lastRalphResult
"@
Write-RalphReport -Title 'AFK Ralph stopped without proof' -Body $body
Write-TotalRuntime -StartedAt $runStartedAt
Write-Error "Ralph stopped after $Iterations iteration(s) without proving completion."
exit 2
} finally {
  Restore-EnvironmentVariable -Name 'CODEX_ACCESS_TOKEN' -Value $previousCodexAccessToken
  Restore-EnvironmentVariable -Name 'OPENAI_API_KEY' -Value $previousOpenAiApiKey
}
