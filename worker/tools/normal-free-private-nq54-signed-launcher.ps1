# Private NQ54 signed-only launcher, no token/secret input.
[CmdletBinding(DefaultParameterSetName='Prepare')]
param(
  [Parameter(Mandatory=$true,ParameterSetName='Prepare')][switch]$PrepareOnly,
  [Parameter(Mandatory=$true,ParameterSetName='SignedSession')][switch]$AuthorizedSignedSession,
  [Parameter(Mandatory=$true,ParameterSetName='SignedSession')][ValidatePattern('^[0-9a-f]{40}$')][string]$ExpectedCommit,
  [Parameter(Mandatory=$true,ParameterSetName='SignedSession')][ValidatePattern('^[0-9a-f]{64}$')][string]$ExpectedAuthoritySha256
)
$ErrorActionPreference='Stop'
Set-StrictMode -Version Latest
$directory=Join-Path ([IO.Path]::GetTempPath()) 'vietlawopen-nq54-controlled-one-shot'
$historical=Join-Path ([IO.Path]::GetTempPath()) 'vietlawopen-nd466-controlled-one-shot'
$owner=[Security.Principal.WindowsIdentity]::GetCurrent().User
$system=[Security.Principal.SecurityIdentifier]::new('S-1-5-18')
function Assert-PrivateDirectory([string]$directory) {
  $item=Get-Item -LiteralPath $directory -Force
  if(-not $item.PSIsContainer -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) {throw 'CONTROLLER_DIRECTORY_HOLD'}
  $acl=Get-Acl -LiteralPath $directory
  if(-not $acl.AreAccessRulesProtected -or $acl.GetOwner([Security.Principal.SecurityIdentifier]).Value -ne $owner.Value) {throw 'CONTROLLER_ACL_HOLD'}
  $rules=$acl.GetAccessRules($true,$true,[Security.Principal.SecurityIdentifier])
  $owned=$false
  foreach($rule in $rules){
    if($rule.IsInherited -or $rule.AccessControlType -ne [Security.AccessControl.AccessControlType]::Allow -or
       $rule.IdentityReference.Value -notin @($owner.Value,$system.Value)) {throw 'CONTROLLER_ACL_HOLD'}
    if($rule.IdentityReference.Value -eq $owner.Value -and
       ($rule.FileSystemRights -band [Security.AccessControl.FileSystemRights]::FullControl) -eq [Security.AccessControl.FileSystemRights]::FullControl -and
       ($rule.InheritanceFlags -band [Security.AccessControl.InheritanceFlags]::ContainerInherit) -and
       ($rule.InheritanceFlags -band [Security.AccessControl.InheritanceFlags]::ObjectInherit)) {$owned=$true}
  }
  if(-not $owned){throw 'CONTROLLER_ACL_HOLD'}
}
if($PrepareOnly){
  if(-not (Test-Path -LiteralPath $directory)){
    $acl=[Security.AccessControl.DirectorySecurity]::new()
    $acl.SetOwner($owner)
    $acl.SetAccessRuleProtection($true,$false)
    foreach($sid in @($owner,$system)){
      $rule=[Security.AccessControl.FileSystemAccessRule]::new($sid,'FullControl','ContainerInherit,ObjectInherit','None','Allow')
      $acl.AddAccessRule($rule)
    }
    # Windows PowerShell 5.1 supports atomic CreateDirectory(path,DirectorySecurity).
    # Fail closed on an unsupported runtime rather than create a public ACL.
    [void][IO.Directory]::CreateDirectory($directory,$acl)
  }
  Assert-PrivateDirectory $directory
  Write-Output 'NORMAL_PRIVATE_DIRECTORY_READY'
  exit 0
}

if(-not $AuthorizedSignedSession){throw 'NORMAL_PRIVATE_LAUNCHER_OFF'}
Assert-PrivateDirectory $directory
Assert-PrivateDirectory $historical
$repo=(Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..\..')).Path
Push-Location $repo
try{
  $actual=(& git rev-parse HEAD)
  if($LASTEXITCODE -ne 0 -or $actual -ne $ExpectedCommit){throw 'CONTROLLER_RELEASE_HOLD'}
  $dirty=@(& git status --porcelain)
  if($LASTEXITCODE -ne 0 -or $dirty.Count -ne 0){throw 'CONTROLLER_RELEASE_HOLD'}
}finally{Pop-Location}
$packetName='reviewed-signed-session-authority.json'
$packet=Join-Path $directory $packetName
$packetItem=Get-Item -LiteralPath $packet -Force
if($packetItem.PSIsContainer -or ($packetItem.Attributes -band [IO.FileAttributes]::ReparsePoint) -or $packetItem.Length -gt 16384){throw 'CONTROLLER_PACKET_HOLD'}
$packetAcl=Get-Acl -LiteralPath $packet
if($packetAcl.GetOwner([Security.Principal.SecurityIdentifier]).Value -ne $owner.Value){throw 'CONTROLLER_PACKET_ACL_HOLD'}
foreach($rule in $packetAcl.GetAccessRules($true,$true,[Security.Principal.SecurityIdentifier])){
  if($rule.AccessControlType -ne [Security.AccessControl.AccessControlType]::Allow -or $rule.IdentityReference.Value -notin @($owner.Value,$system.Value)){throw 'CONTROLLER_PACKET_ACL_HOLD'}
}

$node='C:\nvm\v24.14.1\node.exe'
$entry=Join-Path $PSScriptRoot 'normal-free-private-signed-session.mjs'
if(-not (Test-Path -LiteralPath $node -PathType Leaf)){throw 'CONTROLLER_RUNTIME_HOLD'}
Push-Location $repo
try{& $node $entry 'AUTHORIZED_NQ54_SIGNED_INTERNAL_SESSION_V1' $directory $ExpectedAuthoritySha256; $code=$LASTEXITCODE}
finally{Pop-Location}
exit $code
