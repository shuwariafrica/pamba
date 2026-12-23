<#
.SYNOPSIS
    Does each file of steps beside it with a real pointer and real keys, and says which did not show what they must.

.DESCRIPTION
    Run on the signed-in desktop, under Windows PowerShell 5.1, once the programs the steps name are built. Each file of
    steps/ is a thing a person did, with what she must then see, done by hand.ps1. The report has a line for each, `ok`
    or `FAIL` with the step it stopped at. It ends with 0 where all are ok and 1 where any is not.

.PARAMETER Programs
    The folder the programs were built in, such as target\debug.

.PARAMETER Report
    The file the report is written to.
#>
[CmdletBinding()]
[OutputType([void])]
param(
    [Parameter(Mandatory)]
    [ValidateScript({ Test-Path -LiteralPath $_ -PathType Container })]
    [string] $Programs,

    [Parameter(Mandatory)]
    [ValidateNotNullOrEmpty()]
    [string] $Report
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$hand = Join-Path $PSScriptRoot 'hand.ps1'
$out = [System.IO.Path]::GetTempFileName()
$failed = 0
$files = @(Get-ChildItem -LiteralPath (Join-Path $PSScriptRoot 'steps') -Filter '*.steps' | Sort-Object -Property Name)
$lines = [System.Collections.Generic.List[string]]::new()
try {
    foreach ($file in $files) {
        Clear-Content -LiteralPath $out
        # A hand in a process of its own, so that one that stops leaves nothing to the next.
        $given = '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', $hand, '-Steps', $file.FullName, '-Out', $out, '-Programs', $Programs
        & {
            $ErrorActionPreference = 'Continue'
            powershell.exe @given 2>&1
        } | Out-Null
        if ($LASTEXITCODE -eq 0) {
            $lines.Add("ok   $($file.BaseName)")
        } else {
            $failed++
            $why = @(Get-Content -LiteralPath $out | Where-Object { $_ -match '^stopped at' }) -join ' '
            $lines.Add("FAIL $($file.BaseName): $(if ($why) { $why } else { "the hand ended with $LASTEXITCODE and said nothing" })")
        }
    }
} finally {
    $lines.Add("$($files.Count) files of steps, $failed failed")
    Set-Content -LiteralPath $Report -Value $lines -Encoding utf8
    Remove-Item -LiteralPath $out
}
if ($failed -gt 0 -or $files.Count -eq 0) { exit 1 }
