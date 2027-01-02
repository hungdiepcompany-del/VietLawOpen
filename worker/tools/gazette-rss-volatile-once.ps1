# Explicitly invoked by the authorized local operator only. No scheduler.
param(
 [Parameter(Mandatory=$true)][ValidatePattern('^[a-f0-9]{64}$')][string]$ApprovalSha256,
 [Parameter(Mandatory=$true)][ValidatePattern('^[a-f0-9]{64}$')][string]$ParserSha256,
 [Parameter(Mandatory=$true)][long]$ExpiresAtUtc
)
$ErrorActionPreference='Stop'
$pin='bdd9a434d5eb58e42f79011ccbe7faaae0644b8c418b01accafa212ddb00b145'
function Hash-Bytes([byte[]]$Bytes) {
 $h=[Security.Cryptography.SHA256]::Create()
 try { ([BitConverter]::ToString($h.ComputeHash($Bytes))).Replace('-','').ToLowerInvariant() } finally { $h.Dispose() }
}
function Hash-File([string]$File) {
 $h=[Security.Cryptography.SHA256]::Create();$s=[IO.File]::OpenRead($File)
 try { ([BitConverter]::ToString($h.ComputeHash($s))).Replace('-','').ToLowerInvariant() } finally { $s.Dispose();$h.Dispose() }
}
function Assert-NonReparse([string]$Path) {
 $item=Get-Item -LiteralPath $Path -Force
 while ($item) {
  if (($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) {throw 'HOLD_REPARSE'}
  $item=if ($item -is [IO.DirectoryInfo]) {$item.Parent} else {$item.Directory}
 }
}
$repo=[IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..\..'))
$policy=Join-Path $repo 'docs\source-rights\gazette-rss\policy-draft-20270102.json'
$parser=Join-Path $repo 'target\release\examples\gazette_rss_discovery.exe'
Assert-NonReparse $policy; Assert-NonReparse $parser
if ((Hash-File $policy) -ne $pin -or (Hash-File $parser) -ne $ParserSha256) {throw 'HOLD_DIGEST'}
$now=[DateTimeOffset]::UtcNow.ToUnixTimeSeconds()
if ($ExpiresAtUtc -le $now -or $ExpiresAtUtc-$now -gt 300 -or [Console]::IsInputRedirected -or [Console]::IsOutputRedirected) {throw 'HOLD_APPROVAL_OR_TERMINAL'}
$owner=[Security.Principal.WindowsIdentity]::GetCurrent().User
$system=[Security.Principal.SecurityIdentifier]::new('S-1-5-18')
$dir=Join-Path $env:LOCALAPPDATA 'VietLawOpen-Rss-Private'
Assert-NonReparse $env:LOCALAPPDATA
if (!(Test-Path -LiteralPath $dir)) {
 [IO.Directory]::CreateDirectory($dir)|Out-Null
 Assert-NonReparse $dir
 $acl=[Security.AccessControl.DirectorySecurity]::new()
 $acl.SetOwner($owner);$acl.SetAccessRuleProtection($true,$false)
 foreach ($sid in @($owner,$system)) {
  $rule=[Security.AccessControl.FileSystemAccessRule]::new($sid,'FullControl','ContainerInherit,ObjectInherit','None','Allow')
  $acl.AddAccessRule($rule)
 }
 Set-Acl -LiteralPath $dir -AclObject $acl
}
Assert-NonReparse $dir
$acl=Get-Acl -LiteralPath $dir
if (!$acl.AreAccessRulesProtected -or $acl.GetOwner([Security.Principal.SecurityIdentifier]).Value -ne $owner.Value) {throw 'HOLD_OWNER_ACL'}
$rules=$acl.GetAccessRules($true,$true,[Security.Principal.SecurityIdentifier])
foreach($r in $rules) {
 if ($r.IsInherited -or $r.IdentityReference.Value -notin @($owner.Value,$system.Value) -or $r.AccessControlType -ne 'Allow') {throw 'HOLD_ACL'}
}
if ($rules.Count -ne 2) {throw 'HOLD_ACL_RULES'}
$marker=Join-Path $dir 'gazette-first-reservation.json'
$now=[DateTimeOffset]::UtcNow.ToUnixTimeSeconds()
if ($ExpiresAtUtc -le $now) {throw 'HOLD_EXPIRED'}
$meta=[ordered]@{schema=1;status='reserved';policy_sha256=$pin;approval_sha256=$ApprovalSha256;parser_sha256=$ParserSha256;reserved_at_utc=$now;expires_at_utc=$ExpiresAtUtc}
$raw=[Text.UTF8Encoding]::new($false).GetBytes(($meta|ConvertTo-Json -Compress))
# Never overwrite/delete the durable reservation or restart after uncertainty.
$stream=[IO.File]::Open($marker,[IO.FileMode]::CreateNew,[IO.FileAccess]::Write,[IO.FileShare]::None)
try {$stream.Write($raw,0,$raw.Length);$stream.Flush($true)} finally {$stream.Dispose()}
Assert-NonReparse $marker
$markerHash=Hash-Bytes $raw
$node=(Get-Command node -CommandType Application -ErrorAction Stop).Source
& $node (Join-Path $repo 'worker\ops\gazette-rss-local-volatile.mjs') --approved-local-once $markerHash
exit $LASTEXITCODE
