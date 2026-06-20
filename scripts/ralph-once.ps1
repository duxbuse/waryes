param(
  [Parameter(Mandatory = $true)]
  [string]$PrdPath,
  [string]$ProgressPath = 'progress.txt'
)

$prompt = @"
@$PrdPath @$ProgressPath
1. Read the selected PRD and progress file.
2. Find the next incomplete task in that PRD and implement it.
3. Do not run git add, git commit, git push, or any other git write command. The wrapper or user owns commits after validation.
4. Update the selected PRD and progress file with what you did.
ONLY DO ONE TASK AT A TIME.
Do not mark an issue or PRD complete unless every listed acceptance criterion is verified.
If tests cannot run because of sandboxing, permissions, or tool startup errors, do not mark complete; report the exact command and error as blocked.
"@

codex exec --sandbox workspace-write --model gpt-5.4-mini $prompt