$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
New-Item -ItemType Directory -Force bin | Out-Null
$speech = (Get-ChildItem "$env:windir\Microsoft.NET\assembly\GAC_MSIL\System.Speech" -Filter System.Speech.dll -Recurse | Select-Object -First 1).FullName
& "$env:windir\Microsoft.NET\Framework64\v4.0.30319\csc.exe" /nologo /target:winexe /optimize+ /out:bin\Canopy.exe /reference:$speech /reference:System.Net.Http.dll /reference:System.Web.Extensions.dll *.cs
if ($LASTEXITCODE) { throw 'Build failed' }
if ($args -contains '-Test') {
    $result = Start-Process .\bin\Canopy.exe -ArgumentList '--test' -PassThru -Wait
    Get-Content bin\test.log
    if ($result.ExitCode) { throw 'Tests failed' }
}
