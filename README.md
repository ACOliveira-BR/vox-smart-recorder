# VOX — Smart Recorder & Transcription

Aplicativo minimalista de gravação, gerenciamento e transcrição de áudio integrado ao **Raycast**, com processamento **100% local por padrão** (`whisper.cpp`), suporte opcional a APIs externas com chave própria e prompts personalizáveis.

## 1. Instalação (Windows 64-bit)

1. Baixe `VOX-Setup-x64.exe` na aba **Actions / Releases** do repositório.
2. Execute o instalador (não exige privilégios de administrador).
3. Ao final, confirme o download do modelo local **Whisper Small** (~466 MB) no assistente.
4. Certifique-se de ter `ffmpeg.exe` e `whisper-cli.exe` disponíveis no `PATH` ou na pasta `%LOCALAPPDATA%\VOX\bin`.
5. No **Raycast**, importe a pasta `raycast-extension/` (`npm install && npm run dev`).

## 2. Fluxo Rápido de Uso

1. **Importar ou Gravar:**
   - `VOX — Import Audio`: selecione arquivos (`MP3`, `WAV`, `M4A`, `AAC`, `FLAC`, `OGG`, `OPUS`). O arquivo original é sempre preservado em `Documentos\VOX\Audio\`.
   - `VOX — Record`: inicia e encerra gravação direta pelo microfone.
   - `VOX — Connect Recorder`: detecta gravadores USB (transferência direta sem duplicatas) e dispositivos Bluetooth LE.
2. **Transcrever Localmente:**
   - Abra `VOX — Open`, selecione a gravação e pressione **Enter** (`Transcrever (Local)`).
   - A transcrição ocorre offline via `whisper.cpp` (idioma padrão `pt`), gerando `.json` (com timestamps) e `.md`.
3. **Aplicar Prompts e Exportar:**
   - `VOX — Prompts`: visualize ou edite os 10 modelos prontos (Ata de reunião, Resumo executivo, Plano de ação, etc.).
   - `VOX — Settings`: opcionalmente salve sua chave do **Google Gemini**, **Groq** ou **OpenAI** no Windows Credential Manager para pós-processamento ou transcrição online.
   - Em `VOX — Open`, use o Action Panel para exportar em `MD`, `TXT`, `DOCX`, `PDF`, `JSON`, `SRT` ou `VTT`.
4. **Pesquisar:**
   - `VOX — Search`: busca instantânea (SQLite FTS5) em todas as transcrições.

## 3. Privacidade e Desempenho

- O `vox-core.exe` inicia sob demanda e encerra automaticamente após 10 minutos ocioso (0% de CPU/RAM em repouso).
- API restrita a `127.0.0.1:48215` com Bearer Token de sessão local.
- Nenhum áudio é enviado a servidores externos sem ação explícita do usuário.
