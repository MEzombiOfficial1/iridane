$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot

$cargo = (Get-Command cargo -ErrorAction SilentlyContinue).Source
if (-not $cargo) { $cargo = "$env:USERPROFILE\.cargo\bin\cargo.exe" }

$registry = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { "$env:USERPROFILE\.cargo" }
$env:CARGO_ENCODED_RUSTFLAGS = @(
    "--remap-path-prefix=$env:USERPROFILE=home"
    "--remap-path-prefix=$registry=cargo"
    "--remap-path-prefix=$PSScriptRoot=iridane"
) -join [char]0x1f

function Invoke-Cargo {
    & $cargo @args
    if ($LASTEXITCODE -ne 0) { throw "cargo $args failed" }
}

$payload = "$PSScriptRoot\target\payload"
$release = "$PSScriptRoot\release"
New-Item -ItemType Directory -Force $payload, $release | Out-Null

Invoke-Cargo build --release -p iridane
Copy-Item target\release\iridane.exe "$payload\Iridane.exe" -Force
Copy-Item LICENSE, THIRD-PARTY.md $payload -Force

$env:IRIDANE_PAYLOAD = $payload
Invoke-Cargo build --release -p iridane-setup
Copy-Item target\release\iridane-setup.exe $release -Force

foreach ($file in "$payload\Iridane.exe", "$release\iridane-setup.exe") {
    $text = [Text.Encoding]::GetEncoding(28591).GetString([IO.File]::ReadAllBytes($file))
    if ($text.Contains("\Users\$env:USERNAME")) { throw "$file contains a local path" }
}

Get-Item "$release\iridane-setup.exe" | Select-Object Name, Length
