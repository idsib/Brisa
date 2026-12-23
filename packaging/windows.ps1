$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$out = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target' }
$dist = (New-Item -Force -ItemType Directory "$out/dist").FullName
$app = (New-Item -Force -ItemType Directory "$out/Brisa").FullName
Copy-Item "$out/release/Brisa.exe", "Brisa.txt" $app
python notices.py > "$app/ThirdParty.txt"
Compress-Archive "$app/*" "$dist/Brisa-Windows-x64-portable.zip" -Force
$version = python -c 'import tomllib; print(tomllib.load(open("Cargo.toml","rb"))["package"]["version"])'
$iscc = "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe"
& $iscc "/DVersion=$version" "/DSource=$app" "/O$dist" packaging/brisa.iss
if (!(Test-Path "$dist/Brisa-Windows-x64-Setup.exe")) { throw 'Installer missing' }
