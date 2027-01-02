# Publisher-specific local custody only; never called by Worker/controller.
# Windows PowerShell 5.1; use a private, non-transcribed interactive console.
[CmdletBinding()]
param([switch]$Enroll)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$dataset = '45b767b6-eaba-450a-aae6-0077c11a2a84'
# Exact official nonsecret endpoint public path from publisher issuance.
# Observed default query is accepted for custody only, not execution authority.
$publicPath = '/cobra-service-data-product-server/api/dataproduct/portal-clients/retrieve-data/45b767b6-eaba-450a-aae6-0077c11a2a84'
$baseUri = 'https://data.hanoi.gov.vn' + $publicPath
$observedQuery = '?page=0&size=20'
# No time supplied: stop from start of expiry date in Hanoi (UTC+07).
$termEnd = [DateTimeOffset]::ParseExact('2028-01-02T00:00:00+07:00','yyyy-MM-ddTHH:mm:sszzz',[Globalization.CultureInfo]::InvariantCulture)
# Deliberately null until reviewed official endpoint, schema/projection, declaration,
# rights, zero-cost and rate evidence are admitted in a separately reviewed patch.
# Never accept an approval record from caller arguments, env, email or arbitrary file.
$approved = $null

function Assert-Approval {
  if ($null -eq $approved -or [DateTimeOffset]::UtcNow -ge $termEnd) { throw 'HANOI_APPROVAL_HOLD' }
  if ($approved.Dataset -cne $dataset -or $approved.PublicPath -cne $publicPath -or $approved.NoCost -ne $true -or
      $approved.MetadataOnly -ne $true -or $approved.RatePerMinute -le 0 -or
      $approved.DeclarationSha256 -cnotmatch '^[a-f0-9]{64}$' -or
      $approved.SchemaSha256 -cnotmatch '^[a-f0-9]{64}$' -or
      $approved.RightsSha256 -cnotmatch '^[a-f0-9]{64}$') { throw 'HANOI_APPROVAL_HOLD' }
}
function Assert-Endpoint([string]$value) {
  $parsed = $null
  if ($value -cne $baseUri -and $value -cne ($baseUri + $observedQuery)) { throw 'HANOI_ENDPOINT_HOLD' }
  if (-not [Uri]::TryCreate($value,[UriKind]::Absolute,[ref]$parsed) -or
      $parsed.Scheme -cne 'https' -or $parsed.Host -cne 'data.hanoi.gov.vn' -or
      -not $parsed.IsDefaultPort -or $parsed.UserInfo -or $parsed.Fragment -or
      ($parsed.Query -cne '' -and $parsed.Query -cne $observedQuery) -or
      $value -cne $parsed.AbsoluteUri -or $parsed.AbsolutePath -cne $publicPath -or
      $parsed.AbsolutePath -cne $approved.PublicPath -or
      $parsed.AbsolutePath -cnotmatch '^/[A-Za-z0-9_-]+(?:/[A-Za-z0-9_-]+)*$') {
    throw 'HANOI_ENDPOINT_HOLD'
  }
}
function Assert-Ancestors([string]$path) {
  $cursor = [IO.DirectoryInfo]::new($path)
  while ($null -ne $cursor) {
    if (-not $cursor.Exists -or ($cursor.Attributes -band [IO.FileAttributes]::ReparsePoint)) { throw 'HANOI_PATH_HOLD' }
    $cursor = $cursor.Parent
  }
}
function Assert-PrivateDirectory([string]$path) {
  Assert-Ancestors $path
  $acl = Get-Acl -LiteralPath $path
  if (-not $acl.AreAccessRulesProtected -or $acl.GetOwner([Security.Principal.SecurityIdentifier]).Value -ne $owner.Value) { throw 'HANOI_ACL_HOLD' }
  $rules = @($acl.GetAccessRules($true,$true,[Security.Principal.SecurityIdentifier]))
  if ($rules.Count -ne 1) { throw 'HANOI_ACL_HOLD' }
  $rule = $rules[0]
  if ($rule.IsInherited -or $rule.IdentityReference.Value -ne $owner.Value -or
      $rule.AccessControlType -ne [Security.AccessControl.AccessControlType]::Allow -or
      ($rule.FileSystemRights -band [Security.AccessControl.FileSystemRights]::FullControl) -ne [Security.AccessControl.FileSystemRights]::FullControl -or
      -not ($rule.InheritanceFlags -band [Security.AccessControl.InheritanceFlags]::ContainerInherit) -or
      -not ($rule.InheritanceFlags -band [Security.AccessControl.InheritanceFlags]::ObjectInherit)) { throw 'HANOI_ACL_HOLD' }
}
if (-not $Enroll) {
  if ([DateTimeOffset]::UtcNow -ge $termEnd) { Write-Output 'HANOI_TERM_EXPIRED_HOLD' }
  elseif ($null -eq $approved) { Write-Output 'HANOI_APPROVAL_HOLD' }
  else { Write-Output 'HANOI_LOCAL_CUSTODY_NOT_A_DISPATCH_AUTHORIZATION' }
  return
}
$endpoint = $null; $key = $null; $ptr = [IntPtr]::Zero; $plain = $null; $stream = $null
try {
  Assert-Approval
  if ($PSVersionTable.PSEdition -ne 'Desktop' -or [Console]::IsInputRedirected -or [Console]::IsOutputRedirected -or $Host.Name -ne 'ConsoleHost') { throw 'HANOI_PRIVATE_CONSOLE_HOLD' }
  $owner = [Security.Principal.WindowsIdentity]::GetCurrent().User
  $base = [Environment]::GetFolderPath([Environment+SpecialFolder]::LocalApplicationData)
  Assert-Ancestors $base
  $directory = Join-Path $base 'VietLawOpen-Hanoi-Publisher-Private'
  $repo = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..\..')).TrimEnd('\') + '\'
  if ([IO.Path]::GetFullPath($directory).StartsWith($repo,[StringComparison]::OrdinalIgnoreCase)) { throw 'HANOI_PATH_HOLD' }
  if (-not (Test-Path -LiteralPath $directory)) {
    $acl = [Security.AccessControl.DirectorySecurity]::new()
    $acl.SetOwner($owner)
    $acl.SetAccessRuleProtection($true,$false)
    $acl.AddAccessRule([Security.AccessControl.FileSystemAccessRule]::new($owner,'FullControl','ContainerInherit,ObjectInherit','None','Allow'))
    [void][IO.Directory]::CreateDirectory($directory,$acl)
  }
  Assert-PrivateDirectory $directory
  $file = Join-Path $directory 'publisher-current-user.dpapi.json'
  if (Test-Path -LiteralPath $file) { throw 'HANOI_EXISTING_CUSTODY_HOLD' }
  $endpoint = Read-Host 'Verified official endpoint (hidden)' -AsSecureString
  $ptr = [Runtime.InteropServices.Marshal]::SecureStringToBSTR($endpoint)
  $plain = [Runtime.InteropServices.Marshal]::PtrToStringBSTR($ptr)
  Assert-Endpoint $plain
  [Runtime.InteropServices.Marshal]::ZeroFreeBSTR($ptr); $ptr = [IntPtr]::Zero; $plain = $null
  $key = Read-Host 'Dataset-specific key (hidden)' -AsSecureString
  if ($key.Length -lt 1 -or $key.Length -gt 4096) { throw 'HANOI_KEY_HOLD' }
  Assert-Approval
  Assert-PrivateDirectory $directory
  # ConvertFrom-SecureString without a key is Windows DPAPI CurrentUser.
  $cipher = [ordered]@{
    version = 1; dataset = $dataset; term_date = '2028-01-02'
    rights_sha256 = $approved.RightsSha256
    schema_sha256 = $approved.SchemaSha256
    declaration_sha256 = $approved.DeclarationSha256
    endpoint = (ConvertFrom-SecureString -SecureString $endpoint)
    api_key = (ConvertFrom-SecureString -SecureString $key)
  } | ConvertTo-Json -Compress
  $bytes = [Text.UTF8Encoding]::new($false).GetBytes($cipher)
  # Exclusive create, never overwrite or follow an existing file; file inherits private ACL.
  $stream = [IO.File]::Open($file,[IO.FileMode]::CreateNew,[IO.FileAccess]::Write,[IO.FileShare]::None)
  $stream.Write($bytes,0,$bytes.Length); $stream.Flush($true)
  $stream.Dispose(); $stream = $null
  Write-Output 'HANOI_LOCAL_CUSTODY_CREATED_NO_DISPATCH'
} catch {
  # All runtime errors are intentionally redacted: no path, URI or credential text.
  throw 'HANOI_LOCAL_CUSTODY_HOLD'
} finally {
  if ($null -ne $stream) { $stream.Dispose() }
  if ($ptr -ne [IntPtr]::Zero) { [Runtime.InteropServices.Marshal]::ZeroFreeBSTR($ptr) }
  if ($null -ne $endpoint) { $endpoint.Dispose() }
  if ($null -ne $key) { $key.Dispose() }
  $plain = $null
}
