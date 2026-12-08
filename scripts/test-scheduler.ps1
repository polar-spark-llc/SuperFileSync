#requires -Version 7.0
# Creates one uniquely identified task for disposable folders and unregisters it in finally.
param([Parameter(Mandatory)][string]$Bin,[Parameter(Mandatory)][string]$Scratch)
$ErrorActionPreference='Stop'
$sfs=(Get-Item (Join-Path $Bin 'sfs.exe')).FullName
$root=Join-Path ([IO.Path]::GetFullPath($Scratch)) ('Schedule QA '+[guid]::NewGuid().ToString('N'))
$left=Join-Path $root 'left';$right=Join-Path $root 'right'
$null=New-Item -ItemType Directory $left,$right -Force
$job=Join-Path $root 'Sample job.json'
@{left=$left;right=$right;mode='Update'} | ConvertTo-Json | Set-Content -LiteralPath $job
Set-Content -LiteralPath "$left\notes.txt" 'scheduled copy'
$task=$null
try {
    # Choose a trigger well outside the test. Run this task once on demand.
    $time=[datetime]::Now.AddHours(6).ToString('HH:mm')
    $list=& $sfs schedule set $job daily $time --yes | ConvertFrom-Json
    if($LASTEXITCODE -or !($list|Where-Object job -eq $job)){throw 'Registration failed'}
    $list=& $sfs schedule set $job weekdays $time --yes | ConvertFrom-Json
    $row=@($list|Where-Object job -eq $job)
    if($LASTEXITCODE -or $row.Count -ne 1 -or $row[0].cadence -ne 'Weekdays' -or $row[0].time -ne $time){throw 'Schedule update failed'}
    $svc=New-Object -ComObject Schedule.Service
    $svc.Connect()
    $folder=$svc.GetFolder('\')
    $task=@($folder.GetTasks(1)|Where-Object {$_.Name -like 'SuperFileSync-*' -and $_.Definition.RegistrationInfo.Documentation -eq $job})[0]
    if(!$task){throw 'Test task not found'}
    $expected=(Get-Item (Join-Path $Bin 'SuperFileSync.exe')).FullName
    if($task.Definition.Actions.Item(1).Path -ne $expected){throw 'Incorrect scheduled action'}
    $null=$task.Run($null)
    $until=[datetime]::UtcNow.AddSeconds(60)
    do {Start-Sleep -Milliseconds 300;$task=$folder.GetTask($task.Name)} until (($task.State -ne 4 -and $task.LastRunTime.Year -gt 2000 -and (Test-Path "$right\notes.txt")) -or [datetime]::UtcNow -ge $until)
    if($task.LastTaskResult -ne 0 -or (Get-Content "$right\notes.txt") -ne 'scheduled copy'){throw "Scheduled sync failed with result $($task.LastTaskResult)"}
    Write-Output "Created, updated and ran a silent Windows task successfully. Next trigger $($task.NextRunTime)."
} finally {
    $remain=& $sfs schedule remove $job --yes | ConvertFrom-Json
    if($LASTEXITCODE -or ($remain|Where-Object job -eq $job)){throw 'Could not remove test schedule'}
    Write-Output 'Verified that the disposable task is unregistered.'
    if($task -and $task.Name -match '-([a-f0-9]{32})$'){
        $record=Join-Path $env:LOCALAPPDATA ("Polar Spark/SuperFileSync/scheduled-runs/"+$Matches[1]+".json")
        if(Test-Path -LiteralPath $record){Remove-Item -LiteralPath $record}
    }
}
