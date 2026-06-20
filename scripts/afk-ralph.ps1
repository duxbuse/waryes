param(
  [int]$Iterations = 1
)

if ($Iterations -lt 1) {
  throw 'Iterations must be at least 1.'
}

$prompt = @'
@PRD.md @progress.txt
1. Find the highest-priority task and implement it.
2. Run your tests and type checks.
3. Update the PRD with what was done.
4. Append your progress to progress.txt.
5. Commit your changes.
ONLY WORK ON A SINGLE TASK.
If the PRD is complete, output <promise>COMPLETE</promise>.
'@

$repoRoot = Split-Path $PSScriptRoot -Parent
$previousCodexAccessToken = $env:CODEX_ACCESS_TOKEN
$previousOpenAiApiKey = $env:OPENAI_API_KEY

Remove-Item Env:CODEX_ACCESS_TOKEN -ErrorAction SilentlyContinue
Remove-Item Env:OPENAI_API_KEY -ErrorAction SilentlyContinue

for ($i = 1; $i -le $Iterations; $i++) {
  $resultFile = Join-Path ([System.IO.Path]::GetTempPath()) "afk-ralph-$PID-$i.txt"

  & codex exec --sandbox workspace-write --model gpt-5.4-mini --cd $repoRoot --output-last-message $resultFile $prompt

  $exitCode = $LASTEXITCODE

  if ($exitCode -ne 0) {
    exit $exitCode
  }

  $result = ''
  if (Test-Path $resultFile) {
    $result = (Get-Content $resultFile -Raw).TrimEnd()
    Remove-Item $resultFile -ErrorAction SilentlyContinue
  }

  if ($result -match '<promise>COMPLETE</promise>') {
    Write-Output "PRD complete after $i iterations."
    exit 0
  }
}
exit 0