param(
    [Parameter(Mandatory = $true)]
    [string]$Member
)

$ErrorActionPreference = "Stop"
$root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$safeMember = ($Member.Trim() -replace '[^a-zA-Z0-9_-]', '_')
if ([string]::IsNullOrWhiteSpace($safeMember)) {
    throw "Ten thanh vien khong hop le."
}

$dateFolder = Get-Date -Format "yyyy-MM-dd"
$timeStamp = Get-Date -Format "HHmmss"
$dest = Join-Path $root "Backup\$dateFolder\$safeMember\$timeStamp"
New-Item -ItemType Directory -Force -Path $dest | Out-Null

foreach ($item in @("src", "Rule", "Read", "scripts", "Cargo.toml", "Cargo.lock", "README.md")) {
    $srcPath = Join-Path $root $item
    if (Test-Path $srcPath) {
        Copy-Item -Path $srcPath -Destination $dest -Recurse -Force
    }
}

Write-Host "Backup created at: $dest"
