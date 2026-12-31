[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [string]$ExecutablePath,
    [Parameter(Mandatory = $true)]
    [string]$OutputDirectory
)

$ErrorActionPreference = "Stop"
$repositoryRoot = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path

if ([System.IO.Path]::IsPathRooted($ExecutablePath)) {
    $resolvedExecutable = $ExecutablePath
} else {
    $resolvedExecutable = Join-Path $repositoryRoot $ExecutablePath
}
if (-not (Test-Path -LiteralPath $resolvedExecutable -PathType Leaf)) {
    throw "FLOE executable was not found: $resolvedExecutable"
}

if ([System.IO.Path]::IsPathRooted($OutputDirectory)) {
    $resolvedOutput = $OutputDirectory
} else {
    $resolvedOutput = Join-Path $repositoryRoot $OutputDirectory
}
New-Item -ItemType Directory -Path $resolvedOutput -Force | Out-Null

$configPath = Join-Path $repositoryRoot "src-tauri\tauri.conf.json"
$config = Get-Content -LiteralPath $configPath -Raw | ConvertFrom-Json
$versionParts = @($config.version.Split("."))
if ($versionParts.Count -gt 4 -or ($versionParts | Where-Object { $_ -notmatch "^\d+$" })) {
    throw "Tauri version '$($config.version)' cannot be used as an MSIX version."
}
while ($versionParts.Count -lt 4) {
    $versionParts += "0"
}
foreach ($part in $versionParts) {
    if ([int]$part -gt 65535) {
        throw "MSIX version components must not exceed 65535."
    }
}
$packageVersion = $versionParts -join "."

$programFilesX86 = [Environment]::GetEnvironmentVariable("ProgramFiles(x86)")
$sdkBin = Join-Path $programFilesX86 "Windows Kits\10\bin"
$makeAppxCandidates = @(Get-ChildItem -Path (Join-Path $sdkBin "*\x64\MakeAppx.exe") -ErrorAction SilentlyContinue)
$signToolCandidates = @(Get-ChildItem -Path (Join-Path $sdkBin "*\x64\SignTool.exe") -ErrorAction SilentlyContinue)
if ($makeAppxCandidates.Count -eq 0 -or $signToolCandidates.Count -eq 0) {
    throw "Windows SDK MakeAppx.exe and SignTool.exe are required to create an MSIX package."
}
$makeAppx = $makeAppxCandidates | Sort-Object FullName -Descending | Select-Object -First 1
$signTool = $signToolCandidates | Sort-Object FullName -Descending | Select-Object -First 1

