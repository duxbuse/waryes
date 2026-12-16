param(
  [Parameter(Mandatory = $true)]
  [string]$PrdPath,
  [string]$ProgressPath = 'progress.txt',
  [int]$Iterations = 10,
  [string[]]$VerifyCommands = @(
    'cargo fmt --all --check',
    'cargo clippy --release --locked --workspace --all-features --all-targets -- -D warnings',
    'cargo test --release --locked --workspace --all-targets --all-features'
  ),
  [bool]$LlmReview = $true,
  [bool]$CommitOnValidated = $true,
  [int]$CommandHeartbeatSeconds = 30,
  [int]$CommandIdleTimeoutSeconds = 180,
  [string]$CodexSandboxMode = ''
)

if ($Iterations -lt 1) {
  throw 'Iterations must be at least 1.'
}
if ($CommandHeartbeatSeconds -lt 1) {
  throw 'CommandHeartbeatSeconds must be at least 1.'
}
if ($CommandIdleTimeoutSeconds -lt 1) {
  throw 'CommandIdleTimeoutSeconds must be at least 1.'
}
if (-not [string]::IsNullOrWhiteSpace($CodexSandboxMode) -and $CodexSandboxMode -notin @('read-only', 'workspace-write', 'danger-full-access')) {
  throw 'CodexSandboxMode must be read-only, workspace-write, danger-full-access, or empty to use the Codex CLI config default.'
}
$runStartedAt = Get-Date
$script:AfkRalphCancellationRequested = $false
$script:AfkRalphActiveProcessId = $null
$script:AfkRalphCancelHandler = $null
$script:AfkRalphPreviousTreatControlCAsInput = $null
$script:AfkRalphFailFastReason = $null
$script:AfkRalphLastProcessOutputAt = $null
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
function Read-TempTextFile {
  param(
    [string]$Path,
    [bool]$Remove = $true
  )

  if (-not (Test-Path -LiteralPath $Path)) {
    return ''
  }

  $text = Get-Content -LiteralPath $Path -Raw
  if ($null -eq $text) {
    $text = ''
  } else {
    $text = $text.TrimEnd()
  }

  if ($Remove) {
    Remove-Item -LiteralPath $Path -ErrorAction SilentlyContinue
  }

  return $text
}

function Stop-ProcessTree {
  param([int]$ProcessId)

  $children = Get-CimInstance Win32_Process -Filter "ParentProcessId = $ProcessId" -ErrorAction SilentlyContinue
  foreach ($child in $children) {
    Stop-ProcessTree -ProcessId ([int]$child.ProcessId)
  }

  Stop-Process -Id $ProcessId -Force -ErrorAction SilentlyContinue
}
function Request-AfkRalphCancellation {
  $script:AfkRalphCancellationRequested = $true
  $activeProcessId = $script:AfkRalphActiveProcessId

  Write-Host ''
  Write-Warning 'AFK Ralph cancellation requested. Stopping active child process...'
  if ($activeProcessId) {
    Stop-ProcessTree -ProcessId ([int]$activeProcessId)
  }
}

function Test-AfkRalphCancellationInput {
  try {
    while ([Console]::KeyAvailable) {
      $key = [Console]::ReadKey($true)
      if (($key.Modifiers -band [ConsoleModifiers]::Control) -and $key.Key -eq [ConsoleKey]::C) {
        Request-AfkRalphCancellation
        return $true
      }
    }
  } catch {
    return $false
  }

  return $script:AfkRalphCancellationRequested
}


function Enable-AfkRalphCancellation {
  if ($script:AfkRalphCancelHandler) {
    return
  }

  $script:AfkRalphCancelHandler = [System.ConsoleCancelEventHandler]{
    param($sender, $eventArgs)

    $eventArgs.Cancel = $true
    Request-AfkRalphCancellation
  }

  try {
    $script:AfkRalphPreviousTreatControlCAsInput = [Console]::TreatControlCAsInput
    [Console]::TreatControlCAsInput = $true
  } catch {
    $script:AfkRalphPreviousTreatControlCAsInput = $null
  }

  [Console]::add_CancelKeyPress($script:AfkRalphCancelHandler)
}

