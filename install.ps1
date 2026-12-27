# Downloads the newest cc-multitool for Windows, checks it and starts its menu. Nothing is installed before you choose
# "Install" there; the program then goes to %USERPROFILE%\.local\bin. No administrator is needed.
#
#   irm https://raw.githubusercontent.com/TheElevatedOne/cc-multitool/main/install.ps1 | iex
#
# With arguments for the program, for a computer where nobody sits at the menu:
#
#   & ([scriptblock]::Create((irm https://raw.githubusercontent.com/TheElevatedOne/cc-multitool/main/install.ps1))) install --profile recommended --yes
& {
    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue'
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

    $name = 'cc-multitool'
    $base = if ($env:CC_MULTITOOL_RELEASES) { $env:CC_MULTITOOL_RELEASES } else { 'https://github.com' }
    $github = "$base/TheElevatedOne/$name"

    # The newest version: the address leads to its page.
    $request = [Net.WebRequest]::Create("$github/releases/latest")
    $request.AllowAutoRedirect = $false
    $request.UserAgent = $name
    $answer = $request.GetResponse()
    $to = $answer.Headers['Location']
    $answer.Close()
    if ("$to" -notmatch '/releases/tag/([0-9A-Za-z._-]+)') { throw "${name}: $github has no release" }
    $tag = $Matches[1]

    # It also runs on Windows for ARM, which translates it.
    $file = "$name-$tag-windows-x86_64"
    $dir = Join-Path ([IO.Path]::GetTempPath()) "$name-$([Guid]::NewGuid().ToString('N'))"
    New-Item -ItemType Directory $dir | Out-Null
    try {
        Write-Host "Downloading $name $tag"
        $zip = Join-Path $dir "$file.zip"
        Invoke-WebRequest -UseBasicParsing "$github/releases/download/$tag/$file.zip" -OutFile $zip
        Invoke-WebRequest -UseBasicParsing "$github/releases/download/$tag/$file.zip.sha256" -OutFile "$zip.sha256"
        $sum = ((Get-Content "$zip.sha256" -Raw) -split '\s+')[0]
        if ((Get-FileHash $zip -Algorithm SHA256).Hash -ne $sum) { throw "${name}: the download is damaged: its checksum is wrong" }
        Expand-Archive $zip -DestinationPath $dir
        & (Join-Path $dir "$file\$name.exe") @args
    }
    finally {
        Remove-Item -Recurse -Force $dir -ErrorAction SilentlyContinue
    }
} @args
