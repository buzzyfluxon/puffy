# Runs the tests of the widgets program and says on GitHub, for everybody to
# read, which one failed and why. Some of them depend on how fast Windows
# answers, so a failure gets a second chance, and is reported either way.
$ErrorActionPreference = 'Continue'
Set-Location (Join-Path $PSScriptRoot '../vendor/smooth')
foreach ($level in 'warning', 'error') {
  $lines = @(cargo test --workspace --locked --no-fail-fast 2>&1 | ForEach-Object { "$_" } | Tee-Object -Variable all | ForEach-Object { Write-Host $_; $_ })
  if ($LASTEXITCODE -eq 0) { exit 0 }
  $found = $false
  for ($i = 0; $i -lt $lines.Count; $i++) {
    if ($lines[$i] -match 'panicked at|^error(\[|:)') {
      $found = $true
      $text = ($lines[$i..([Math]::Min($i + 4, $lines.Count - 1))] -join "`n").Replace('%', '%25').Replace("`r", '').Replace("`n", '%0A')
      Write-Host "::$level title=Widget test::$text"
    }
  }
  if (-not $found) { Write-Host "::$level title=Widget test::It ended with $LASTEXITCODE without saying why." }
}
exit 1
