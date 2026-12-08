#requires -Version 7.0
[CmdletBinding()]
param()
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Push-Location $root
try {
    $hostTarget = (rustc -vV | Select-String '^host:').Line.Split(' ')[1]
    if ($hostTarget -ne 'x86_64-pc-windows-msvc') { throw 'Package on Windows x64 using the MSVC Rust toolchain.' }
    cargo build --release --locked
    if ($LASTEXITCODE) { throw 'Build failed' }
    $metadata = cargo metadata --locked --format-version 1 --filter-platform $hostTarget | ConvertFrom-Json
    if ($LASTEXITCODE) { throw 'Cargo metadata failed' }
    $project = $metadata.packages | Where-Object id -eq $metadata.resolve.root
    $name = "SuperFileSync-$($project.version)-windows-x64"
    $out = Join-Path $root 'dist'
    # Use a new staging folder so files from an earlier build cannot enter the ZIP.
    $stage = Join-Path $out ("staging-" + [guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory $stage -Force | Out-Null
    foreach ($item in 'README.md','LICENSE','CHANGELOG.md','SECURITY.md','CONTRIBUTING.md','docs','examples','assets') {
        Copy-Item -LiteralPath (Join-Path $root $item) -Destination $stage -Recurse
    }
    foreach ($exe in 'SuperFileSync.exe','sfs.exe') {
        Copy-Item -LiteralPath (Join-Path $metadata.target_directory "release/$exe") -Destination $stage
    }
    $text = [Text.StringBuilder]::new()
    [void]$text.AppendLine("Third-party notices for $name")
    [void]$text.AppendLine("Crate versions and declared licenses follow. Cargo.lock in the source repository records registry checksums. License texts and embedded font notices shipped in the crates are reproduced below.")
    foreach ($pkg in ($metadata.packages | Where-Object { $_.id -in $metadata.resolve.nodes.id -and $_.id -ne $project.id } | Sort-Object name,version)) {
        $base = Split-Path $pkg.manifest_path
        [void]$text.AppendLine("----- $($pkg.name) $($pkg.version) -----")
        [void]$text.AppendLine("$($pkg.license)  |  $($pkg.repository)  |  https://crates.io/crates/$($pkg.name)/$($pkg.version)")
        [void]$text.AppendLine(($pkg.authors -join ', '))
        $files = Get-ChildItem $base -File -Recurse | Where-Object {
            $_.Name -match '^(licen[cs]e|copying|copyright|notice|unlicense|ofl|ufl|apache|mit)([._-]|$)' -or
            ($pkg.name -eq 'epaint_default_fonts' -and $_.Extension -eq '.txt') -or
            ($pkg.license_file -and $_.FullName -eq (Join-Path $base $pkg.license_file))
        }
        foreach ($file in $files) {
            [void]$text.AppendLine([IO.Path]::GetRelativePath($base,$file.FullName))
            [void]$text.AppendLine([IO.File]::ReadAllText($file.FullName))
        }
    }
    $sysroot = (rustc --print sysroot)
    foreach ($file in (Get-ChildItem (Join-Path $sysroot 'share/doc/rust') -File -Recurse -ErrorAction SilentlyContinue | Where-Object Name -Match '^(COPYRIGHT|LICENSE-(MIT|APACHE))$')) {
        [void]$text.AppendLine($file.Name)
        [void]$text.AppendLine([IO.File]::ReadAllText($file.FullName))
    }
    [IO.File]::WriteAllText((Join-Path $stage 'THIRD-PARTY-NOTICES.txt'),$text.ToString())
    $zip = Join-Path $out "$name.zip"
    $tempZip = "$stage.zip"
    [IO.Compression.ZipFile]::CreateFromDirectory($stage,$tempZip)
    [IO.File]::Move($tempZip,$zip,$true)
    $hash = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLowerInvariant()
    [IO.File]::WriteAllText("$zip.sha256", "$hash  $name.zip" + [Environment]::NewLine)
    Write-Output $zip
    Write-Output $hash
} finally {
    Pop-Location
}
