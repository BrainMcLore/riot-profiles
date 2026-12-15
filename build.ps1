#requires -Version 7.2
[CmdletBinding()]
param([switch]$Offline, [ValidateRange(1,64)][int]$Jobs=4)
$ErrorActionPreference='Stop'
$root=$PSScriptRoot
$guides=@('docs/LOCAL_PREPARATION.md','docs/images/launcher.png',
          'docs/images/local-install.gif','docs/images/local-install.png')
$old=@{}
foreach ($key in 'CARGO_ENCODED_RUSTFLAGS','RUSTFLAGS','CARGO_NET_OFFLINE','RIOT_PROFILES_SDK','RIOT_PROFILES_BUILD_TOOLS','RIOT_QA_LAUNCHER'){
    $old[$key]=[Environment]::GetEnvironmentVariable($key)
}
function RunCargo {
    & cargo @args
    if ($LASTEXITCODE -ne 0) {throw "cargo $args failed ($LASTEXITCODE)"}
}
function SaveText($path,$text){
    [IO.File]::WriteAllText($path,$text,[Text.UTF8Encoding]::new($false))
}
function AssertPublic([string]$file) {
    $data=[IO.File]::ReadAllBytes($file)
    foreach($enc in @([Text.Encoding]::Latin1,[Text.Encoding]::Unicode)){
        if ($enc.GetString($data) -match '(?i)[a-z]:[\\/]+Users[\\/]+[^\\/\s\0]+[\\/]+') {throw "Local home path in $(Split-Path -Leaf $file)"}
    }
}
function WriteNotices($metadata,$destination){
    $notices=[Text.StringBuilder]::new()
    $texts=[ordered]@{}
    $index=0
    foreach($item in ($metadata.packages|Sort-Object name,version)){
        if(!$item.source){continue}
        if(!$item.license){throw "Missing SPDX identifier for $($item.name)"}
        $index++
        $base=Split-Path -LiteralPath $item.manifest_path
        $id="$($item.name) $($item.version)"
        [void]$notices.AppendLine("$id | $($item.license) | $($item.repository)")
        $files=@(Get-ChildItem -LiteralPath $base -File | Where-Object Name -Match '^(LICEN[SC]E|COPYING|NOTICE|UNLICENSE|COPYRIGHT)([._-].*)?$')
        if($item.name -eq 'epaint_default_fonts'){$files+=@(Get-ChildItem -LiteralPath (Join-Path $base fonts) -File -Filter '*.txt')}
        if($item.name -eq 'ring'){$files+=@(Get-ChildItem -LiteralPath $base -File -Recurse | Where-Object Name -Match '^LICEN[SC]E[-.]')}
        foreach ($file in $files){
            if($file.Length -gt 1048576){throw "Unexpected notice size: $id"}
            $text=[IO.File]::ReadAllText($file.FullName).Trim()
            if(!$text){continue}
            if(!$texts.Contains($text)){$texts[$text]=[Collections.Generic.List[string]]::new()}
            $texts[$text].Add("$id / $($file.Name)")
        }
    }
    if ($index -lt 1){throw 'No resolved dependency graph'}
    [void]$notices.AppendLine("`nPublished package licenses and notices, grouped by identical text.")
    [void]$notices.AppendLine("Where a crate omits its own copy, its declared standard license applies. For dual MIT/Apache crates we choose Apache-2.0.")
    foreach ($entry in $texts.GetEnumerator()){
        [void]$notices.AppendLine("`n===== $($entry.Value -join '; ') =====")
        [void]$notices.AppendLine($entry.Key)
    }
    $stdlib=Join-Path (& rustc --print sysroot) 'share/doc/rust/COPYRIGHT-library.html'
    if(Test-Path -LiteralPath $stdlib){
        $body=[IO.File]::ReadAllText($stdlib) -replace '<[^>]*>',''
        [void]$notices.AppendLine([Net.WebUtility]::HtmlDecode($body))
    }
    SaveText $destination $notices.ToString()
    Write-Host "Notices: $index target dependencies"
}
function WriteSource($destination){
    $allowed=@('Cargo.toml','Cargo.lock','build.rs','build.ps1','.gitignore','.github/workflows/release.yml',
        'LICENSE','PRIVACY.md','THIRD_PARTY.md','README.md','README.ru.md','README.uk.md','README.pt-PT.md',
        'assets/launcher.rc','assets/phone.ico','assets/phone.svg','assets/LICENSE.txt','src/avd.ini')
    $allowed+=$guides
    foreach($folder in 'src','tests'){
        $allowed+=@(Get-ChildItem -LiteralPath (Join-Path $root $folder) -File -Recurse -Filter '*.rs' |
            ForEach-Object {[IO.Path]::GetRelativePath($root,$_.FullName).Replace('\','/')})
    }
    $archive=[IO.Compression.ZipFile]::Open($destination,[IO.Compression.ZipArchiveMode]::Create)
    try{
        foreach($name in ($allowed|Sort-Object -Unique)){
            $path=Join-Path $root $name
            $item=Get-Item -LiteralPath $path -Force
            if ($item.Attributes -band [IO.FileAttributes]::ReparsePoint -or $item.Length -gt 4MB) {throw "Unexpected source: $name"}
            AssertPublic $path
            [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive,$path,"riot-profiles/$name")
        }
    } finally {$archive.Dispose()}
}
function TestPE($path,$version){
    $bytes=[IO.File]::ReadAllBytes($path)
    $pe=[BitConverter]::ToInt32($bytes,60)
    if([BitConverter]::ToUInt32($bytes,$pe) -ne 0x4550 -or
       [BitConverter]::ToUInt16($bytes,$pe+4) -ne 0x8664 -or
       [BitConverter]::ToUInt16($bytes,$pe+92) -ne 2) {throw 'Expected a Windows x64 GUI executable'}
    $file=(Get-Item -LiteralPath $path).VersionInfo
    if($file.ProductVersion -ne $version){throw "Wrong EXE version: $($file.ProductVersion)"}
    $vs=Join-Path ([Environment]::GetFolderPath('ProgramFilesX86')) 'Microsoft Visual Studio/Installer/vswhere.exe'
    $tools=& $vs -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
    $dump=Get-ChildItem -Path "$tools/VC/Tools/MSVC/*/bin/Hostx64/x64/dumpbin.exe" | Sort-Object FullName -Descending | Select-Object -First 1
    if(!$dump){throw 'MSVC dumpbin was not found'}
    $list=& $dump.FullName /nologo /dependents $path
    if ($LASTEXITCODE -ne 0){throw 'dumpbin failed'}
    $dll=@($list|Where-Object {$_ -match '(?i)^\s+[\w.-]+\.dll\s*$'}|ForEach-Object {$_.Trim()})
    if(!$dll -or ($dll -match '(?i)python|webview|libcef|electron|^tk[0-9]|^tcl[0-9]|vcruntime|msvcp[0-9]')){throw "Unexpected runtime dependency: $dll"}
    AssertPublic $path
    if ($bytes.Length -gt 40MB -or [Text.Encoding]::ASCII.GetString($bytes).Contains('APK Sig Block 42')) {
        throw 'Unexpected payload in the Windows executable.'
    }
    Write-Host "Native Windows dependencies: $dll"
    Write-Host "Authenticode: $((Get-AuthenticodeSignature -LiteralPath $path).Status)"
}
Push-Location $root
try {
    if (!$IsWindows -or ![Environment]::Is64BitProcess){throw 'Use 64-bit PowerShell 7 on Windows'}
    if($Offline){$env:CARGO_NET_OFFLINE='true'}
    $env:RIOT_PROFILES_SDK=$null
    $env:RIOT_PROFILES_BUILD_TOOLS=$null
    $env:RIOT_QA_LAUNCHER=$null
    $targetRoot=if($env:CARGO_TARGET_DIR){[IO.Path]::GetFullPath($env:CARGO_TARGET_DIR,$root)}else{Join-Path $root 'target'}
    $env:CARGO_ENCODED_RUSTFLAGS=(@("--remap-path-prefix=$HOME=/builder","--remap-path-prefix=$($HOME.Replace('\','/'))=/builder",
        "--remap-path-prefix=$targetRoot=/target","--remap-path-prefix=$($targetRoot.Replace('\','/'))=/target","-Ctarget-feature=+crt-static") -join [char]31)
    $env:RUSTFLAGS=$null
    $metadata=RunCargo metadata --locked --format-version 1 --filter-platform x86_64-pc-windows-msvc | ConvertFrom-Json
    $version=($metadata.packages | Where-Object name -EQ 'riot-profiles').version
    if($version -notmatch '^\d+\.\d+\.\d+$'){throw 'Expected a three-part Cargo version'}
    $out=Join-Path $root "release/RiotProfiles-$version-Windows-x64.zip"
    $outDir=Split-Path -LiteralPath $out
    if ((Test-Path -LiteralPath $outDir) -and @(Get-ChildItem -LiteralPath $outDir -Force).Count) {
        throw 'Build from a clean checkout: release directory is not empty.'
    }
    RunCargo build --locked --release --jobs $Jobs --bin RiotProfiles
    $stage=Join-Path $root ("build/verified-"+[Guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $stage | Out-Null
    $exe=Join-Path $stage 'RiotProfiles.exe'
    Copy-Item -LiteralPath (Join-Path $metadata.target_directory 'release/RiotProfiles.exe') -Destination $exe
    TestPE $exe $version
    $env:RIOT_QA_LAUNCHER=$exe
    RunCargo test --locked --release --jobs $Jobs
    WriteNotices $metadata (Join-Path $stage 'THIRD_PARTY_LICENSES.txt')
    WriteSource (Join-Path $stage 'RiotProfiles-Source.zip')
    foreach ($name in 'LICENSE','PRIVACY.md','THIRD_PARTY.md','README.ru.md','README.md','README.uk.md','README.pt-PT.md'){
        Copy-Item -LiteralPath $name -Destination $stage
    }
    foreach ($guide in $guides) {
        $dst=Join-Path $stage $guide
        [void][IO.Directory]::CreateDirectory((Split-Path -LiteralPath $dst))
        Copy-Item -LiteralPath $guide -Destination $dst
    }
    $expected=@('RiotProfiles.exe','THIRD_PARTY_LICENSES.txt','RiotProfiles-Source.zip',
        'LICENSE','PRIVACY.md','THIRD_PARTY.md','README.ru.md','README.md','README.uk.md','README.pt-PT.md')+$guides
    $listed=@(Get-ChildItem -LiteralPath $stage -Force -File -Recurse | ForEach-Object {
        [IO.Path]::GetRelativePath($stage,$_.FullName).Replace('\','/')
    })
    if (Compare-Object $expected $listed -CaseSensitive) {throw 'Unexpected file in package staging'}
    $sums=$expected | Sort-Object | ForEach-Object {
        $file=Join-Path $stage $_
        AssertPublic $file
        "$((Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash.ToLowerInvariant())  $_"
    }
    SaveText (Join-Path $stage 'SHA256SUMS') (($sums -join "`n")+"`n")
    New-Item -ItemType Directory -Force -Path $outDir | Out-Null
    [IO.Compression.ZipFile]::CreateFromDirectory($stage,$out)
    $source=Join-Path $outDir 'RiotProfiles-Source.zip'
    Copy-Item -LiteralPath (Join-Path $stage 'RiotProfiles-Source.zip') -Destination $source
    $releaseSums=foreach($asset in $out,$source){
        "$((Get-FileHash -LiteralPath $asset -Algorithm SHA256).Hash.ToLowerInvariant())  $(Split-Path -Leaf $asset)"
    }
    SaveText (Join-Path $outDir 'SHA256SUMS') (($releaseSums -join "`n")+"`n")
    Get-FileHash -LiteralPath $exe,$out,$source -Algorithm SHA256 | Format-List Path,Hash
} finally {
    foreach ($key in $old.Keys){ [Environment]::SetEnvironmentVariable($key, $old[$key]) }
    Pop-Location
}
