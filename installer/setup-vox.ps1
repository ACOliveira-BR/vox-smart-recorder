$ErrorActionPreference = "Stop"

$VoxHome = Join-Path ([Environment]::GetFolderPath("MyDocuments")) "VOX"
$ModelsDir = Join-Path $VoxHome "Models"
New-Item -ItemType Directory -Force -Path $ModelsDir | Out-Null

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

Write-Host "`nTudo pronto! Abra o aplicativo VOX." -ForegroundColor Green
