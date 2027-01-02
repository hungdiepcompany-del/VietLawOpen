# Native interactive entry for the approved exact ND466 private trial.
[CmdletBinding(DefaultParameterSetName='Prepare')]
param(
  [Parameter(Mandatory=$true,ParameterSetName='Prepare')][switch]$PrepareOnly,
  [Parameter(Mandatory=$true,ParameterSetName='Trial')][switch]$AuthorizedTrial,
  [Parameter(Mandatory=$true,ParameterSetName='Upload')][switch]$AuthorizedVersionOnly,
  [Parameter(Mandatory=$true,ParameterSetName='SingleSession')][switch]$AuthorizedSingleSession,
  [Parameter(Mandatory=$true,ParameterSetName='SignedSession')][switch]$AuthorizedSignedSession,
  [Parameter(Mandatory=$true,ParameterSetName='Trial')][Parameter(Mandatory=$true,ParameterSetName='Upload')][Parameter(Mandatory=$true,ParameterSetName='SingleSession')][Parameter(Mandatory=$true,ParameterSetName='SignedSession')][ValidatePattern('^[0-9a-f]{40}$')][string]$ExpectedCommit,
  [Parameter(Mandatory=$true,ParameterSetName='Trial')][ValidatePattern('^[0-9a-f]{64}$')][string]$ExpectedBindingSha256,
  [Parameter(Mandatory=$true,ParameterSetName='Upload')][Parameter(Mandatory=$true,ParameterSetName='SingleSession')][ValidatePattern('^[0-9a-f]{64}$')][string]$ExpectedControlSha256,
  [Parameter(Mandatory=$true,ParameterSetName='SignedSession')][ValidatePattern('^[0-9a-f]{64}$')][string]$ExpectedAuthoritySha256
)
$ErrorActionPreference='Stop'
Set-StrictMode -Version Latest
$directory=Join-Path ([IO.Path]::GetTempPath()) 'vietlawopen-nd466-controlled-one-shot'
$owner=[Security.Principal.WindowsIdentity]::GetCurrent().User
$system=[Security.Principal.SecurityIdentifier]::new('S-1-5-18')
function Assert-PrivateDirectory {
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
  Assert-PrivateDirectory
  Write-Output 'NORMAL_PRIVATE_DIRECTORY_READY'
  exit 0
}
if(-not $AuthorizedTrial -and -not $AuthorizedVersionOnly -and -not $AuthorizedSingleSession -and -not $AuthorizedSignedSession){throw 'NORMAL_PRIVATE_LAUNCHER_OFF'}
Assert-PrivateDirectory
$repo=(Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..\..')).Path
Push-Location $repo
try{
  $actual=(& git rev-parse HEAD)
  if($LASTEXITCODE -ne 0 -or $actual -ne $ExpectedCommit){throw 'CONTROLLER_RELEASE_HOLD'}
  $dirty=@(& git status --porcelain)
  if($LASTEXITCODE -ne 0 -or $dirty.Count -ne 0){throw 'CONTROLLER_RELEASE_HOLD'}
}finally{Pop-Location}
$packetName=if($AuthorizedSignedSession){'reviewed-signed-session-authority.json'}elseif($AuthorizedSingleSession){'reviewed-upload-session2-packet.json'}elseif($AuthorizedVersionOnly){'reviewed-upload-packet.json'}else{'reviewed-controller-packet.json'}
$packet=Join-Path $directory $packetName
$packetItem=Get-Item -LiteralPath $packet -Force
if($packetItem.PSIsContainer -or ($packetItem.Attributes -band [IO.FileAttributes]::ReparsePoint) -or $packetItem.Length -gt 16384){throw 'CONTROLLER_PACKET_HOLD'}
$packetAcl=Get-Acl -LiteralPath $packet
if($packetAcl.GetOwner([Security.Principal.SecurityIdentifier]).Value -ne $owner.Value){throw 'CONTROLLER_PACKET_ACL_HOLD'}
foreach($rule in $packetAcl.GetAccessRules($true,$true,[Security.Principal.SecurityIdentifier])){
  if($rule.AccessControlType -ne [Security.AccessControl.AccessControlType]::Allow -or $rule.IdentityReference.Value -notin @($owner.Value,$system.Value)){throw 'CONTROLLER_PACKET_ACL_HOLD'}
}
$node='C:\nvm\v24.14.1\node.exe'
$entryName=if($AuthorizedSignedSession){'normal-free-private-signed-session.mjs'}elseif($AuthorizedSingleSession){'normal-free-private-single-session.mjs'}elseif($AuthorizedVersionOnly){'normal-free-private-version-upload.mjs'}else{'normal-free-private-launcher.mjs'}
$entryMode=if($AuthorizedSignedSession){'AUTHORIZED_ND466_SIGNED_INTERNAL_SESSION_V1'}elseif($AuthorizedSingleSession){'AUTHORIZED_ND466_SINGLE_SESSION_V1'}elseif($AuthorizedVersionOnly){'AUTHORIZED_ND466_VERSION_ONLY_V1'}else{'AUTHORIZED_ND466_NORMAL_TRIAL_V1'}
$entry=Join-Path $PSScriptRoot $entryName
if(-not (Test-Path -LiteralPath $node -PathType Leaf)){throw 'CONTROLLER_RUNTIME_HOLD'}
if($AuthorizedSignedSession){
  # No token or bearer input: only reviewed public authority path/hash travel
  # as arguments. INTERNAL signing key is generated nonexportable in Node.
  & $node $entry $entryMode $directory $ExpectedAuthoritySha256
  exit $LASTEXITCODE
}
# No plaintext shell arguments, environment variables, outputs or persistent
# token file. Use private local terminal, not remote tool inputs or transcript.
$tokenPrompt=if($AuthorizedVersionOnly -or $AuthorizedSingleSession){'CT Worker-only Editor short-lived API token (hidden)'}else{'CT Worker-only Content Read-Only API token (hidden)'}
$api=Read-Host $tokenPrompt -AsSecureString
$readOnly=$null
if($AuthorizedSingleSession){$readOnly=Read-Host 'Separate CT Worker-only Content Read-Only API token (hidden)' -AsSecureString}
$internal=Read-Host 'New trial-only 43+ character base64url INTERNAL bearer (hidden)' -AsSecureString
$p1=[IntPtr]::Zero;$p2=[IntPtr]::Zero;$p3=[IntPtr]::Zero;$proc=$null;$payload=$null;$payloadBytes=$null;$stream=$null;$a=$null;$b=$null;$r=$null
try{
  if($api.Length -lt 1 -or $internal.Length -lt 43 -or ($AuthorizedSingleSession -and $readOnly.Length -lt 1)){throw 'CONTROLLER_CUSTODY_HOLD'}
  $p1=[Runtime.InteropServices.Marshal]::SecureStringToBSTR($api)
  $p2=[Runtime.InteropServices.Marshal]::SecureStringToBSTR($internal)
  $a=[Runtime.InteropServices.Marshal]::PtrToStringBSTR($p1)
  $b=[Runtime.InteropServices.Marshal]::PtrToStringBSTR($p2)
  if($AuthorizedSingleSession){$p3=[Runtime.InteropServices.Marshal]::SecureStringToBSTR($readOnly);$r=[Runtime.InteropServices.Marshal]::PtrToStringBSTR($p3)}
  $payload=if($AuthorizedSingleSession){([ordered]@{directory=$directory;control_sha256=$ExpectedControlSha256;editor_token=$a;api_token=$r;internal_bearer=$b}|ConvertTo-Json -Compress)}elseif($AuthorizedVersionOnly){([ordered]@{directory=$directory;control_sha256=$ExpectedControlSha256;editor_token=$a;internal_bearer=$b}|ConvertTo-Json -Compress)}else{([ordered]@{directory=$directory;binding_sha256=$ExpectedBindingSha256;api_token=$a;internal_bearer=$b}|ConvertTo-Json -Compress)}
  $info=[Diagnostics.ProcessStartInfo]::new()
  $info.FileName=$node
  $info.Arguments='"'+$entry+'" '+$entryMode
  $info.WorkingDirectory=$repo
  $info.UseShellExecute=$false
  $info.RedirectStandardInput=$true
  # Windows PowerShell 5.1/.NET Framework has no StandardInputEncoding.
  # Use raw UTF-8 bytes on the redirected stream, never a shell argument.
  $proc=[Diagnostics.Process]::Start($info)
  $payloadBytes=[Text.UTF8Encoding]::new($false).GetBytes($payload)
  $stream=$proc.StandardInput.BaseStream
  $stream.Write($payloadBytes,0,$payloadBytes.Length)
  $stream.Flush()
  $stream.Close();$stream=$null
  [Array]::Clear($payloadBytes,0,$payloadBytes.Length);$payloadBytes=$null
  $a=$null;$b=$null;$r=$null;$payload=$null
  [Runtime.InteropServices.Marshal]::ZeroFreeBSTR($p1);$p1=[IntPtr]::Zero
  [Runtime.InteropServices.Marshal]::ZeroFreeBSTR($p2);$p2=[IntPtr]::Zero
  if($p3 -ne [IntPtr]::Zero){[Runtime.InteropServices.Marshal]::ZeroFreeBSTR($p3);$p3=[IntPtr]::Zero}
  $api.Dispose();$api=$null;$internal.Dispose();$internal=$null
  if($null -ne $readOnly){$readOnly.Dispose();$readOnly=$null}
  $proc.WaitForExit()
  if($proc.ExitCode -ne 0){throw 'NORMAL_PRIVATE_LAUNCHER_HOLD_NO_RETRY'}
}finally{
  if($null -ne $stream){$stream.Dispose()}
  if($null -ne $payloadBytes){[Array]::Clear($payloadBytes,0,$payloadBytes.Length)}
  if($p1 -ne [IntPtr]::Zero){[Runtime.InteropServices.Marshal]::ZeroFreeBSTR($p1)}
  if($p2 -ne [IntPtr]::Zero){[Runtime.InteropServices.Marshal]::ZeroFreeBSTR($p2)}
  if($p3 -ne [IntPtr]::Zero){[Runtime.InteropServices.Marshal]::ZeroFreeBSTR($p3)}
  $a=$null;$b=$null;$r=$null;$payload=$null
  if($null -ne $api){$api.Dispose()};if($null -ne $internal){$internal.Dispose()};if($null -ne $readOnly){$readOnly.Dispose()}
  if($proc){$proc.Dispose()}
}
