#Requires -Version 7
<#
.SYNOPSIS
    Creates a project from a reference and the templates, and runs its gate.

.DESCRIPTION
    Run it from any directory. The destination must be absent or empty. The next
    steps are in csharp/checklists/new-project.md.

.PARAMETER Shape
    http, grpc and worker start from the reference of that name. library starts
    from one type and one test.

.PARAMETER Name
    The name of the solution and the namespace, for example Shop.

.PARAMETER Repository
    <owner>/<repository> on GitHub. It names the image.

.PARAMETER Ref
    The handbook revision that the project links to.

.EXAMPLE
    pwsh <handbook>/csharp/templates/new-project.ps1 -Shape http -Name Shop -Repository acme/shop -Destination ~/git/shop
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory)] [ValidateSet('http', 'grpc', 'worker', 'library')] [string]$Shape,
    [Parameter(Mandatory)] [ValidatePattern('^[A-Z][A-Za-z0-9]*$')] [string]$Name,
    [Parameter(Mandatory)] [ValidatePattern('^[\w.-]+/[\w.-]+$')] [string]$Repository,
    [Parameter(Mandatory)] [string]$Destination,
    [string]$Ref = 'main'
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false

$shapes = @{
    http    = @{ Reference = 'exampleservice'; Prefix = $Name; HostProject = "$Name.Api"
        Features = 'http', 'service', 'image', 'database', 'auth', 'integration'; Skip = @() }
    grpc    = @{ Reference = 'examplegrpc'; Prefix = "$Name.Grpc"; HostProject = "$Name.Grpc.Api"
        Features = 'grpc', 'service', 'image', 'auth'; Skip = 'docker-compose.yml', 'k8s/migrate-job.yaml' }
    worker  = @{ Reference = 'exampleworker'; Prefix = "$Name.Worker"; HostProject = "$Name.Worker"
        Features = 'worker', 'image', 'database', 'broker', 'integration'; Skip = 'ApiBoundary.targets' }
    library = @{ Reference = ''; Prefix = $Name; HostProject = $Name
        Features = , 'package'
        Skip = 'ApiBoundary.targets', 'Dockerfile', '.dockerignore', 'docker-compose.yml', 'k8s/deployment.yaml',
        'k8s/migrate-job.yaml', 'docs/runbook.md' }
}
$plan = $shapes[$Shape]
$handbook = Split-Path -Parent $PSScriptRoot
$project = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Destination)

function Write-Text([string]$Path, [string]$Text) {
    New-Item -ItemType Directory -Force -Path (Split-Path -Parent $Path) | Out-Null
    [IO.File]::WriteAllText($Path, $Text.ReplaceLineEndings("`n"))
}

