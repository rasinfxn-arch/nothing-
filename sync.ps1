# Gets the crew's newest source from GitHub, and sends yours. Both of you use only this one.
#   .\sync.ps1                      gets the newest source; what you changed here stays
#   .\sync.ps1 "what I changed"     sends your changes too: GitHub combines, tests and makes the final build of them
# If you both changed the same lines it stops and names the files. Put both changes together in them, then run it again.
param([string]$Says)
$ErrorActionPreference = 'Stop'
$env:Path = "$env:USERPROFILE\github-tools\git\cmd;$env:USERPROFILE\github-tools\gh\bin;$env:Path"
Set-Location -LiteralPath $PSScriptRoot
foreach ($need in 'git', 'gh') { if (-not (Get-Command $need -ErrorAction SilentlyContinue)) { throw "$need is missing on this PC. CLAUDE.md says how to get it." } }

function Stop-IfBoth {
    $both = @(git diff --name-only --diff-filter=U)
    if ($both) { throw "You both changed the same lines in: $($both -join ', '). Put both changes together there (take out the <<<<, ==== and >>>> lines), then run this again." }
}

# The last time it stopped because of that.
if ((Test-Path '.git\rebase-merge') -or (Test-Path '.git\rebase-apply')) {
    if (git grep -lE '^(<<<<<<<|>>>>>>>) ' -- . ) { throw "There are still <<<< and >>>> lines in: $((git grep -lE '^(<<<<<<<|>>>>>>>) ' -- .) -join ', ')" }
    git add -A
    git -c core.editor=true rebase --continue
    if ($LASTEXITCODE -ne 0) { Stop-IfBoth; throw 'git could not put the changes together' }
}
if ($Says) {
    if (-not (git config user.email)) {
        $me = gh api user | ConvertFrom-Json
        git config user.name $me.login
        # GitHub's own stand-in address, so nobody's e-mail is in the project.
        git config user.email "$($me.id)+$($me.login)@users.noreply.github.com"
    }
    python -B tools\share_check.py
    if ($LASTEXITCODE -ne 0) { throw 'Nothing was sent: the files above must not go to GitHub.' }
    git add -A
    git diff --cached --quiet
    if ($LASTEXITCODE -ne 0) {
        git commit -q -m $Says
        if ($LASTEXITCODE -ne 0) { throw 'git could not save your changes' }
    }
}
git pull -q --rebase --autostash origin main
if ($LASTEXITCODE -ne 0) { Stop-IfBoth; throw 'GitHub could not be reached, or it said no. Nothing of yours is lost.' }
Stop-IfBoth
if ($Says) {
    git push -q origin HEAD:main
    if ($LASTEXITCODE -ne 0) { throw 'Somebody else sent something at the same moment. Run this again.' }
    "sent: $(git log -1 --format='%h %s')"
    'GitHub now builds and tests it (about 10 to 15 minutes): gh run watch'
} else {
    "newest: $(git log -1 --format='%h %s (%an, %ar)')"
    $mine = @(git status --porcelain)
    if ($mine) { "changed here and not sent yet: $($mine.Count) files" }
}
exit 0