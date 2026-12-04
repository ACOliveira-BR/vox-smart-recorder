# VOX — Smart Recorder & Transcription (Desktop Standalone)

Aplicativo desktop completo e independente para **Windows 64-bit** (com arquitetura compatível com macOS), com interface minimalista inspirada no estilo **Raycast** (paleta de comandos, navegação por teclado, cantos arredondados e zero distrações).

- **100% local por padrão** (`whisper.cpp` offline, SQLite + FTS5).
- **Sem assinatura mensal** e **sem dependência do Raycast instalado**.
- **Provedores online opcionais** (Google Gemini, Groq e OpenAI) com chaves protegidas no **Windows Credential Manager**.
- **Prompts personalizáveis** para gerar atas, resumos executivos, planos de ação e relatórios.
- **Exportação nativa** em `MD`, `TXT`, `DOCX`, `PDF`, `JSON`, `SRT` e `VTT`.
- **Conectividade de dispositivos** via USB Mass Storage (transferência direta sem duplicatas) e scanner Bluetooth LE.

## Instalação (Windows 64-bit)

1. Acesse a aba **Releases** do repositório e baixe:
   - `VOX_0.1.0_x64-setup.exe` (instalador por usuário — não exige administrador), ou
   - `vox.exe` (executável portátil).
2. Execute o `VOX`. Ele abrirá diretamente com sua interface gráfica própria (sem janela preta de terminal).
3. Para transcrição local offline, coloque `ffmpeg.exe` e `whisper-cli.exe` no `PATH` (ou na pasta `Documentos\VOX\bin`) e baixe o modelo `ggml-small.bin` em `Documentos\VOX\Models\` (pode usar o script `installer/setup-vox.ps1`).

## Atalhos de Teclado

- `Ctrl + 1..6`: alternar rapidamente entre Gravações, Gravar, Dispositivos, Prompts, Busca e Configurações.
- `↑` / `↓`: navegar na lista.
- `Enter`: executar ação principal (transcrever / abrir).
- `Ctrl + I`: importar arquivo de áudio.
- `Ctrl + K`: focar na barra de busca / filtro.
