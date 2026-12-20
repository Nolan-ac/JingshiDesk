param(
  [Parameter(Mandatory = $true)]
  [string]$Version,
  [string]$ReleaseNotes = "性能优化与问题修复"
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$envFile = Join-Path $root ".env.release.local"

if (Test-Path $envFile) {
  Get-Content $envFile | ForEach-Object {
    if ($_ -match '^\s*([^#][^=]+)=(.*)$') {
      [System.Environment]::SetEnvironmentVariable($matches[1].Trim(), $matches[2].Trim(), "Process")
    }
  }
}

$base = $env:JINGSHI_R2_UPLOAD_BASE
$token = $env:JINGSHI_R2_UPLOAD_TOKEN
if (-not $base -or -not $token) {
  throw "Missing JINGSHI_R2_UPLOAD_BASE or JINGSHI_R2_UPLOAD_TOKEN in environment or .env.release.local"
}
$base = $base.TrimEnd('/')
$cleanVer = $Version.TrimStart('v', 'V')
$tag = "v$cleanVer"

$relDir = Join-Path $root "release-local"
$apkName = "JingshiDesk-$tag-android-arm64.apk"
$exeName = "JingshiDesk-$tag-windows-x64.exe"
$apkPath = Join-Path $relDir $apkName
$exePath = Join-Path $relDir $exeName

if (-not (Test-Path $apkPath)) { throw "Missing APK: $apkPath" }
if (-not (Test-Path $exePath)) { throw "Missing EXE: $exePath" }

function Upload-File($localPath, $objectKey, $contentType) {
  $uri = "$base/admin/upload/$objectKey"
  Write-Host "Uploading $objectKey ..."
  $bytes = [System.IO.File]::ReadAllBytes($localPath)
  $resp = Invoke-RestMethod -Uri $uri -Method Put -Body $bytes -ContentType $contentType -Headers @{
    Authorization = "Bearer $token"
  } -TimeoutSec 300
  Write-Host ("  OK -> {0}" -f ($resp | ConvertTo-Json -Compress))
}

$apkKey = "releases/$tag/$apkName"
$exeKey = "releases/$tag/$exeName"

Upload-File $apkPath $apkKey "application/vnd.android.package-archive"
Upload-File $exePath $exeKey "application/vnd.microsoft.portable-executable"

$apkHash = (Get-FileHash $apkPath -Algorithm SHA256).Hash.ToLower()
$exeHash = (Get-FileHash $exePath -Algorithm SHA256).Hash.ToLower()
$apkSize = (Get-Item $apkPath).Length
$exeSize = (Get-Item $exePath).Length

$manifestObj = [ordered]@{
  schema        = 1
  app           = "JingshiDesk"
  channel       = "stable"
  version       = $cleanVer
  released_at   = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
  release_url   = "https://github.com/Nolan-ac/JingshiDesk/releases/tag/$tag"
  release_notes = $ReleaseNotes
  platforms     = [ordered]@{
    android = [ordered]@{
      version   = $cleanVer
      url       = "$base/$apkKey"
      file_name = $apkName
      size      = $apkSize
      sha256    = $apkHash
      abis      = [ordered]@{
        "arm64-v8a" = [ordered]@{
          url       = "$base/$apkKey"
          file_name = $apkName
          size      = $apkSize
          sha256    = $apkHash
        }
      }
    }
    windows = [ordered]@{
      version   = $cleanVer
      url       = "$base/$exeKey"
      file_name = $exeName
      size      = $exeSize
      sha256    = $exeHash
    }
  }
}

$manifestJson = $manifestObj | ConvertTo-Json -Depth 8
$manifestPath = Join-Path $relDir "manifest.json"
[System.IO.File]::WriteAllText($manifestPath, $manifestJson, [System.Text.UTF8Encoding]::new($false))
Upload-File $manifestPath "manifest.json" "application/json; charset=utf-8"

Write-Host "R2 publish complete for $tag!"
