param(
    [string]$Version = "",
    [string]$BinPath = "",
    [string]$CefDir = "",
    [string]$OutDir = ""
)

$ErrorActionPreference = "Stop"
$RootDir = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path

if (-not $Version) {
    $CargoToml = Get-Content (Join-Path $RootDir "Cargo.toml") -Raw
    if ($CargoToml -match 'version\s*=\s*"([^"]+)"') {
        $Version = $Matches[1]
    } else {
        $Version = "1.0.0-beta"
    }
}
if (-not $BinPath) { $BinPath = Join-Path $RootDir "target\release\shoclaw.exe" }
if (-not $OutDir)  { $OutDir  = Join-Path $RootDir "dist\windows" }
$StageDir = Join-Path $OutDir "stage"

if (-not (Test-Path $BinPath)) {
    throw "[Error] Release binary not found at $BinPath"
}

if (-not $CefDir) {
    $SearchRoots = @()
    if ($env:CEF_PATH) { $SearchRoots += $env:CEF_PATH }
    $SearchRoots += (Join-Path $RootDir ".cef-sdk")
    $SearchRoots += (Join-Path $RootDir "target\release")
    $SearchRoots += (Join-Path $RootDir "target\release\build")
    if ($env:LOCALAPPDATA) { $SearchRoots += (Join-Path $env:LOCALAPPDATA "cef") }
    $SearchRoots += (Join-Path $env:USERPROFILE ".local\share\cef")
    foreach ($Root in $SearchRoots) {
        if (Test-Path $Root) {
            $Found = Get-ChildItem -Path $Root -Filter "libcef.dll" -Recurse -Depth 5 -ErrorAction SilentlyContinue | Select-Object -First 1
            if ($Found) {
                $CefDir = $Found.DirectoryName
                break
            }
        }
    }
}

if (-not $CefDir -or -not (Test-Path (Join-Path $CefDir "libcef.dll"))) {
    throw "[Error] Could not locate libcef.dll. Set CEF_PATH or pass -CefDir."
}

Write-Host "[Package] Shoclaw v$Version (Windows x64)"
Write-Host "[Package] Binary:  $BinPath"
Write-Host "[Package] CEF dir: $CefDir"

if (Test-Path $OutDir) { Remove-Item -Recurse -Force $OutDir }
New-Item -ItemType Directory -Force -Path $StageDir | Out-Null

# 1. Stage clean binary + icon + CEF runtime files ONLY
Copy-Item $BinPath (Join-Path $StageDir "shoclaw.exe")
$IconSrc = Join-Path $RootDir "assets\shoclaw.ico"
if (Test-Path $IconSrc) {
    Copy-Item $IconSrc (Join-Path $StageDir "shoclaw.ico")
}

$CefPatterns = @(
    "*.dll",
    "*.bin",
    "*.dat",
    "*.pak",
    "*.json"
)
foreach ($Pat in $CefPatterns) {
    Get-ChildItem -Path $CefDir -Filter $Pat -File -ErrorAction SilentlyContinue | ForEach-Object {
        if ($_.Name -ne "archive.json") {
            Copy-Item $_.FullName (Join-Path $StageDir $_.Name)
        }
    }
}
$LocalesSrc = Join-Path $CefDir "locales"
if (Test-Path $LocalesSrc) {
    Copy-Item -Recurse $LocalesSrc (Join-Path $StageDir "locales")
}

# 2. Clean-room privacy audit: abort if ANY user/test data leaked into stage
$Forbidden = @(
    "shoclaw.db*", "config.toml", "history.json*", "bookmarks.json*",
    "bookmark_folders.json*", "passwords.*", "session.json",
    "site_prefs.json", "vault.key", "cef_profile", "downloads.json"
)
foreach ($Pat in $Forbidden) {
    $Leaked = Get-ChildItem -Path $StageDir -Filter $Pat -Recurse -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($Leaked) {
        throw "[FATAL] Clean-room audit failed! User data found in bundle: $($Leaked.FullName)"
    }
}
Write-Host "[Audit] Clean-room privacy check passed (0 user profile/test files bundled)."

# Optional Authenticode signing of shoclaw.exe before packaging
if ($env:WINDOWS_SIGN_PFX -and $env:WINDOWS_SIGN_PASSWORD) {
    $SignTool = Get-Command signtool.exe -ErrorAction SilentlyContinue
    if ($SignTool) {
        Write-Host "[Sign] Signing shoclaw.exe..."
        & $SignTool.Source sign /fd SHA256 /f $env:WINDOWS_SIGN_PFX /p $env:WINDOWS_SIGN_PASSWORD /tr http://timestamp.digicert.com /td SHA256 (Join-Path $StageDir "shoclaw.exe")
    }
}

# 3. Build portable .zip archive
$ZipPath = Join-Path $OutDir "shoclaw-$Version-windows-x86_64-portable.zip"
Compress-Archive -Path (Join-Path $StageDir "*") -DestinationPath $ZipPath -Force
Write-Host "[OK] Built $ZipPath"

# 4. Build Inno Setup wizard installer (.exe) when ISCC is available
$IsccPath = $null
$IsccCmd = Get-Command iscc.exe -ErrorAction SilentlyContinue
if ($IsccCmd) {
    $IsccPath = $IsccCmd.Source
} else {
    $DefaultIscc = "C:\Program Files (x86)\Inno Setup 6\ISCC.exe"
    if (Test-Path $DefaultIscc) { $IsccPath = $DefaultIscc }
}
if ($IsccPath) {
    $IssPath = Join-Path $RootDir "packaging\windows\shoclaw.iss"
    & $IsccPath "/DAppVersion=$Version" "/DStageDir=$StageDir" "/DOutDir=$OutDir" $IssPath
    if ($LASTEXITCODE -ne 0) {
        throw "[Error] Inno Setup (ISCC) failed with exit code $LASTEXITCODE"
    }
    $SetupExe = Join-Path $OutDir "Shoclaw-Setup-$Version-x64.exe"
    if ((Test-Path $SetupExe) -and $env:WINDOWS_SIGN_PFX -and $env:WINDOWS_SIGN_PASSWORD) {
        $SignTool = Get-Command signtool.exe -ErrorAction SilentlyContinue
        if ($SignTool) {
            Write-Host "[Sign] Signing $SetupExe..."
            & $SignTool.Source sign /fd SHA256 /f $env:WINDOWS_SIGN_PFX /p $env:WINDOWS_SIGN_PASSWORD /tr http://timestamp.digicert.com /td SHA256 $SetupExe
        }
    }
    Write-Host "[OK] Built $SetupExe"
} else {
    Write-Warning "[Skip] Inno Setup (ISCC.exe) not found; skipping Setup.exe wizard build."
}

Remove-Item -Recurse -Force $StageDir
Get-ChildItem $OutDir
