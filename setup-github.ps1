$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
function Run-Native { param([string]$Exe, [string[]]$Arguments) & $Exe @Arguments; if ($LASTEXITCODE -ne 0) { throw "$Exe failed ($LASTEXITCODE)" } }
foreach ($tool in @('git','gh')) { if (!(Get-Command $tool -ErrorAction SilentlyContinue)) { throw "Install $tool first and reopen this window." } }
& gh auth status
if ($LASTEXITCODE -ne 0) { Run-Native 'gh' @('auth','login','--hostname','github.com','--git-protocol','https','--web') }
$login = & gh api user --jq .login
if ($LASTEXITCODE -ne 0 -or $login -ne 'orbitzxofc123') { throw 'Sign in to the orbitzxofc123 GitHub account to publish this app.' }
$repo = 'orbitzxofc123/rust-notepad'
& gh repo view $repo --json name 2>$null
if ($LASTEXITCODE -eq 0) { throw "Repository $repo already exists. To avoid overwriting it, clone it or ask for help." }
Write-Host "This creates PUBLIC repository $repo and uploads the source files in this folder."
if ((Read-Host 'Type YES to publish the source') -cne 'YES') { return }
if (Test-Path '.git') { throw 'This folder already has Git history. Use a fresh extracted project.' }
Run-Native 'git' @('init','-b','main')
Run-Native 'git' @('config','user.name','orbitzxofc123')
Run-Native 'git' @('config','user.email','349048551+orbitzxofc123@users.noreply.github.com')
Run-Native 'git' @('add','Cargo.toml','src','installer.iss','build-installer.bat','build-windows.bat','README.md','.github','.gitignore','setup-github.ps1','setup-github.bat')
Run-Native 'git' @('commit','-m','Initial Notepad release with updater')
Run-Native 'gh' @('auth','setup-git')
Run-Native 'gh' @('repo','create',$repo,'--public','--source=.','--remote=origin','--push')
Run-Native 'git' @('tag','v0.2.0')
Run-Native 'git' @('push','origin','v0.2.0')
Write-Host "Build submitted. View progress: https://github.com/$repo/actions"
Write-Host "Install the first release from: https://github.com/$repo/releases/latest"
