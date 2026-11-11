$ErrorActionPreference = 'Stop'
$sessionPath = $env:SGRAM_PRIVATE_PATH
$sessionParent = [IO.Path]::GetDirectoryName($sessionPath)
$sessionOwner = [Security.Principal.WindowsIdentity]::GetCurrent().User
$allowedOwners = @($sessionOwner.Value, 'S-1-5-18', 'S-1-5-32-544')
function Assert-Private($item) {
    if (($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) { throw 'Reparse point' }
    $acl = $item.GetAccessControl()
    if ($acl.GetOwner([Security.Principal.SecurityIdentifier]).Value -notin $allowedOwners) { throw 'Unexpected owner' }
    foreach ($rule in $acl.GetAccessRules($true, $true, [Security.Principal.SecurityIdentifier])) {
        if ($rule.AccessControlType -eq 'Allow' -and $rule.IdentityReference.Value -notin $allowedOwners) { throw 'Shared ACL' }
    }
}
if (![IO.Directory]::Exists($sessionParent)) {
    $acl = New-Object Security.AccessControl.DirectorySecurity
    $acl.SetAccessRuleProtection($true, $false)
    $acl.SetOwner($sessionOwner)
    $rule = New-Object Security.AccessControl.FileSystemAccessRule($sessionOwner, 'FullControl', 'ContainerInherit,ObjectInherit', 'None', 'Allow')
    $acl.AddAccessRule($rule)
    [IO.Directory]::CreateDirectory($sessionParent, $acl) | Out-Null
}
Assert-Private (New-Object IO.DirectoryInfo($sessionParent))
if (![IO.File]::Exists($sessionPath)) {
    $stream = [IO.File]::Open($sessionPath, 'CreateNew', 'Write', 'None')
    $stream.Dispose()
}
Assert-Private (New-Object IO.FileInfo($sessionPath))
