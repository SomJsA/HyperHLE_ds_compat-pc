param([Parameter(Mandatory=$true)][string]$ProgramPath)
$ErrorActionPreference = 'Stop'
$previous = [Environment]::GetEnvironmentVariable('TOUCHHLE_UI_LANGUAGE')
try {
    # Force class initialization in the actual compiled program. The override
    # also prevents ChooseLanguage from saving a preference on the build host.
    $env:TOUCHHLE_UI_LANGUAGE = 'en'
    $assembly = [Reflection.Assembly]::Load([IO.File]::ReadAllBytes((Resolve-Path -LiteralPath $ProgramPath).Path))
    $type = $assembly.GetType('DeadSpaceUi.UiLanguage', $true)
    $flags = [Reflection.BindingFlags]'Static,NonPublic'
    $choose = $type.GetMethod('ChooseLanguage', $flags)
    $translate = $type.GetMethod('Translate', $flags)
    $installer = $assembly.GetType('DeadSpaceInstaller.InstallerLanguage')
    foreach ($label in @('Internal Render', 'Base Scale', 'HD Subtitle Style', 'Button Prompts', 'Audio Buffer', 'Uninstall DeadSpaceMobile-Restored')) {
        $choose.Invoke($null, @('zh'))
        $localized = $translate.Invoke($null, @($label))
        if ($localized -notmatch '[\u4e00-\u9fff]') { throw "Missing Chinese label for $label" }
        $choose.Invoke($null, @('en'))
        if ($translate.Invoke($null, @($localized)) -cne $label) { throw "Broken label round trip for $label" }
    }
    if ($installer) {
        $message = $installer.GetMethod('Translate', $flags)
        $choose.Invoke($null, @('zh'))
        $caption = $message.Invoke($null, @('Installer and Game Resources'))
        $choose.Invoke($null, @('en'))
        if ($caption -notmatch '[\u4e00-\u9fff]' -or $message.Invoke($null, @($caption)) -cne 'Installer and Game Resources') {
            throw 'Broken installer localization.'
        }
    }
    Write-Output ("PASS UI language initialization and round trips in " + [IO.Path]::GetFileName($ProgramPath))
} finally {
    [Environment]::SetEnvironmentVariable('TOUCHHLE_UI_LANGUAGE', $previous)
}
