$ErrorActionPreference = "Stop"
$env:Path = "$env:USERPROFILE\.cargo\bin;" + $env:Path

if (-not $env:JAVA_HOME -or -not (Test-Path $env:JAVA_HOME)) {
  if (Test-Path "C:\Program Files\Microsoft\jdk-21.0.12.101-hotspot") {
    $env:JAVA_HOME = "C:\Program Files\Microsoft\jdk-21.0.12.101-hotspot"
  } elseif (Test-Path "C:\jdk21") {
    $env:JAVA_HOME = "C:\jdk21"
  }
}
if (-not $env:ANDROID_HOME) {
  if (Test-Path "$env:LOCALAPPDATA\Android\Sdk") {
    $env:ANDROID_HOME = "$env:LOCALAPPDATA\Android\Sdk"
  } elseif (Test-Path "D:\Android\Sdk") {
    $env:ANDROID_HOME = "D:\Android\Sdk"
  }
}
$env:ANDROID_SDK_ROOT = $env:ANDROID_HOME
if (-not $env:NDK_HOME -and $env:ANDROID_HOME) {
  $ndkRoot = Join-Path $env:ANDROID_HOME "ndk"
  if (Test-Path $ndkRoot) {
    $latestNdk = Get-ChildItem $ndkRoot -Directory | Sort-Object Name -Descending | Select-Object -First 1
    if ($latestNdk) { $env:NDK_HOME = $latestNdk.FullName }
  }
}
$env:Path = "$env:JAVA_HOME\bin;$env:ANDROID_HOME\platform-tools;$env:Path"
# Android NDK ld.lld on Windows requires an ASCII path for response files when the project lives under a non-ASCII path.
if (-not $env:CARGO_TARGET_DIR) {
  $env:CARGO_TARGET_DIR = Join-Path $env:TEMP "cargo-target-jingshi"
}

$root = Split-Path -Parent $PSScriptRoot
$envFile = Join-Path $root ".env.release.local"
if (Test-Path $envFile) {
  Get-Content $envFile | ForEach-Object {
    if ($_ -match '^\s*([^#][^=]+)=(.*)$') {
      [System.Environment]::SetEnvironmentVariable($matches[1].Trim(), $matches[2].Trim(), "Process")
    }
  }
}
Set-Location $root

if (-not (Test-Path "src-tauri\gen\android")) {
  Write-Host "[1/3] Initializing Tauri Android project..."
  pnpm tauri android init --skip-targets-install
}

$manifestPath = "src-tauri\gen\android\app\src\main\AndroidManifest.xml"
if (Test-Path $manifestPath) {
  $rawManifest = Get-Content $manifestPath -Raw
  if ($rawManifest -notmatch "REQUEST_INSTALL_PACKAGES") {
    $rawManifest = $rawManifest -replace '(<uses-permission android:name="android\.permission\.INTERNET" />)', "`$1`n    <uses-permission android:name=`"android.permission.REQUEST_INSTALL_PACKAGES`" />"
    Set-Content -Path $manifestPath -Value $rawManifest -Encoding UTF8
  }
}

$gradleProps = "src-tauri\gen\android\gradle.properties"
if (Test-Path $gradleProps) {
  $rawProps = Get-Content $gradleProps -Raw
  if ($rawProps -notmatch "android\.overridePathCheck=true") {
    Add-Content -Path $gradleProps -Value "`nandroid.overridePathCheck=true"
  }
}

Write-Host "[2/3] Building frontend..."
pnpm build

Write-Host "[3/3] Building Android APK (aarch64)..."
pnpm tauri android build --apk --target aarch64

Write-Host "Done! APK in src-tauri\gen\android\app\build\outputs\apk\"
