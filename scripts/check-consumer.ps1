param([switch]$SkipInstall)
$ErrorActionPreference = 'Stop'
$repoRoot = (Resolve-Path "$PSScriptRoot/..").Path
$scratch = Join-Path $repoRoot ('target/consumer-' + [guid]::NewGuid().ToString('N'))
$snapshot = Join-Path $scratch 'source'
$consumer = Join-Path $scratch 'consumer'
New-Item -ItemType Directory -Path $snapshot, "$consumer/src" -Force | Out-Null
function Invoke-Checked([string]$Program, [string[]]$Arguments) {
    & $Program @Arguments
    if ($LASTEXITCODE -ne 0) { throw "$Program failed ($LASTEXITCODE)" }
}
# Copy source only. No ignored credentials, sessions, build output, or repository history.
$files = & git -C $repoRoot ls-files --cached --others --exclude-standard
if ($LASTEXITCODE -ne 0) { throw 'Cannot enumerate source' }
foreach ($file in $files) {
    if ($file -match '(^|/)(target|\.git)/|\.session($|-)|(^|/)\.env($|\.)') { throw 'Secret/build path in source inventory' }
    $source = Join-Path $repoRoot $file
    if (!(Test-Path -LiteralPath $source -PathType Leaf)) { continue }
    if ((Get-Item -LiteralPath $source -Force).Attributes -band [IO.FileAttributes]::ReparsePoint) { throw 'Source reparse point rejected' }
    $target = Join-Path $snapshot $file
    New-Item -ItemType Directory -Path (Split-Path $target) -Force | Out-Null
    Copy-Item -LiteralPath $source -Destination $target
}
Invoke-Checked git @('-C', $snapshot, 'init', '--quiet')
Invoke-Checked git @('-C', $snapshot, '-c', 'core.autocrlf=false', 'add', '--all')
Invoke-Checked git @('-C', $snapshot, '-c', 'user.name=Local verification', '-c', 'user.email=verify@example.invalid', '-c', 'commit.gpgsign=false', 'commit', '--quiet', '-m', 'Isolated source verification')
$revision = (& git -C $snapshot rev-parse HEAD).Trim()
$uri = ([uri]('file:///' + $snapshot.Replace('\', '/').TrimStart('/') + '/')).AbsoluteUri
$manifest = [IO.File]::ReadAllText("$repoRoot/tests/git-consumer/Cargo.toml.in").Replace('REPOSITORY_URL', $uri).Replace('REPOSITORY_REV', $revision)
[IO.File]::WriteAllText("$consumer/Cargo.toml", $manifest)
Copy-Item -LiteralPath "$repoRoot/tests/git-consumer/main.rs" -Destination "$consumer/src/main.rs"
# Each candidate gets a clean target directory; shared install fingerprints can hide stale APIs.
$env:CARGO_TARGET_DIR = "$scratch/build"
Push-Location $consumer
try {
    Invoke-Checked cargo @('generate-lockfile')
    Invoke-Checked cargo @('run', '--locked')
    if (!$SkipInstall) {
        Invoke-Checked cargo @('install', '--git', $uri, '--rev', $revision, '--locked', '--root', "$scratch/install", 'sgram')
        $binary = if ($env:OS -eq 'Windows_NT') { 'sgram.exe' } else { 'sgram' }
        Invoke-Checked "$scratch/install/bin/$binary" @('--version')
        Invoke-Checked "$scratch/install/bin/$binary" @('help')
    }
} finally { Pop-Location }
Write-Output "PASS: isolated Git consumer in $scratch"
