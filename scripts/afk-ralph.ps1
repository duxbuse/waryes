param(
  [Parameter(Mandatory = $true)]
  [string]$PrdPath,
  [string]$ProgressPath = 'progress.txt',
  [int]$Iterations = 1,
  [string[]]$VerifyCommands = @(
    'bun run typecheck',
    'bun run test'
  ),
  [bool]$LlmReview = $true,
  [bool]$CommitOnValidated = $true,
  [string]$CommitMessage = 'chore: apply AFK Ralph changes'
)

if ($Iterations -lt 1) {
  throw 'Iterations must be at least 1.'
}
$runStartedAt = Get-Date
$repoRoot = Split-Path $PSScriptRoot -Parent
$resolvedPrdPath = Resolve-Path -LiteralPath (Join-Path $repoRoot $PrdPath) -ErrorAction Stop
$prdDirectory = Split-Path $resolvedPrdPath -Parent
$resolvedProgressPath = Join-Path $prdDirectory $ProgressPath
$relativeProgressPath = Get-RelativePath -BasePath $repoRoot -TargetPath $resolvedProgressPath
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

function Write-TotalRuntime {
  param([datetime]$StartedAt)

  $elapsed = (Get-Date) - $StartedAt
  Write-Output ("Total runtime: {0:hh\:mm\:ss}" -f $elapsed)
}

function Assert-CleanWorktreeForCommit {
  param([string]$Root)

  if (-not $CommitOnValidated) {
    return
  }

  Push-Location $Root
  try {
    $status = git status --porcelain
    if ($LASTEXITCODE -ne 0) {
      throw 'Unable to inspect git status before Ralph run.'
    }
    if ($status) {
      throw "CommitOnValidated requires a clean worktree before starting Ralph. Commit, stash, or disable with -CommitOnValidated `$false."
    }
  } finally {
    Pop-Location
  }
}

function Commit-ValidatedChanges {
  param(
    [string]$Root,
    [string]$Message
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

    git commit -m $Message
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

$prompt = @"
@$PrdPath @$relativeProgressPath
1. Find the highest-priority task and implement it.
2. Run your tests and type checks.
3. Update the PRD with what was done.
4. Append your progress to $relativeProgressPath.
5. Do not run git add, git commit, git push, or any other git write command. The wrapper script owns commits after validation.
ONLY WORK ON A SINGLE TASK.
Do not mark any issue or PRD complete unless its acceptance criteria are actually verified.
If tests cannot run because of sandboxing, permissions, or tool startup errors, do not mark complete; output <promise>BLOCKED</promise> with the exact command and error.
If the PRD is complete and all verification commands pass, output <promise>COMPLETE</promise>.
"@

$reviewPrompt = @"
You are the final AFK Ralph completion auditor.

Read @$PrdPath, @$relativeProgressPath, and the local issue files referenced by the PRD.
Inspect the current repo state and validation evidence.

Your job is to decide whether the PRD is genuinely complete.

Rules:
- Do not trust status markers, progress notes, or claims by earlier agents unless the acceptance criteria are backed by current evidence.
- If completion is valid, leave files unchanged and output exactly <promise>VALIDATED</promise>.
- If completion is not valid, revert unsupported completion/progress markers in the PRD and issue files to the appropriate incomplete status, add a concise note with the blocker/evidence gap, and output exactly <promise>INVALID</promise>.
- Sandbox, permission, command startup, or test execution failures are blockers, not validation evidence.
- Do not implement feature work in this audit. Only inspect evidence and correct progress markers.
"@

$previousCodexAccessToken = $env:CODEX_ACCESS_TOKEN
$previousOpenAiApiKey = $env:OPENAI_API_KEY

Remove-Item Env:CODEX_ACCESS_TOKEN -ErrorAction SilentlyContinue
Remove-Item Env:OPENAI_API_KEY -ErrorAction SilentlyContinue

Assert-CleanWorktreeForCommit -Root $repoRoot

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

  if ($result -match '<promise>COMPLETE</promise>') {
    Push-Location (Join-Path $repoRoot 'web')
    try {
      foreach ($verifyCommand in $VerifyCommands) {
        Write-Output "Verifying completion: $verifyCommand"
        Invoke-Expression $verifyCommand
        if ($LASTEXITCODE -ne 0) {
          $body = @"
Ralph claimed completion, but verification failed.

## Failed Command

```powershell
$verifyCommand
```

## Exit Code

$LASTEXITCODE

## Ralph Final Response

$result
"@
          Write-RalphReport -Title 'AFK Ralph verification failure' -Body $body
          Write-TotalRuntime -StartedAt $runStartedAt
          Write-Error "Ralph claimed completion, but verification failed: $verifyCommand"
          exit $LASTEXITCODE
        }
      }
    } finally {
      Pop-Location
    }

    if ($LlmReview) {
      $reviewResultFile = Join-Path ([System.IO.Path]::GetTempPath()) "afk-ralph-review-$PID-$i.txt"
      Write-Output 'Running LLM completion audit'
      & codex exec --sandbox workspace-write --model gpt-5.4-mini --cd $repoRoot --output-last-message $reviewResultFile $reviewPrompt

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
        $body = @"
The LLM completion audit did not validate the PRD. It may have reverted unsupported progress markers.

## Ralph Final Response

$result

## Audit Final Response

$reviewResult
"@
        Write-RalphReport -Title 'AFK Ralph audit rejected completion' -Body $body
        Write-TotalRuntime -StartedAt $runStartedAt
        Write-Error "LLM completion audit did not validate the PRD. Progress markers may have been reverted."
        exit 3
      }
    }

    Commit-ValidatedChanges -Root $repoRoot -Message $CommitMessage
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

The last iteration did not output <promise>COMPLETE</promise> or <promise>BLOCKED</promise>.
"@
Write-RalphReport -Title 'AFK Ralph stopped without proof' -Body $body
Write-TotalRuntime -StartedAt $runStartedAt
Write-Error "Ralph stopped after $Iterations iteration(s) without proving completion."
exit 2