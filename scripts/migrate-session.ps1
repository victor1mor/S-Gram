param([Parameter(Mandatory=$true)][string]$Source, [Parameter(Mandatory=$true)][string]$Destination)
$ErrorActionPreference = 'Stop'
$sourcePath = (Resolve-Path -LiteralPath $Source).Path
$destinationPath = [IO.Path]::GetFullPath($Destination)
if (Test-Path -LiteralPath $destinationPath) { throw 'Destination already exists; nothing changed' }
if ((Get-Item -LiteralPath $sourcePath).Attributes -band [IO.FileAttributes]::ReparsePoint) { throw 'Source must not be a reparse point' }
foreach ($suffix in @('-wal', '-shm', '-journal')) {
    if (Test-Path -LiteralPath ($sourcePath + $suffix)) { throw 'Close all session clients and checkpoint SQLite before migrating' }
}
$owner = [Security.Principal.WindowsIdentity]::GetCurrent().User
$sourceAcl = (New-Object IO.FileInfo($sourcePath)).GetAccessControl()
if ($sourceAcl.GetOwner([Security.Principal.SecurityIdentifier]).Value -ne $owner.Value) { throw 'Source belongs to another account; have its owner migrate it' }
$sourceAcl.SetAccessRuleProtection($true, $false)
foreach ($rule in @($sourceAcl.Access)) { $sourceAcl.RemoveAccessRuleSpecific($rule) }
$sourceAcl.AddAccessRule((New-Object Security.AccessControl.FileSystemAccessRule($owner, 'FullControl', 'Allow')))
# Retain a protected original for recovery; never log or deserialize authorization material.
(New-Object IO.FileInfo($sourcePath)).SetAccessControl($sourceAcl)
$env:SGRAM_PRIVATE_PATH = $destinationPath
& "$PSScriptRoot/../sgram-session/src/storages/private_path.ps1"
$inputStream = [IO.File]::Open($sourcePath, 'Open', 'Read', 'None')
try {
    $outputStream = [IO.File]::Open($destinationPath, 'Open', 'Write', 'None')
    try { $inputStream.CopyTo($outputStream); $outputStream.Flush($true) } finally { $outputStream.Dispose() }
} finally { $inputStream.Dispose() }
function Get-Digest([string]$path) {
    $hash = [Security.Cryptography.SHA256]::Create()
    $file = [IO.File]::OpenRead($path)
    try { [Convert]::ToBase64String($hash.ComputeHash($file)) } finally { $file.Dispose(); $hash.Dispose() }
}
if ((Get-Digest $sourcePath) -ne (Get-Digest $destinationPath)) { throw 'Copy mismatch; original preserved' }
Write-Output 'Session migrated byte-for-byte to private storage; protected original preserved.'
