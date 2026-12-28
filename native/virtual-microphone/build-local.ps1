# Unsigned x64 development package only. No elevation, installation or signing.
param([Parameter(Mandatory)]$Samples, [Parameter(Mandatory)]$Kit)
$ErrorActionPreference = 'Stop'
$wdk = (Resolve-Path $Kit).Path
$version = '10.0.26100.0'
$root = (Resolve-Path "$PSScriptRoot/../..").Path
$out = "$root/target/audio-local-$([guid]::NewGuid().ToString('N'))"
python "$PSScriptRoot/prepare.py" $Samples $out
if ($LASTEXITCODE) { throw "Source preparation failed" }
Write-Output $out
$launch = Get-ChildItem "${env:ProgramFiles}*/Microsoft Visual Studio/2022/*/Common7/Tools/Launch-VsDevShell.ps1" | Select-Object -First 1
& $launch.FullName -Arch amd64 -HostArch amd64 -SkipAutomaticLocation
Push-Location $out
try {
    $km = "$wdk/Include/$version/km"
    $sources = Get-ChildItem src -Recurse -Filter '*.cpp' | Where-Object Name -NotIn 'savedata.cpp','tonegenerator.cpp'
    & cl.exe /nologo /c /kernel /GS /guard:cf /O2 /W3 /Zl /GR- /std:c++17 /D_AMD64_ /DAMD64 /D_WIN64 /DNTDDI_VERSION=0x0A00000B /D_WIN32_WINNT=0x0A00 /D_USE_WAVERT_ /D_USE_IPortClsRuntimePower /D_NEW_DELETE_OPERATORS_ /I"$km" /I"$km/crt" /I"$wdk/Include/wdf/kmdf/1.33" /I"src/Inc" /I"src/Main" /I"src/Filters" /I"src/Utilities" $sources.FullName
    if ($LASTEXITCODE) { throw "Compile failed" }
    & link.exe /nologo /kernel /driver /subsystem:native /nodefaultlib /dynamicbase /nxcompat /guard:cf /integritycheck /entry:FxDriverEntry /out:package\CamWispAudio.sys /libpath:"$wdk/Lib/$version/km/x64" /libpath:"$wdk/Lib/wdf/kmdf/x64/1.33" *.obj wdfdriverentry.lib wdfldr.lib portcls.lib stdunk.lib libcntpr.lib ntoskrnl.lib hal.lib wmilib.lib bufferoverflowfastfailk.lib ks.lib
    if ($LASTEXITCODE) { throw "Link failed" }
    & "$wdk/tools/$version/x64/infverif.exe" /w "$out/package/CamWispAudio.inf"
    if ($LASTEXITCODE) { throw "INF validation failed" }
    & "$wdk/bin/$version/x86/Inf2Cat.exe" /driver:"$out/package" /os:10_CO_X64,10_NI_X64,10_GE_X64
    if ($LASTEXITCODE) { throw "Catalog failed" }
} finally {
    Pop-Location
}
