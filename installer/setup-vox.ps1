$ErrorActionPreference = "Stop"

$VoxHome = Join-Path ([Environment]::GetFolderPath("MyDocuments")) "VOX"
$ModelsDir = Join-Path $VoxHome "Models"
$BinDir = Join-Path $env:LOCALAPPDATA "VOX\bin"

New-Item -ItemType Directory -Force -Path $ModelsDir | Out-Null

$UserPath = [Environment]::GetEnvironmentVariable("Path", "User")
if ($UserPath -notlike "*$BinDir*") {
    [Environment]::SetEnvironmentVariable("Path", "$UserPath;$BinDir", "User")
    Write-Host "VOX adicionado ao PATH do usuário." -ForegroundColor Green
}

$ModelPath = Join-Path $ModelsDir "ggml-small.bin"
if (-not (Test-Path $ModelPath)) {
    $Confirm = Read-Host "Deseja baixar agora o modelo local Whisper Small (~466 MB) para transcrição offline? (S/N)"
    if ($Confirm -match "^[Ss]$") {
        $Url = "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small.bin"
        Write-Host "Baixando ggml-small.bin..." -ForegroundColor Cyan
        Invoke-WebRequest -Uri $Url -OutFile $ModelPath
        Write-Host "Modelo salvo em: $ModelPath" -ForegroundColor Green
    }
}

Write-Host "`nConfiguração concluída. Abra o Raycast e execute 'VOX — Open'." -ForegroundColor Green
