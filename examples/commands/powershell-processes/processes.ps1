param([string]$Query = "")

[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)

$items = @(Get-Process |
  Where-Object { $_.ProcessName -like "*$Query*" } |
  Sort-Object -Property WorkingSet64 -Descending |
  Select-Object -First 8 |
  ForEach-Object {
    [pscustomobject]@{
      title    = $_.ProcessName
      subtitle = "id $($_.Id), $([math]::Round($_.WorkingSet64 / 1MB)) MB"
      action   = [pscustomobject]@{ type = "copy"; value = "$($_.Id)" }
    }
  })

[pscustomobject]@{ version = 1; items = $items } | ConvertTo-Json -Depth 5 -Compress
