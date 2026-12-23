# CI only: types into the focused KeyPulse window, checks the count, takes screenshots.
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
trap { Write-Host "::error::line $($_.InvocationInfo.ScriptLineNumber): $($_.Exception.Message)"; exit 1 }
if (-not (Test-Path HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize)) { New-Item -Force HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize | Out-Null }
$data = "$env:APPDATA\KeyPulse\data.json"
New-Item -ItemType Directory -Force shots | Out-Null
function Run($exe, $name, $light) {
  Stop-Process -Name keypulse -Force -ErrorAction SilentlyContinue; Start-Sleep 2
  Remove-Item "$env:APPDATA\KeyPulse" -Recurse -Force -ErrorAction SilentlyContinue
  Set-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize AppsUseLightTheme $light -Type DWord
  $p = Start-Process $exe -PassThru; Start-Sleep 8
  $ws = New-Object -ComObject WScript.Shell; $focused = $ws.AppActivate($p.Id); Start-Sleep 1
  1..20 | ForEach-Object { $ws.SendKeys("a"); Start-Sleep -Milliseconds 80 }
  Start-Sleep 13
  $b = [Windows.Forms.Screen]::PrimaryScreen.Bounds
  $img = New-Object Drawing.Bitmap $b.Width, $b.Height
  [Drawing.Graphics]::FromImage($img).CopyFromScreen(0, 0, 0, 0, $img.Size)
  $img.Save("$PWD\shots\$name.png")
  $keys = 0
  if (Test-Path $data) { (Get-Content $data -Raw | ConvertFrom-Json).days.PSObject.Properties | ForEach-Object { $keys += $_.Value.keys } }
  Write-Host "::notice::$name focused=$focused running=$(-not $p.HasExited) keys=$keys"
  Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
}
$env:SLINT_BACKEND = "winit-software"
# the released version first, to reproduce the reported bug
gh release download v0.1.3 -p KeyPulse-Setup.exe -D old
(Start-Process old\KeyPulse-Setup.exe "/VERYSILENT" -PassThru).WaitForExit()  # -Wait would also wait for the launched app
Run "$env:LOCALAPPDATA\Programs\KeyPulse\keypulse.exe" "old" 1
Run "$PWD\target\release\keypulse.exe" "new-light" 1
Run "$PWD\target\release\keypulse.exe" "new-dark" 0
Set-Location shots
git init -q -b ci-shots --object-format=sha256
git add -A; git -c user.name=ci -c user.email=ci@users.noreply.github.com commit -qm screenshots
git push -qf "https://x-access-token:$($env:GH_TOKEN)@github.com/$($env:GITHUB_REPOSITORY).git" ci-shots
