param(
    [ValidateSet('auto', 'stable', 'pre')]
    [string]$Channel = $(if ($env:FILEUNI_CHANNEL) { $env:FILEUNI_CHANNEL } else { 'auto' }),

    [string]$InstallDir = $(if ($env:FILEUNI_INSTALL_DIR) { $env:FILEUNI_INSTALL_DIR } else { '' }),

    [string]$ReleasesJsonUrl = $(if ($env:FILEUNI_RELEASES_JSON_URL) { $env:FILEUNI_RELEASES_JSON_URL } else { 'https://fileuni.com/api/downloads/releases' }),

    [switch]$PrintUrl
)

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'

function Resolve-TargetId {
    $osArchitecture = [System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture
    switch ($osArchitecture.ToString()) {
        'X64' { return 'cli-windows-x64' }
        'X86' { return 'cli-windows-x86' }
        default { throw "Unsupported Windows architecture: $osArchitecture" }
    }
}

function Resolve-LegacyTargetKey {
    param(
        [Parameter(Mandatory = $true)]
        [string]$TargetId,

        [Parameter(Mandatory = $true)]
        [string]$ChannelKey
    )

    switch ($TargetId) {
        'cli-windows-x64' { return "cli-windows-x86_64-msvc.$ChannelKey" }
        'cli-windows-x86' { return "cli-windows-i686-msvc.$ChannelKey" }
        default { return $null }
    }
}

function Get-ChannelKey {
    switch ($Channel) {
        'stable' { return 'stable' }
        'pre' { return 'prerelease' }
        default { return 'recommended' }
    }
}

function Get-DefaultInstallDir {
    if ($InstallDir) {
        return $InstallDir
    }

    return [System.IO.Path]::Combine($env:LOCALAPPDATA, 'FileUni', 'bin')
}

function Test-PathContainsDirectory {
    param(
        [Parameter(Mandatory = $true)]
        [string]$Directory
    )

    if (-not $env:Path) {
        return $false
    }

    $normalizedDirectory = $Directory.TrimEnd('\\')
    foreach ($part in $env:Path.Split(';', [System.StringSplitOptions]::RemoveEmptyEntries)) {
        if ($part.TrimEnd('\\') -ieq $normalizedDirectory) {
            return $true
        }
    }

    return $false
}

function Get-DownloadUrl {
    param(
        [Parameter(Mandatory = $true)]
        [pscustomobject]$Catalog,

        [Parameter(Mandatory = $true)]
        [string]$TargetId,

        [Parameter(Mandatory = $true)]
        [string]$ChannelKey
    )

    $targetKey = "$TargetId.$ChannelKey"
    $downloadUrl = $Catalog.targetAssetUrlsById.$targetKey
    if ($downloadUrl) {
        return $downloadUrl
    }

    $legacyKey = Resolve-LegacyTargetKey -TargetId $TargetId -ChannelKey $ChannelKey
    if ($legacyKey) {
        return $Catalog.targetAssetUrls.$legacyKey
    }

    return $null
}

$targetId = Resolve-TargetId
$channelKey = Get-ChannelKey

$catalog = Invoke-RestMethod -Uri $ReleasesJsonUrl
$downloadUrl = Get-DownloadUrl -Catalog $catalog -TargetId $targetId -ChannelKey $channelKey

if (-not $downloadUrl) {
    throw 'We could not find a FileUni download for this Windows PC.'
}

if ($PrintUrl) {
    Write-Output $downloadUrl
    exit 0
}

$destinationDirectory = Get-DefaultInstallDir
New-Item -ItemType Directory -Force -Path $destinationDirectory | Out-Null

$tempRoot = Join-Path ([System.IO.Path]::GetTempPath()) ("fileuni-install-" + [guid]::NewGuid().ToString('N'))
$archivePath = Join-Path $tempRoot 'fileuni.zip'
$extractDir = Join-Path $tempRoot 'extract'

New-Item -ItemType Directory -Force -Path $extractDir | Out-Null

try {
    Write-Host 'Downloading FileUni...'
    Write-Host "Installing to $destinationDirectory..."
    Invoke-WebRequest -Uri $downloadUrl -OutFile $archivePath
    Expand-Archive -Path $archivePath -DestinationPath $extractDir -Force

    $binary = Get-ChildItem -Path $extractDir -Recurse -File | Where-Object { $_.Name -ieq 'fileuni.exe' } | Select-Object -First 1
    if (-not $binary) {
        throw 'Unable to locate the extracted fileuni.exe binary.'
    }

    $finalPath = Join-Path $destinationDirectory 'fileuni.exe'
    Copy-Item -Path $binary.FullName -Destination $finalPath -Force

    Write-Host "Done! FileUni is installed at $finalPath"
    if (Test-PathContainsDirectory -Directory $destinationDirectory) {
        Write-Host 'Run: fileuni --help'
    }
    else {
        Write-Host "Run: `"$finalPath`" --help"
        Write-Host "If you want to type 'fileuni' directly later, add $destinationDirectory to PATH."
    }

    Write-Host 'Runtime directory example: fileuni --runtime-dir C:\FileUni\runtime'
    Write-Host 'Service install example: fileuni service install --runtime-dir C:\FileUni\runtime'
}
finally {
    if (Test-Path $tempRoot) {
        Remove-Item -Path $tempRoot -Recurse -Force
    }
}