# Orders.Api becomes Shop.Api and OrdersMetrics becomes ShopMetrics. The sample
# resource keeps its name: Order, OrdersService, ListOrders, /orders and orders.reader.
function Rename-Text([string]$Text) {
    $Text = $Text -creplace '(?<![\w.])Orders\.(?=[A-Z]|slnx)', "$Name."
    $Text = $Text -creplace '(?<!List|Stream)Orders(?=[A-Z])(?!Service)', $Name
    return $Text.Replace('DefaultName = "orders', "DefaultName = `"$($Name.ToLowerInvariant())")
}

function Copy-Reference {
    $source = Join-Path $handbook "reference/$($plan.Reference)"
    $files = Get-ChildItem -LiteralPath $source -Recurse -File -Force |
        Where-Object { $_.FullName -notmatch '[\\/](bin|obj|artifacts|TestResults|\.git)[\\/]' }
    foreach ($file in $files) {
        $relative = [IO.Path]::GetRelativePath($source, $file.FullName)
        # Recipes/ proves samples of the handbook. The region in the project file names its packages.
        if ($relative -eq 'README.md' -or $relative -match '[\\/]Recipes[\\/]') { continue }
        $text = [IO.File]::ReadAllText($file.FullName)
        if ($file.Extension -eq '.csproj') { $text = Select-Region $text }
        Write-Text (Join-Path $project (Rename-Text $relative)) (Rename-Text $text)
    }
}

# Keeps the regions of this shape. The marker lines always go.
function Select-Region([string]$Text) {
    $kept = [System.Collections.Generic.List[string]]::new()
    $open = [System.Collections.Generic.Stack[bool]]::new()
    foreach ($line in $Text -split "`n") {
        if ($line -match '^\s*(?:#|<!--) region ([\w-]+)') { $open.Push($plan.Features -contains $Matches[1]) }
        elseif ($line -match '^\s*(?:#|<!--) endregion') { [void]$open.Pop() }
        elseif (-not $open.Contains($false)) { $kept.Add($line) }
    }
    return ($kept -join "`n") -replace '(?m)^# When you copy this file by hand(.*\n#)*?.*region comments\.\n', ''
}

function Complete-Template([string]$Text) {
    # Pairs and not a hashtable, because its keys ignore the letter case.
    $values = @(
        , @('<HANDBOOK_URL>', "https://github.com/BonzTM/coding-handbook/blob/$Ref/csharp")
        , @('<App>.Api', $plan.HostProject)
        , @('<App>', $plan.Prefix)
        , @('<app>', $Name.ToLowerInvariant())
        , @('<org>/<repo>', $Repository.ToLowerInvariant())
        , @('<project-name>', $Name)
    )
    foreach ($pair in $values) { $Text = $Text.Replace($pair[0], $pair[1]) }
    return $Text
}

# The Template Index says where each file goes. A file of the reference wins.
function Install-Template {
    $index = [IO.File]::ReadAllText((Join-Path $PSScriptRoot 'README.md'))
    foreach ($row in [regex]::Matches($index, '(?m)^\| \[[^\]]+\]\(([^)]+)\) \| `([^`]+)`')) {
        $target = Complete-Template $row.Groups[2].Value
        $path = Join-Path $project $target
        $isSource = $target -match '^src/|NNNN'
        if ($isSource -or $plan.Skip -contains $target -or (Test-Path -LiteralPath $path)) { continue }
        $text = [IO.File]::ReadAllText((Join-Path $PSScriptRoot $row.Groups[1].Value)).ReplaceLineEndings("`n")
        if ($target -like '*.md') { $text = $text -replace '^<!--[\s\S]*?-->\s*', '' } # instructions for a manual copy
        Write-Text $path (Complete-Template (Select-Region $text))
    }
}

function Write-LibraryStarter {
    Write-Text "$project/$Name.slnx" @"
<Solution>
  <Folder Name="/src/">
    <Project Path="src/$Name/$Name.csproj" />
  </Folder>
  <Folder Name="/tests/">
    <Project Path="tests/$Name.UnitTests/$Name.UnitTests.csproj" />
  </Folder>
</Solution>
"@
    Write-Text "$project/src/$Name/$Name.csproj" @"
<Project Sdk="Microsoft.NET.Sdk">

  <PropertyGroup>
    <IsPackable>true</IsPackable>
    <PackageId>$Name</PackageId>
    <Description>TODO: one sentence for the package page.</Description>
    <PackageLicenseExpression>TODO: license</PackageLicenseExpression>
    <PackageReadmeFile>README.md</PackageReadmeFile>
    <RepositoryUrl>https://github.com/$Repository</RepositoryUrl>
    <IncludeSymbols>true</IncludeSymbols>
    <SymbolPackageFormat>snupkg</SymbolPackageFormat>
    <!-- After the first release, set PackageValidationBaselineVersion to it. The
         pack then fails on a breaking change. -->
    <EnablePackageValidation>true</EnablePackageValidation>
  </PropertyGroup>

  <ItemGroup>
    <None Include="../../README.md" Pack="true" PackagePath="/" />
  </ItemGroup>

</Project>
"@
    Write-Text "$project/src/$Name/Slug.cs" @"
namespace $Name;

/// <summary>A sample type. Replace it.</summary>
public static class Slug
{
    /// <summary>Joins the words with a hyphen.</summary>
    public static string Create(params ReadOnlySpan<string> words) => string.Join('-', words);
}
"@
    Write-Text "$project/tests/$Name.UnitTests/$Name.UnitTests.csproj" @"
<Project Sdk="Microsoft.NET.Sdk">

  <PropertyGroup>
    <OutputType>Exe</OutputType>
    <UseMicrosoftTestingPlatformRunner>true</UseMicrosoftTestingPlatformRunner>
    <IsPackable>false</IsPackable>
  </PropertyGroup>

  <ItemGroup>
    <ProjectReference Include="../../src/$Name/$Name.csproj" />
  </ItemGroup>

  <ItemGroup>
    <PackageReference Include="xunit.v3" />
    <PackageReference Include="Microsoft.Testing.Extensions.CodeCoverage" />
  </ItemGroup>

</Project>
"@
    Write-Text "$project/tests/$Name.UnitTests/SlugTests.cs" @"
using Xunit;

namespace $Name.UnitTests;

public sealed class SlugTests
{
    [Fact]
    public void Create_JoinsWords()
    {
        Assert.Equal("a-b", Slug.Create("a", "b"));
    }
}
"@
}

function Invoke-Step([string]$Label, [scriptblock]$Command) {
    & $Command
    if ($LASTEXITCODE -ne 0) { throw "$Label failed with exit code $LASTEXITCODE." }
}

if ((Test-Path -LiteralPath $project) -and @(Get-ChildItem -LiteralPath $project -Force).Count -gt 0) {
    throw "$project is not empty."
}

if ($plan.Reference) { Copy-Reference } else { Write-LibraryStarter }
Install-Template
if ($Shape -eq 'library') {
    # Other people read its comments, and can call it with a synchronization context.
    $path = Join-Path $project '.editorconfig'
    $text = [IO.File]::ReadAllText($path)
    foreach ($rule in 'CS1591', 'CA2007') { # only the first one; the section for tests keeps "none"
        $text = [regex]::new("(?m)^(dotnet_diagnostic\.$rule\.severity =) none$").Replace($text, '$1 warning', 1)
    }
    Write-Text $path $text
}

Push-Location $project
try {
    Invoke-Step 'git init' { git init --quiet --initial-branch main }
    Invoke-Step 'restore' { dotnet restore --force-evaluate }
    # The new name changes the order of the using directives.
    Invoke-Step 'format' { ./verify.ps1 -Stage format -Fix }
    Invoke-Step 'gate' { ./verify.ps1 }
}
finally { Pop-Location }

Write-Host "`nCreated $project. Replace these placeholders:" -ForegroundColor Green
Get-ChildItem -LiteralPath $project -Recurse -File -Force -Include '*.md', '*.yml', '*.yaml', 'CODEOWNERS', '*.csproj' |
    Select-String -Pattern '<[A-Za-z][^<>=/"]*>|TODO:' -CaseSensitive |
    Where-Object { $_.Path -notmatch '[\\/]artifacts[\\/]' } |
    Where-Object { $_.Line -match 'TODO:' -or $_.Path -notlike '*.csproj' } | # an XML element is no placeholder
    Group-Object Path | ForEach-Object { Write-Host "  $([IO.Path]::GetRelativePath($project, $_.Name)): $($_.Count)" }
Write-Host 'Add a LICENSE file. Then continue with csharp/checklists/new-project.md.'