function Disable-AfkRalphCancellation {
  if (-not $script:AfkRalphCancelHandler) {
    return
  }

  [Console]::remove_CancelKeyPress($script:AfkRalphCancelHandler)
  $script:AfkRalphCancelHandler = $null
  if ($null -ne $script:AfkRalphPreviousTreatControlCAsInput) {
    try { [Console]::TreatControlCAsInput = $script:AfkRalphPreviousTreatControlCAsInput } catch { }
    $script:AfkRalphPreviousTreatControlCAsInput = $null
  }
}

function ConvertTo-WindowsCommandLineArgument {
  param([AllowNull()][string]$Argument)

  if ($null -eq $Argument -or $Argument.Length -eq 0) {
    return '""'
  }
  if ($Argument -notmatch '[\s"]') {
    return $Argument
  }

  $builder = [System.Text.StringBuilder]::new()
  [void]$builder.Append('"')
  $backslashes = 0
  foreach ($character in $Argument.ToCharArray()) {
    if ($character -eq [char]92) {
      $backslashes++
      continue
    }

    if ($character -eq [char]34) {
      if ($backslashes -gt 0) {
        [void]$builder.Append('\' * ($backslashes * 2))
        $backslashes = 0
      }
      [void]$builder.Append('\"')
      continue
    }

    if ($backslashes -gt 0) {
      [void]$builder.Append('\' * $backslashes)
      $backslashes = 0
    }
    [void]$builder.Append($character)
  }

  if ($backslashes -gt 0) {
    [void]$builder.Append('\' * ($backslashes * 2))
  }
  [void]$builder.Append('"')
  return $builder.ToString()
}

function Join-ProcessArguments {
  param([string[]]$Arguments)

  return (($Arguments | ForEach-Object { ConvertTo-WindowsCommandLineArgument -Argument $_ }) -join ' ')
}

function New-ControlledProcessResult {
  param(
    [string]$Label,
    [int]$ExitCode,
    [bool]$TimedOut = $false,
    [bool]$Canceled = $false,
    [bool]$FailedFast = $false,
    [string]$FailFastReason = '',
    [bool]$IdleTimedOut = $false
  )

  return [pscustomobject]@{
    Label = $Label
    ExitCode = $ExitCode
    TimedOut = $TimedOut
    Canceled = $Canceled
    FailedFast = $FailedFast
    FailFastReason = $FailFastReason
    IdleTimedOut = $IdleTimedOut
  }
}

function Test-IgnorableBlockedPolicyLine {
  param([string]$Text)

  if ($Text -notmatch 'blocked by policy') {
    return $false
  }

  return $Text -match 'Test-Path extensions' `
    -or $Text -match 'Get-ChildItem\s+extensions' `
    -or $Text -match 'Select-Object\s+-ExpandProperty\s+FullName' `
    -or $Text -match 'Test-Path MEMORY\.md' `
    -or $Text -match 'Get-Content.*MEMORY\.md' `
    -or $Text -match 'Test-Path memory_summary\.md' `
    -or $Text -match 'Get-Content.*memory_summary\.md' `
    -or $Text -match 'Test-Path raw_memories\.md' `
    -or $Text -match 'Get-Content.*raw_memories\.md'
}

function Write-AfkRalphProcessLine {
  param(
    [string]$Text,
    [System.Text.StringBuilder]$Buffer
  )

  if ($null -eq $Text) {
    return
  }

  [void]$Buffer.AppendLine($Text)
  $script:AfkRalphLastProcessOutputAt = Get-Date
  Write-Host $Text

  if ($Text -match '^\s*sandbox:\s*read-only\s*$') {
    $script:AfkRalphFailFastReason = 'nested Codex started with sandbox: read-only'
  } elseif (-not (Test-IgnorableBlockedPolicyLine -Text $Text) -and ($Text -match 'rejected:\s*blocked by policy' -or $Text -match 'ERROR codex_core::tools::router: error=.*blocked by policy' -or $Text -match '^\s*blocked by policy\s*$')) {
    $script:AfkRalphFailFastReason = 'nested Codex command was blocked by policy'
  }
}

function Write-AfkRalphProcessText {
  param(
    [string]$Text,
    [System.Text.StringBuilder]$Buffer
  )

  if ([string]::IsNullOrEmpty($Text)) {
    return
  }

  $normalizedText = $Text -replace "`r`n", "`n"
  foreach ($line in $normalizedText.Split("`n")) {
    if ($line.Length -gt 0) {
      Write-AfkRalphProcessLine -Text $line -Buffer $Buffer
    }
  }
}

function Read-AfkRalphProcessOutputFile {
  param(
    [string]$Path,
    [int]$PreviousLength,
    [System.Text.StringBuilder]$Buffer
  )

  if ([string]::IsNullOrWhiteSpace($Path) -or -not (Test-Path -LiteralPath $Path)) {
    return $PreviousLength
  }

  try {
    $text = Get-Content -LiteralPath $Path -Raw -ErrorAction Stop
  } catch {
    return $PreviousLength
  }

  if ($null -eq $text) {
    $text = ''
  }

  if ($text.Length -lt $PreviousLength) {
    $PreviousLength = 0
  }

  if ($text.Length -gt $PreviousLength) {
    Write-AfkRalphProcessText -Text $text.Substring($PreviousLength) -Buffer $Buffer
  }

  return $text.Length
}

function New-RedirectedPowerShellArguments {
  param(
    [string[]]$ArgumentList,
    [string]$StdoutFile,
    [string]$StderrFile
  )

  if ($ArgumentList.Count -lt 2 -or $ArgumentList[-2] -ne '-Command') {
    throw 'Invoke-ProcessWithIdleTimeout only supports PowerShell -Command invocations when output files are requested.'
  }

  $originalCommand = $ArgumentList[-1]
  $stdoutLiteral = ConvertTo-PowerShellSingleQuotedLiteral -Value $StdoutFile
  $stderrLiteral = ConvertTo-PowerShellSingleQuotedLiteral -Value $StderrFile
  $wrappedCommand = @"
& {
$originalCommand
} 1> $stdoutLiteral 2> $stderrLiteral
exit `$LASTEXITCODE
"@

  $newArguments = @()
  if ($ArgumentList.Count -gt 2) {
    $newArguments += $ArgumentList[0..($ArgumentList.Count - 3)]
  }
  $newArguments += '-Command'
  $newArguments += $wrappedCommand
  return [string[]]$newArguments
}

function Invoke-ProcessWithIdleTimeout {
  param(
    [string]$FilePath,
    [string[]]$ArgumentList,
    [string]$WorkingDirectory,
    [string]$StdoutFile,
    [string]$StderrFile,
    [string]$Label
  )

  if ($script:AfkRalphCancellationRequested) {
    return New-ControlledProcessResult -Label $Label -ExitCode 130 -Canceled $true
  }

  if (-not [string]::IsNullOrWhiteSpace($StdoutFile)) {
    Set-Content -LiteralPath $StdoutFile -Value '' -NoNewline
  }
  if (-not [string]::IsNullOrWhiteSpace($StderrFile)) {
    Set-Content -LiteralPath $StderrFile -Value '' -NoNewline
  }

  $effectiveArgumentList = $ArgumentList
  if (-not [string]::IsNullOrWhiteSpace($StdoutFile) -or -not [string]::IsNullOrWhiteSpace($StderrFile)) {
    $effectiveArgumentList = New-RedirectedPowerShellArguments -ArgumentList $ArgumentList -StdoutFile $StdoutFile -StderrFile $StderrFile
  }

  $startInfo = [System.Diagnostics.ProcessStartInfo]::new()
  $startInfo.FileName = $FilePath
  $startInfo.Arguments = Join-ProcessArguments -Arguments $effectiveArgumentList
  $startInfo.UseShellExecute = $false
  $startInfo.CreateNoWindow = $true
  $startInfo.RedirectStandardOutput = $false
  $startInfo.RedirectStandardError = $false
  if (-not [string]::IsNullOrWhiteSpace($WorkingDirectory)) {
    $startInfo.WorkingDirectory = $WorkingDirectory
  }

  $process = [System.Diagnostics.Process]::new()
  $process.StartInfo = $startInfo
  $stdoutBuffer = [System.Text.StringBuilder]::new()
  $stderrBuffer = [System.Text.StringBuilder]::new()
  $stdoutLength = 0
  $stderrLength = 0
  $idleTimedOut = $false
  $canceled = $false
  $failedFast = $false
  $failFastReason = ''
  $script:AfkRalphFailFastReason = $null
  $script:AfkRalphLastProcessOutputAt = Get-Date

  try {
    [void]$process.Start()
    $script:AfkRalphActiveProcessId = $process.Id

    $startedAt = Get-Date
    $nextHeartbeatAt = $startedAt.AddSeconds($CommandHeartbeatSeconds)
    Write-Host "Running $Label with idle timeout ${CommandIdleTimeoutSeconds}s."
    while (-not $process.HasExited) {
      $stdoutLength = Read-AfkRalphProcessOutputFile -Path $StdoutFile -PreviousLength $stdoutLength -Buffer $stdoutBuffer
      $stderrLength = Read-AfkRalphProcessOutputFile -Path $StderrFile -PreviousLength $stderrLength -Buffer $stderrBuffer
      if ((Test-AfkRalphCancellationInput) -or $script:AfkRalphCancellationRequested) {
        $canceled = $true
        break
      }
      if (-not [string]::IsNullOrWhiteSpace($script:AfkRalphFailFastReason)) {
        $failedFast = $true
        $failFastReason = $script:AfkRalphFailFastReason
        break
      }

      $now = Get-Date
      $idleSeconds = [int][Math]::Floor(($now - $script:AfkRalphLastProcessOutputAt).TotalSeconds)
      if ($idleSeconds -ge $CommandIdleTimeoutSeconds) {
        $idleTimedOut = $true
        break
      }

      [void]$process.WaitForExit(1000)
      $stdoutLength = Read-AfkRalphProcessOutputFile -Path $StdoutFile -PreviousLength $stdoutLength -Buffer $stdoutBuffer
      $stderrLength = Read-AfkRalphProcessOutputFile -Path $StderrFile -PreviousLength $stderrLength -Buffer $stderrBuffer
      if ((Test-AfkRalphCancellationInput) -or $script:AfkRalphCancellationRequested) {
        $canceled = $true
        break
      }
      if (-not [string]::IsNullOrWhiteSpace($script:AfkRalphFailFastReason)) {
        $failedFast = $true
        $failFastReason = $script:AfkRalphFailFastReason
        break
      }
      if (-not $process.HasExited -and (Get-Date) -ge $nextHeartbeatAt) {
        $elapsed = [int][Math]::Floor(((Get-Date) - $startedAt).TotalSeconds)
        $idleSeconds = [int][Math]::Floor(((Get-Date) - $script:AfkRalphLastProcessOutputAt).TotalSeconds)
        Write-Host "Waiting on $Label after ${elapsed}s; idle ${idleSeconds}s/${CommandIdleTimeoutSeconds}s."
        $nextHeartbeatAt = (Get-Date).AddSeconds($CommandHeartbeatSeconds)
      }
    }
    $stdoutLength = Read-AfkRalphProcessOutputFile -Path $StdoutFile -PreviousLength $stdoutLength -Buffer $stdoutBuffer
    $stderrLength = Read-AfkRalphProcessOutputFile -Path $StderrFile -PreviousLength $stderrLength -Buffer $stderrBuffer

    if ($script:AfkRalphCancellationRequested) {
      $canceled = $true
    }
    if (($canceled -or $failedFast -or $idleTimedOut) -and -not $process.HasExited) {
      Stop-ProcessTree -ProcessId $process.Id
      [void]$process.WaitForExit(5000)
    }
    $stdoutLength = Read-AfkRalphProcessOutputFile -Path $StdoutFile -PreviousLength $stdoutLength -Buffer $stdoutBuffer
    $stderrLength = Read-AfkRalphProcessOutputFile -Path $StderrFile -PreviousLength $stderrLength -Buffer $stderrBuffer

    if ($canceled) {
      return New-ControlledProcessResult -Label $Label -ExitCode 130 -Canceled $true
    }
    if ($failedFast) {
      return New-ControlledProcessResult -Label $Label -ExitCode 125 -FailedFast $true -FailFastReason $failFastReason
    }
    if ($idleTimedOut) {
      return New-ControlledProcessResult -Label $Label -ExitCode 124 -TimedOut $true -FailFastReason "No child output for $CommandIdleTimeoutSeconds second(s)." -IdleTimedOut $true
    }

    return New-ControlledProcessResult -Label $Label -ExitCode $process.ExitCode
  } finally {
    if ($script:AfkRalphActiveProcessId -eq $process.Id) {
      $script:AfkRalphActiveProcessId = $null
    }
    $process.Dispose()
    $script:AfkRalphFailFastReason = $null
    $script:AfkRalphLastProcessOutputAt = $null
  }
}
function ConvertTo-PowerShellSingleQuotedLiteral {
  param([string]$Value)

  return "'" + $Value.Replace("'", "''") + "'"
}

function Invoke-CodexExecWithIdleTimeout {
  param(
    [string]$Model,
    [string]$OutputLastMessageFile,
    [string]$Prompt,
    [string]$Label
  )

  $promptFile = Join-Path ([System.IO.Path]::GetTempPath()) "afk-ralph-prompt-$PID-$([System.Guid]::NewGuid().ToString('N')).txt"
  $stdoutFile = Join-Path ([System.IO.Path]::GetTempPath()) "afk-ralph-codex-$PID-$([System.Guid]::NewGuid().ToString('N')).out"
  $stderrFile = Join-Path ([System.IO.Path]::GetTempPath()) "afk-ralph-codex-$PID-$([System.Guid]::NewGuid().ToString('N')).err"
  Set-Content -LiteralPath $promptFile -Value $Prompt -NoNewline

  $promptLiteral = ConvertTo-PowerShellSingleQuotedLiteral -Value $promptFile
  $repoLiteral = ConvertTo-PowerShellSingleQuotedLiteral -Value $repoRoot
  $outputLiteral = ConvertTo-PowerShellSingleQuotedLiteral -Value $OutputLastMessageFile
  $modelLiteral = ConvertTo-PowerShellSingleQuotedLiteral -Value $Model
  $sandboxArgumentText = ''
  $sandboxCommandSummary = ''
  if (-not [string]::IsNullOrWhiteSpace($CodexSandboxMode)) {
    $sandboxModeLiteral = ConvertTo-PowerShellSingleQuotedLiteral -Value $CodexSandboxMode
    $sandboxArgumentText = "--sandbox $sandboxModeLiteral "
    $sandboxCommandSummary = "--sandbox $CodexSandboxMode "
  }
  $command = @"
`$promptText = Get-Content -LiteralPath $promptLiteral -Raw
& codex exec $sandboxArgumentText--model $modelLiteral --cd $repoLiteral --output-last-message $outputLiteral `$promptText
exit `$LASTEXITCODE
"@

  try {
    $processResult = Invoke-ProcessWithIdleTimeout -FilePath 'powershell' -ArgumentList @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-Command', $command) -WorkingDirectory $repoRoot -StdoutFile $stdoutFile -StderrFile $stderrFile -Label $Label
    $commandOutput = Read-TempTextFile -Path $stdoutFile
    $commandError = Read-TempTextFile -Path $stderrFile

    if (-not [string]::IsNullOrWhiteSpace($commandOutput)) {
      Write-Host $commandOutput
    }
    if (-not [string]::IsNullOrWhiteSpace($commandError)) {
      Write-Host $commandError
    }

    return [pscustomobject]@{
      Label = $Label
      ExitCode = $processResult.ExitCode
      TimedOut = $processResult.TimedOut
      Canceled = $processResult.Canceled
      FailedFast = $processResult.FailedFast
      FailFastReason = $processResult.FailFastReason
      IdleTimedOut = $processResult.IdleTimedOut
      Output = $commandOutput
      Error = $commandError
      Command = "codex exec $sandboxCommandSummary--model $Model --cd $repoRoot --output-last-message $OutputLastMessageFile <prompt>"
    }
  } finally {
    Remove-Item -LiteralPath $promptFile -ErrorAction SilentlyContinue
    Remove-Item -LiteralPath $stdoutFile -ErrorAction SilentlyContinue
    Remove-Item -LiteralPath $stderrFile -ErrorAction SilentlyContinue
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

function Write-CommandPolicyFailureReport {
  param(
    [string]$Label,
    [string]$Command,
    [string]$Reason,
    [string]$CommandOutput,
    [string]$CommandError,
    [string]$RalphResult = ''
  )

  $body = @"
A spawned command was stopped early because the nested Codex session reported an environment state that cannot produce a valid implementation pass.

## Reason

$Reason

## Command Label

$Label

## Command

~~~powershell
$Command
~~~

## Command Output

~~~text
$CommandOutput
~~~

## Command Error

~~~text
$CommandError
~~~
"@

  if (-not [string]::IsNullOrWhiteSpace($RalphResult)) {
    $body = "$body`r`n`r`n## Ralph Final Response`r`n`r`n$RalphResult"
  }

  Write-RalphReport -Title 'AFK Ralph command policy failure' -Body $body
}

function Exit-CommandPolicyFailure {
  param(
    [string]$Label,
    [string]$Command,
    [string]$Reason,
    [string]$CommandOutput,
    [string]$CommandError,
    [string]$RalphResult = ''
  )

  Write-CommandPolicyFailureReport -Label $Label -Command $Command -Reason $Reason -CommandOutput $CommandOutput -CommandError $CommandError -RalphResult $RalphResult
  Write-TotalRuntime -StartedAt $runStartedAt
  Write-Error "AFK Ralph command policy failure: $Reason"
  exit 125
}
function Write-CommandCancellationReport {
  param(
    [string]$Label,
    [string]$Command,
    [string]$CommandOutput,
    [string]$CommandError,
    [string]$RalphResult = ''
  )

  $body = @"
The wrapper received Ctrl+C while a spawned command was running. It stopped the active process tree and exited with code 130.

## Command Label

$Label

## Command

~~~powershell
$Command
~~~

## Command Output

~~~text
$CommandOutput
~~~

## Command Error

~~~text
$CommandError
~~~
"@

  if (-not [string]::IsNullOrWhiteSpace($RalphResult)) {
    $body = "$body`r`n`r`n## Ralph Final Response`r`n`r`n$RalphResult"
  }

  Write-RalphReport -Title 'AFK Ralph command cancellation' -Body $body
}

function Exit-CommandCancellation {
  param(
    [string]$Label,
    [string]$Command,
    [string]$CommandOutput,
    [string]$CommandError,
    [string]$RalphResult = ''
  )

  Write-CommandCancellationReport -Label $Label -Command $Command -CommandOutput $CommandOutput -CommandError $CommandError -RalphResult $RalphResult
  Write-TotalRuntime -StartedAt $runStartedAt
  Write-Error "AFK Ralph command cancelled by user: $Label"
  exit 130
}
function Write-CommandIdleTimeoutReport {
  param(
    [string]$Label,
    [string]$Command,
    [string]$CommandOutput,
    [string]$CommandError,
    [string]$RalphResult = ''
  )

  $body = @"
A spawned command produced no output for $CommandIdleTimeoutSeconds second(s). The wrapper stopped the process tree so AFK Ralph does not wait forever.

## Command Label

$Label

## Command

~~~powershell
$Command
~~~

## Command Output

~~~text
$CommandOutput
~~~

## Command Error

~~~text
$CommandError
~~~
"@

  if (-not [string]::IsNullOrWhiteSpace($RalphResult)) {
    $body = "$body`r`n`r`n## Ralph Final Response`r`n`r`n$RalphResult"
  }

  Write-RalphReport -Title 'AFK Ralph command idle timeout' -Body $body
}

function Exit-ControlledCommandFailure {
  param(
    [object]$ProcessResult,
    [string]$Command,
    [AllowNull()][string]$CommandOutput = $null,
    [AllowNull()][string]$CommandError = $null,
    [string]$RalphResult = '',
    [string]$IdleTimeoutErrorMessage = '',
    [bool]$ExitOnIdleTimeout = $true
  )

  if ($null -eq $ProcessResult) {
    return
  }

  if ($null -eq $CommandOutput) {
    $CommandOutput = [string]$ProcessResult.Output
  }
  if ($null -eq $CommandError) {
    $CommandError = [string]$ProcessResult.Error
  }

  if ($ProcessResult.FailedFast) {
    Exit-CommandPolicyFailure -Label $ProcessResult.Label -Command $Command -Reason $ProcessResult.FailFastReason -CommandOutput $CommandOutput -CommandError $CommandError -RalphResult $RalphResult
  }

  if ($ProcessResult.Canceled) {
    Exit-CommandCancellation -Label $ProcessResult.Label -Command $Command -CommandOutput $CommandOutput -CommandError $CommandError -RalphResult $RalphResult
  }

  if ($ProcessResult.TimedOut -and $ExitOnIdleTimeout) {
    Write-CommandIdleTimeoutReport -Label $ProcessResult.Label -Command $Command -CommandOutput $CommandOutput -CommandError $CommandError -RalphResult $RalphResult
    Write-TotalRuntime -StartedAt $runStartedAt
    if ([string]::IsNullOrWhiteSpace($IdleTimeoutErrorMessage)) {
      $IdleTimeoutErrorMessage = "Command produced no output for $CommandIdleTimeoutSeconds second(s): $Command"
    }
    Write-Error $IdleTimeoutErrorMessage
    exit $ProcessResult.ExitCode
  }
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
  $breakdownProcess = Invoke-CodexExecWithIdleTimeout -Model 'gpt-5.5' -OutputLastMessageFile $breakdownResultFile -Prompt $breakdownPrompt -Label "issue breakdown planner: $relativeIssuePath"
  Exit-ControlledCommandFailure -ProcessResult $breakdownProcess -Command $breakdownProcess.Command -RalphResult $RalphResult -ExitOnIdleTimeout $false

  if ($breakdownProcess.TimedOut) {
    return "Issue breakdown planner produced no output for $relativeIssuePath after $CommandIdleTimeoutSeconds second(s)."
  }

  $breakdownExitCode = $breakdownProcess.ExitCode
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

  Push-Location -LiteralPath $repoRoot
  try {
    $commandIndex = 0
    foreach ($verifyCommand in $VerifyCommands) {
      $commandIndex++
      Write-Output "Verifying completion: $verifyCommand"

      $stdoutFile = Join-Path ([System.IO.Path]::GetTempPath()) "afk-ralph-verify-$PID-$commandIndex.out"
      $stderrFile = Join-Path ([System.IO.Path]::GetTempPath()) "afk-ralph-verify-$PID-$commandIndex.err"
      $process = Invoke-ProcessWithIdleTimeout -FilePath 'powershell' -ArgumentList @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-Command', $verifyCommand) -WorkingDirectory (Get-Location).Path -StdoutFile $stdoutFile -StderrFile $stderrFile -Label "verification command: $verifyCommand"
      $commandOutput = Read-TempTextFile -Path $stdoutFile
      $commandError = Read-TempTextFile -Path $stderrFile

      if (-not [string]::IsNullOrWhiteSpace($commandOutput)) {
        Write-Host $commandOutput
      }
      if (-not [string]::IsNullOrWhiteSpace($commandError)) {
        Write-Host $commandError
      }

      Exit-ControlledCommandFailure -ProcessResult $process -Command $verifyCommand -CommandOutput $commandOutput -CommandError $commandError -RalphResult $RalphResult -IdleTimeoutErrorMessage "Verification command produced no output for $CommandIdleTimeoutSeconds second(s): $verifyCommand"
      if ($process.ExitCode -ne 0) {
        $body = @"
Ralph claimed completion, but verification failed.

## Failed Command

~~~powershell
$verifyCommand
~~~

## Exit Code

$($process.ExitCode)

## Command Output

~~~text
$commandOutput
~~~

## Command Error

~~~text
$commandError
~~~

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
  $issueReviewProcess = Invoke-CodexExecWithIdleTimeout -Model 'gpt-5.5' -OutputLastMessageFile $issueReviewResultFile -Prompt $issueReviewPrompt -Label "issue completion audit: $relativeIssuePath"
  Exit-ControlledCommandFailure -ProcessResult $issueReviewProcess -Command $issueReviewProcess.Command -RalphResult $RalphResult -IdleTimeoutErrorMessage "LLM issue completion audit produced no output for $CommandIdleTimeoutSeconds second(s)."

  $issueReviewExitCode = $issueReviewProcess.ExitCode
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
Command rules for this AFK wrapper:
- Do not inspect MEMORY.md, memory_summary.md, raw_memories.md, or extensions unless the selected PRD explicitly requires memory-repo work.
- Do not invoke powershell.exe -Command explicitly.
- Keep shell commands on one physical line; do not put line breaks inside quoted rg/search patterns.
- Do not use pipelines, ForEach-Object, Select-Object, command substitution, or wildcard searches that can expand into generated output.
- Prefer direct bounded commands such as rg --files path, rg -n pattern path, Get-Content -LiteralPath path -Raw, and focused test commands.
- Do not search target directories or generated packages unless the issue explicitly requires that exact path.
- If a command is rejected as blocked by policy, or the session reports sandbox: read-only, stop immediately and output <promise>BLOCKED</promise> with the exact command and error.
Do not mark any issue or PRD complete unless its acceptance criteria are actually verified.
If tests cannot run because of sandboxing, permissions, policy blocking, read-only sandbox, or tool startup errors, do not mark complete; output <promise>BLOCKED</promise> with the exact command and error.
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

Enable-AfkRalphCancellation

try {
for ($i = 1; $i -le $Iterations; $i++) {
  $resultFile = Join-Path ([System.IO.Path]::GetTempPath()) "afk-ralph-$PID-$i.txt"

  $ralphProcess = Invoke-CodexExecWithIdleTimeout -Model 'gpt-5.4-mini' -OutputLastMessageFile $resultFile -Prompt $prompt -Label "implementation iteration $i"
  Exit-ControlledCommandFailure -ProcessResult $ralphProcess -Command $ralphProcess.Command -IdleTimeoutErrorMessage "Implementation agent produced no output for $CommandIdleTimeoutSeconds second(s) during iteration $i." -ExitOnIdleTimeout $false
  if ($ralphProcess.IdleTimedOut) {
    Write-CommandIdleTimeoutReport -Label $ralphProcess.Label -Command $ralphProcess.Command -CommandOutput $ralphProcess.Output -CommandError $ralphProcess.Error
    if ($i -lt $Iterations) {
      Write-Output 'Implementation iteration idle timed out. Continuing to next iteration.'
      continue
    }

    Write-TotalRuntime -StartedAt $runStartedAt
    Write-Error "Implementation agent produced no output for $CommandIdleTimeoutSeconds second(s) during iteration $i."
    exit $ralphProcess.ExitCode
  }

  $exitCode = $ralphProcess.ExitCode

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
      $reviewProcess = Invoke-CodexExecWithIdleTimeout -Model 'gpt-5.5' -OutputLastMessageFile $reviewResultFile -Prompt $reviewPrompt -Label 'PRD completion audit'
      Exit-ControlledCommandFailure -ProcessResult $reviewProcess -Command $reviewProcess.Command -RalphResult $result -IdleTimeoutErrorMessage "LLM completion audit produced no output for $CommandIdleTimeoutSeconds second(s)."

      $reviewExitCode = $reviewProcess.ExitCode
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
  Disable-AfkRalphCancellation
  Restore-EnvironmentVariable -Name 'CODEX_ACCESS_TOKEN' -Value $previousCodexAccessToken
  Restore-EnvironmentVariable -Name 'OPENAI_API_KEY' -Value $previousOpenAiApiKey
}