$stage = Join-Path $env:TEMP ("floe-msix-" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Path $stage -Force | Out-Null
$assets = Join-Path $stage "Assets"
New-Item -ItemType Directory -Path $assets -Force | Out-Null

$publisher = "CN=FLOE Development"
$certificate = $null
$pfxPath = Join-Path $stage "floe-test-signing.pfx"
$certificatePath = Join-Path $resolvedOutput "FLOE-MSIX-Test-Certificate.cer"
$packagePath = Join-Path $resolvedOutput "FLOE_$($packageVersion)_x64.msix"

try {
    Copy-Item -LiteralPath $resolvedExecutable -Destination (Join-Path $stage "FLOE.exe")

    $manifestTemplate = Get-Content -LiteralPath (Join-Path $PSScriptRoot "AppxManifest.xml") -Raw
    $manifest = $manifestTemplate.Replace("__PACKAGE_VERSION__", $packageVersion)
    [System.IO.File]::WriteAllText((Join-Path $stage "AppxManifest.xml"), $manifest, [System.Text.UTF8Encoding]::new($false))

    Add-Type -AssemblyName System.Drawing
    foreach ($asset in @(
        @{ Name = "Square150x150Logo.png"; Size = 150 },
        @{ Name = "Square44x44Logo.png"; Size = 44 },
        @{ Name = "StoreLogo.png"; Size = 50 }
    )) {
        $bitmap = [System.Drawing.Bitmap]::new($asset.Size, $asset.Size)
        $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
        try {
            $graphics.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
            $graphics.Clear([System.Drawing.Color]::FromArgb(20, 20, 20))
            $white = [System.Drawing.SolidBrush]::new([System.Drawing.Color]::White)
            try {
                $barWidth = [Math]::Max(3, [int]($asset.Size * 0.13))
                $barGap = [Math]::Max(2, [int]($asset.Size * 0.09))
                $barHeight = [Math]::Max(8, [int]($asset.Size * 0.42))
                $totalWidth = (3 * $barWidth) + (2 * $barGap)
                $startX = [int](($asset.Size - $totalWidth) / 2)
                $startY = [int](($asset.Size - $barHeight) / 2)
                for ($index = 0; $index -lt 3; $index++) {
                    $x = $startX + ($index * ($barWidth + $barGap))
                    $height = [int]($barHeight * @(0.72, 1.0, 0.82)[$index])
                    $y = $startY + ($barHeight - $height)
                    $graphics.FillRectangle($white, $x, $y, $barWidth, $height)
                }
            } finally {
                $white.Dispose()
            }
            $bitmap.Save((Join-Path $assets $asset.Name), [System.Drawing.Imaging.ImageFormat]::Png)
        } finally {
            $graphics.Dispose()
            $bitmap.Dispose()
        }
    }

    Write-Host "Creating MSIX package with Windows SDK MakeAppx..."
    & $makeAppx.FullName pack /d $stage /p $packagePath /o
    if ($LASTEXITCODE -ne 0) {
        throw "MakeAppx failed with exit code $LASTEXITCODE."
    }

    Write-Host "Creating an ephemeral development signing certificate with .NET CertificateRequest..."
    $rsa = [System.Security.Cryptography.RSA]::Create(2048)
    try {
        $distinguishedName = [System.Security.Cryptography.X509Certificates.X500DistinguishedName]::new($publisher)
        $request = [System.Security.Cryptography.X509Certificates.CertificateRequest]::new(
            $distinguishedName,
            $rsa,
            [System.Security.Cryptography.HashAlgorithmName]::SHA256,
            [System.Security.Cryptography.RSASignaturePadding]::Pkcs1
        )
        $request.CertificateExtensions.Add(
            [System.Security.Cryptography.X509Certificates.X509BasicConstraintsExtension]::new($false, $false, 0, $false)
        )
        $request.CertificateExtensions.Add(
            [System.Security.Cryptography.X509Certificates.X509KeyUsageExtension]::new(
                [System.Security.Cryptography.X509Certificates.X509KeyUsageFlags]::DigitalSignature,
                $true
            )
        )
        $codeSigningOid = [System.Security.Cryptography.Oid]::new("1.3.6.1.5.5.7.3.3")
        $enhancedKeyUsage = [System.Security.Cryptography.X509Certificates.X509EnhancedKeyUsageExtension]::new(
            [System.Security.Cryptography.OidCollection]::new(),
            $true
        )
        $enhancedKeyUsage.EnhancedKeyUsages.Add($codeSigningOid) | Out-Null
        $request.CertificateExtensions.Add($enhancedKeyUsage)

        $notBefore = [DateTimeOffset]::UtcNow.AddMinutes(-5)
        $notAfter = $notBefore.AddYears(5)
        $certificate = $request.CreateSelfSigned($notBefore, $notAfter)
    } finally {
        $rsa.Dispose()
    }

    $plainPassword = [Convert]::ToBase64String([System.Security.Cryptography.RandomNumberGenerator]::GetBytes(32))
    $pfxBytes = $certificate.Export([System.Security.Cryptography.X509Certificates.X509ContentType]::Pfx, $plainPassword)
    [System.IO.File]::WriteAllBytes($pfxPath, $pfxBytes)
    [System.Array]::Clear($pfxBytes, 0, $pfxBytes.Length)
    $cerBytes = $certificate.Export([System.Security.Cryptography.X509Certificates.X509ContentType]::Cert)
    [System.IO.File]::WriteAllBytes($certificatePath, $cerBytes)
    [System.Array]::Clear($cerBytes, 0, $cerBytes.Length)

    Write-Host "Signing MSIX with the temporary test certificate..."
    & $signTool.FullName sign /fd SHA256 /f $pfxPath /p $plainPassword $packagePath
    if ($LASTEXITCODE -ne 0) {
        throw "SignTool failed to sign the MSIX package (exit code $LASTEXITCODE)."
    }

    Write-Host "Verifying the embedded MSIX CMS signature without modifying Windows certificate stores..."
    Add-Type -AssemblyName System.IO.Compression
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    Add-Type -AssemblyName System.Security.Cryptography.Pkcs

    $archive = [System.IO.Compression.ZipFile]::OpenRead($packagePath)
    try {
        $signatureEntry = $archive.GetEntry("AppxSignature.p7x")
        if ($null -eq $signatureEntry) {
            throw "The signed MSIX does not contain AppxSignature.p7x."
        }

        $signatureStream = $signatureEntry.Open()
        try {
            $signatureBytes = [byte[]]::new([int]$signatureEntry.Length)
            $bytesRead = $signatureStream.Read($signatureBytes, 0, $signatureBytes.Length)
            if ($bytesRead -ne $signatureBytes.Length) {
                throw "Could not read the complete AppxSignature.p7x entry."
            }
        } finally {
            $signatureStream.Dispose()
        }

        if ($signatureBytes.Length -le 4) {
            throw "AppxSignature.p7x is shorter than its required header and CMS payload."
        }

        $expectedP7xHeader = [BitConverter]::GetBytes([uint32]0x58434b50)
        for ($index = 0; $index -lt $expectedP7xHeader.Length; $index++) {
            if ($signatureBytes[$index] -ne $expectedP7xHeader[$index]) {
                throw "AppxSignature.p7x has an invalid MSIX signature header."
            }
        }

        $cmsBytes = [byte[]]::new($signatureBytes.Length - 4)
        [Array]::Copy($signatureBytes, 4, $cmsBytes, 0, $cmsBytes.Length)
        $signedCms = [System.Security.Cryptography.Pkcs.SignedCms]::new()
        $signedCms.Decode($cmsBytes)
        $signedCms.CheckSignature($true)

        if ($signedCms.SignerInfos.Count -ne 1) {
            throw "Expected exactly one signer in the MSIX CMS signature."
        }
        $signerCertificate = $signedCms.SignerInfos[0].Certificate
        if ($null -eq $signerCertificate -or $signerCertificate.Thumbprint -ne $certificate.Thumbprint) {
            throw "The embedded MSIX signer does not match the generated test certificate."
        }
        if ($signedCms.ContentInfo.ContentType.Value -ne "1.3.6.1.4.1.311.2.1.4") {
            throw "The MSIX signature does not contain the expected SPC indirect-data content type."
        }
    } finally {
        $archive.Dispose()
    }

    Write-Host "MSIX CMS signature is cryptographically valid and matches the generated test certificate."
    Write-Host "Certificate trust and Windows package deployment validation are intentionally not performed in CI."
    Write-Host "The accompanying CER is for local test installation only: $certificatePath"

} finally {
    if ($certificate) {
        $certificate.Dispose()
    }
    if (Test-Path -LiteralPath $pfxPath) {
        Remove-Item -LiteralPath $pfxPath -Force
    }
    if (Test-Path -LiteralPath $stage) {
        Remove-Item -LiteralPath $stage -Recurse -Force
    }
}
