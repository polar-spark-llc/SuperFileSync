# Fixed Task Scheduler operations. Values from the UI arrive as JSON data.
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
try {
    $q = $env:SFS_SCHEDULE_REQUEST | ConvertFrom-Json
    $user = [Security.Principal.WindowsIdentity]::GetCurrent()
    $prefix = 'SuperFileSync-' + $user.User.Value + '-'
    $marker = 'Polar Spark LLC / SuperFileSync'
    $svc = New-Object -ComObject 'Schedule.Service'
    $svc.Connect()
    $folder = $svc.GetFolder('\')
    $name = $prefix + $q.id
    $current = $null
    function IsOwned($t) {
        return $t.Name.StartsWith($prefix) -and $t.Definition.RegistrationInfo.Source -eq $marker
    }
    if ($q.op -ne 'list') {
        if ($q.id -notmatch '^[a-f0-9]{32}$') { throw 'Invalid job identifier.' }
        foreach ($t in $folder.GetTasks(1)) {
            if ($t.Name -eq $name) {
                if (!(IsOwned $t) -or $t.Definition.RegistrationInfo.Documentation -ine $q.job) { throw 'This task belongs to another registration.' }
                $current=$t
                break
            }
        }
    }
    if ($q.op -eq 'save') {
        $at=[datetime]::Today.Add([timespan]::ParseExact($q.time,'hh\:mm',[Globalization.CultureInfo]::InvariantCulture))
        if ($at -le [datetime]::Now) { $at=$at.AddDays(1) }
        $def=$svc.NewTask(0)
        $def.RegistrationInfo.Author=$user.Name
        $def.RegistrationInfo.Source=$marker
        $def.RegistrationInfo.Documentation=$q.job
        $def.RegistrationInfo.Description='Synchronize the saved SuperFileSync job. Manage this task in SuperFileSync.'
        $logon=if($q.signed_out){2}else{3}
        $def.Principal.UserId=$user.User.Value
        $def.Principal.LogonType=$logon
        $def.Principal.RunLevel=0
        $def.Settings.StartWhenAvailable=$true
        $def.Settings.MultipleInstances=2
        $def.Settings.DisallowStartIfOnBatteries=$false
        $def.Settings.StopIfGoingOnBatteries=$false
        $def.Settings.ExecutionTimeLimit='PT0S'
        if ($q.cadence -eq 'Daily') {
            $trigger=$def.Triggers.Create(2)
            $trigger.DaysInterval=1
        } elseif ($q.cadence -eq 'Weekdays') {
            $trigger=$def.Triggers.Create(3)
            $trigger.WeeksInterval=1
            $trigger.DaysOfWeek=62
        } else { throw 'Unknown schedule frequency.' }
        $trigger.StartBoundary=$at.ToString('yyyy-MM-ddTHH:mm:ss')
        $action=$def.Actions.Create(0)
        $action.Path=$q.exe
        $action.Arguments='--scheduled ' + [char]34 + $q.job + [char]34 + ' --yes'
        $action.WorkingDirectory=[IO.Path]::GetDirectoryName($q.exe)
        $flags=if($null -eq $current){2}else{4}
        $null=$folder.RegisterTaskDefinition($name,$def,$flags,$user.User.Value,$null,$logon)
        $saved=$folder.GetTask($name)
        if (!(IsOwned $saved) -or $saved.Definition.Actions.Item(1).Path -ine $q.exe) { throw 'Windows could not verify the registered task.' }
    } elseif ($q.op -eq 'remove') {
        if ($null -ne $current) { $folder.DeleteTask($name,0) }
    } elseif ($q.op -ne 'list') { throw 'Unknown operation.' }
    $items=@(foreach ($t in $folder.GetTasks(1)) {
        if (IsOwned $t) {
            $d=$t.Definition
            $tr=$d.Triggers.Item(1)
            $cadence=if($tr.Type -eq 3){'Weekdays'}else{'Daily'}
            $last=if($t.LastRunTime.Year -gt 2000){$t.LastRunTime.ToString('yyyy-MM-dd HH:mm')}else{'Never'}
            $next=if($t.Enabled -and $t.NextRunTime.Year -gt 2000){$t.NextRunTime.ToString('yyyy-MM-dd HH:mm')}else{'Not scheduled'}
            [ordered]@{job=$d.RegistrationInfo.Documentation;cadence=$cadence;time=([datetime]$tr.StartBoundary).ToString('HH:mm');signed_out=($d.Principal.LogonType -eq 2);next=$next;last=$last;result=[long]$t.LastTaskResult;enabled=[bool]$t.Enabled;running=($t.State -eq 4)}
        }
    })
    [Console]::Write((ConvertTo-Json -InputObject $items -Compress))
} catch {
    [Console]::Error.Write($_.Exception.Message)
    exit 1
}
