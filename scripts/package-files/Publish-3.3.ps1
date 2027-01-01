# Makes the release 3.3 on GitHub: the checked zips of 1 January (folder test-build-dlss5), the source with DLSS 5, and release-notes-3.3.md.
# The zips of 31 December stay on this PC in the folder release-3.3.
# The release of 3.2 is not touched. Uses your own GitHub sign-in (gh).
$ErrorActionPreference = 'Stop'
$repo = 'codyrainy1/Engine-Hook-Enhanced'
$tag = 'v3.3-enhanced-1'
$branch = 'main'
$sha = [ordered]@{
    AVX2 = '0abb25b7e19d61c898223995a2e781a4eb1bd6e1274356afb7f2c98e5cb186e4'
    Zen3 = 'b5797909bac36d043a70861bc4620608cecf0fdf64293feedab5dd63a0d4f4c6'
    Zen4 = '1d240c1d1cd06cedf34605d2d27474a1cb27077f237f9f12c7982ef9e1edaadd'
    Zen5 = 'e1b536233853f239eb51f3cfc59ded6886f6f8e02080ab02a0dbce2d4aebb805'
}
# With the DLSS 5 file in it, that file alone (the build from source downloads it from this page), and the source with it.
$more = [ordered]@{
    'Engine-Hook-Enhanced-Zen3-DLSS5.zip' = 'c3aace2ba276a99fb0f6c60130cbfd41235931643618a8e07163e8364e2f86c1'
    'DLSS5-file.zip' = '97db059bca818378e6eb294a22f2b0ee3a2ec12ffa212727c6e2c276ba1661f1'
    'Engine-Hook-Enhanced-Zen3-DLSS5-Source.zip' = '5300582a9c646602563cb0b30bccad2815019a92f5ef77921e2d8cf2d33cb071'
}
$notes = Join-Path $PSScriptRoot 'release-notes-3.3.md'
if (-not (Test-Path -LiteralPath $notes)) { throw 'release-notes-3.3.md is missing.' }
$files = foreach ($k in $sha.Keys) {
    $f = Join-Path $PSScriptRoot "..\test-build-dlss5\Engine-Hook-Enhanced-$k.zip"
    if (-not (Test-Path -LiteralPath $f) -or (Get-FileHash -LiteralPath $f).Hash -ne $sha[$k]) { throw "$k is not the checked file. Nothing was put online." }
    (Resolve-Path -LiteralPath $f).Path
}
$files = @($files) + @(foreach ($name in $more.Keys) {
    $f = Join-Path $PSScriptRoot "..\test-build-dlss5\$name"
    if ($name -like '*-Source.zip') { $f = Join-Path $PSScriptRoot "..\$name" }
    if (-not (Test-Path -LiteralPath $f) -or (Get-FileHash -LiteralPath $f).Hash -ne $more[$name]) { throw "$name is not the checked file. Nothing was put online." }
    (Resolve-Path -LiteralPath $f).Path
})
$gh = (Get-Command gh -ErrorAction SilentlyContinue).Source
if (-not $gh) { $gh = "$env:ProgramFiles\GitHub CLI\gh.exe" }
if (-not (Test-Path -LiteralPath $gh)) {
    Write-Host 'Installing the GitHub CLI...'
    winget install --id GitHub.cli -e --accept-source-agreements --accept-package-agreements
    if (-not (Test-Path -LiteralPath $gh)) { throw 'The GitHub CLI is not there. Get it from https://cli.github.com and run this again.' }
}
# (With 'Stop' a word on the error stream would end the script here.)
$ErrorActionPreference = 'Continue'
& $gh auth status --hostname github.com *> $null
$signedIn = $LASTEXITCODE -eq 0
$ErrorActionPreference = 'Stop'
if (-not $signedIn) {
    & $gh auth login --hostname github.com --git-protocol https --web
    if ($LASTEXITCODE -ne 0) { throw 'Not signed in to GitHub.' }
}
# (Again: a word on the error stream is no end. The answers are looked at one by one.)
$ErrorActionPreference = 'Continue'
& $gh api "repos/$repo/contents/dlss5/LICENSE.txt?ref=$branch" *> $null
if ($LASTEXITCODE -ne 0) { throw "The source of 3.3 is not on GitHub yet ($branch). Nothing was put online." }
& $gh release view $tag --repo $repo *> $null
if ($LASTEXITCODE -eq 0) {
    Write-Host 'Replacing the files on the release page of 3.3. This is about 1.3 GB and takes a while...'
    & $gh release upload $tag $files --clobber --repo $repo
    if ($LASTEXITCODE -ne 0) { throw 'The upload failed.' }
    & $gh release edit $tag --repo $repo --notes-file $notes
    if ($LASTEXITCODE -ne 0) { throw 'The files are up, but the text of the release was not changed.' }
} else {
    Write-Host 'Making the release page of 3.3 and uploading...'
    & $gh release create $tag $files --repo $repo --target $branch --prerelease --title 'Engine Hook Enhanced 3.3' --notes-file $notes
    if ($LASTEXITCODE -ne 0) { throw 'The release could not be made.' }
}
Write-Host "`nDone: https://github.com/$repo/releases/tag/$tag"
Start-Process "https://github.com/$repo/releases/tag/$tag"
