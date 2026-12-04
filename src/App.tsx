import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import {
  AudioWaveform,
  Bluetooth,
  Copy,
  Download,
  FileAudio,
  FileText,
  FolderInput,
  Mic,
  RefreshCw,
  Search,
  Settings,
  Sparkles,
  Square,
  Trash2,
} from "lucide-react";

type Tab = "recordings" | "record" | "devices" | "prompts" | "search" | "settings";

interface Recording {
  id: string;
  title: string;
  original_path: string;
  source: string;
  format: string;
  duration_secs: number;
  size_bytes: number;
  status: string;
  created_at: string;
}

interface PromptTemplate {
  id: string;
  name: string;
  description: string;
  body: string;
  is_default: boolean;
}

interface DeviceInfo {
  id: string;
  name: string;
  adapter_type: string;
  connected: boolean;
  battery_percent?: number;
  supports_direct_transfer: boolean;
  limitation_note?: string;
}

interface DeviceFile {
  id: string;
  name: string;
  path: string;
  size_bytes: number;
  already_imported: boolean;
}

interface SearchHit {
  recording_id: string;
  title: string;
  snippet: string;
}

export default function App() {
  const [tab, setTab] = useState<Tab>("recordings");
  const [query, setQuery] = useState("");
  const [recordings, setRecordings] = useState<Recording[]>([]);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [transcriptionText, setTranscriptionText] = useState<string>("");
  const [generatedDoc, setGeneratedDoc] = useState<string>("");

  const [prompts, setPrompts] = useState<PromptTemplate[]>([]);
  const [selectedPromptId, setSelectedPromptId] = useState<string>("4");
  const [llmProvider, setLlmProvider] = useState<string>("gemini");
  const [whisperModel, setWhisperModel] = useState<string>("small");
  const [whisperLang, setWhisperLang] = useState<string>("pt");

  const [isRecording, setIsRecording] = useState(false);
  const [devices, setDevices] = useState<DeviceInfo[]>([]);
  const [selectedDevice, setSelectedDevice] = useState<DeviceInfo | null>(null);
  const [deviceFiles, setDeviceFiles] = useState<DeviceFile[]>([]);
  const [searchHits, setSearchHits] = useState<SearchHit[]>([]);

  const [apiProvider, setApiProvider] = useState("gemini");
  const [apiKeyInput, setApiKeyInput] = useState("");
  const [newPromptName, setNewPromptName] = useState("");
  const [newPromptDesc, setNewPromptDesc] = useState("");
  const [newPromptBody, setNewPromptBody] = useState("");

  const [busy, setBusy] = useState(false);
  const [toast, setToast] = useState<string | null>(null);
  const inputRef = useRef<HTMLInputElement>(null);

  function notify(msg: string) {
    setToast(msg);
    setTimeout(() => setToast((cur) => (cur === msg ? null : cur)), 4000);
  }

  async function loadRecordings() {
    try {
      const list = await invoke<Recording[]>("list_recordings");
      setRecordings(list);
      if (list.length > 0 && !selectedId) {
        setSelectedId(list[0].id);
      }
    } catch (e) {
      notify(`Erro ao carregar gravações: ${e}`);
    }
  }

  async function loadPrompts() {
    try {
      const list = await invoke<PromptTemplate[]>("list_prompts");
      setPrompts(list);
    } catch (e) {
      notify(`Erro ao carregar prompts: ${e}`);
    }
  }

  async function loadTranscription(recId: string) {
    try {
      const txt = await invoke<string>("get_latest_transcription", { recordingId: recId });
      setTranscriptionText(txt);
    } catch {
      setTranscriptionText("");
    }
    setGeneratedDoc("");
  }

  useEffect(() => {
    loadRecordings();
    loadPrompts();
  }, []);

  useEffect(() => {
    if (selectedId) {
      loadTranscription(selectedId);
    }
  }, [selectedId]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.ctrlKey && e.key.toLowerCase() === "k") {
        e.preventDefault();
        inputRef.current?.focus();
      } else if (e.ctrlKey && e.key.toLowerCase() === "i") {
        e.preventDefault();
        handleImportFile();
      } else if (e.ctrlKey && e.key >= "1" && e.key <= "6") {
        e.preventDefault();
        const tabs: Tab[] = ["recordings", "record", "devices", "prompts", "search", "settings"];
        setTab(tabs[Number(e.key) - 1]);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  async function handleImportFile() {
    try {
      const selected = await open({
        multiple: true,
        filters: [
          {
            name: "Áudio",
            extensions: ["mp3", "wav", "m4a", "aac", "flac", "ogg", "opus"],
          },
        ],
      });
      if (!selected) return;
      const paths = Array.isArray(selected) ? selected : [selected];
      setBusy(true);
      for (const p of paths) {
        const rec = await invoke<Recording>("import_recording", { path: p, source: "file" });
        setSelectedId(rec.id);
      }
      await loadRecordings();
      setTab("recordings");
      notify(`${paths.length} áudio(s) importado(s) preservando o original.`);
    } catch (e) {
      notify(`Falha ao importar: ${e}`);
    } finally {
      setBusy(false);
    }
  }

  async function handleTranscribe(recId: string) {
    setBusy(true);
    notify("Transcrevendo localmente com whisper.cpp...");
    try {
      const res = await invoke<{ text: string }>("transcribe_local", {
        recordingId: recId,
        model: whisperModel,
        language: whisperLang,
      });
      setTranscriptionText(res.text);
      await loadRecordings();
      notify("Transcrição local concluída.");
    } catch (e) {
      notify(`Erro na transcrição: ${e}`);
    } finally {
      setBusy(false);
    }
  }

  async function handleApplyPrompt(recId: string) {
    setBusy(true);
    notify("Aplicando prompt personalizado...");
    try {
      const res = await invoke<{ content: string; output_path: string }>("apply_prompt", {
        recordingId: recId,
        promptId: selectedPromptId,
        provider: llmProvider,
        participants: "Não informado",
      });
      setGeneratedDoc(res.content);
      notify(`Documento gerado em: ${res.output_path}`);
    } catch (e) {
      notify(`Erro ao aplicar prompt: ${e}`);
    } finally {
      setBusy(false);
    }
  }

  async function handleExport(recId: string, format: string) {
    try {
      const path = await invoke<string>("export_recording", {
        recordingId: recId,
        format,
      });
      notify(`Exportado (${format.toUpperCase()}): ${path}`);
    } catch (e) {
      notify(`Erro ao exportar: ${e}`);
    }
  }

  async function handleDelete(recId: string) {
    try {
      await invoke("delete_recording", { recordingId: recId });
      setSelectedId(null);
      setTranscriptionText("");
      await loadRecordings();
      notify("Gravação removida do histórico.");
    } catch (e) {
      notify(`Erro ao excluir: ${e}`);
    }
  }

  async function handleToggleMic() {
    try {
      if (!isRecording) {
        await invoke("start_record");
        setIsRecording(true);
        notify("Gravando pelo microfone...");
      } else {
        const wavPath = await invoke<string>("stop_record");
        setIsRecording(false);
        const rec = await invoke<Recording>("import_recording", {
          path: wavPath,
          source: "microphone",
        });
        await loadRecordings();
        setSelectedId(rec.id);
        setTab("recordings");
        notify("Gravação encerrada e importada.");
      }
    } catch (e) {
      setIsRecording(false);
      notify(`Erro no microfone: ${e}`);
    }
  }

  async function handleScanDevices() {
    setBusy(true);
    try {
      const list = await invoke<DeviceInfo[]>("scan_devices");
      setDevices(list);
      notify(`${list.length} dispositivo(s) encontrado(s).`);
    } catch (e) {
      notify(`Erro ao buscar dispositivos: ${e}`);
    } finally {
      setBusy(false);
    }
  }

  async function handleSelectDevice(d: DeviceInfo) {
    setSelectedDevice(d);
    setDeviceFiles([]);
    if (!d.supports_direct_transfer) return;
    setBusy(true);
    try {
      const files = await invoke<DeviceFile[]>("list_device_files", { deviceId: d.id });
      setDeviceFiles(files);
    } catch (e) {
      notify(`Erro ao listar arquivos: ${e}`);
    } finally {
      setBusy(false);
    }
  }

  async function handleTransferFile(file: DeviceFile) {
    if (!selectedDevice) return;
    setBusy(true);
    try {
      await invoke("transfer_device_file", {
        deviceId: selectedDevice.id,
        filePath: file.path,
      });
      await handleSelectDevice(selectedDevice);
      await loadRecordings();
      notify(`Transferido: ${file.name}`);
    } catch (e) {
      notify(`Erro na transferência: ${e}`);
    } finally {
      setBusy(false);
    }
  }

  async function handleSearch(text: string) {
    setQuery(text);
    if (tab === "search" && text.trim().length >= 2) {
      try {
        const hits = await invoke<SearchHit[]>("search_fts", { query: text });
        setSearchHits(hits);
      } catch {
        setSearchHits([]);
      }
    }
  }

  async function handleSaveKey() {
    if (!apiKeyInput.trim()) return;
    try {
      await invoke("save_api_key", { provider: apiProvider, apiKey: apiKeyInput.trim() });
      setApiKeyInput("");
      notify(`Chave salva no cofre seguro do sistema para ${apiProvider}.`);
    } catch (e) {
      notify(`Erro ao salvar chave: ${e}`);
    }
  }

  async function handleCreatePrompt() {
    if (!newPromptName.trim() || !newPromptBody.trim()) return;
    try {
      await invoke("create_prompt", {
        name: newPromptName.trim(),
        description: newPromptDesc.trim() || "Prompt personalizado",
        body: newPromptBody.trim(),
      });
      setNewPromptName("");
      setNewPromptDesc("");
      setNewPromptBody("");
      await loadPrompts();
      notify("Novo prompt salvo.");
    } catch (e) {
      notify(`Erro ao criar prompt: ${e}`);
    }
  }

  const filteredRecordings = recordings.filter((r) =>
    r.title.toLowerCase().includes(query.toLowerCase())
  );
  const activeRecording = recordings.find((r) => r.id === selectedId) || null;

  return (
    <div className="app-shell">
      <header className="command-bar">
        <div className="brand-pill">
          <AudioWaveform size={15} /> VOX
        </div>
        <input
          ref={inputRef}
          className="command-input"
          value={query}
          onChange={(e) => handleSearch(e.target.value)}
          placeholder={
            tab === "search"
              ? "Pesquisar palavras-chave dentro das transcrições..."
              : "Filtrar gravações ou digite um comando... (Ctrl+K)"
          }
        />
        <button className="btn primary" onClick={handleImportFile} disabled={busy}>
          <FolderInput size={14} /> Importar Áudio
        </button>
      </header>

      <nav className="nav-tabs">
        <button className={`tab-btn ${tab === "recordings" ? "active" : ""}`} onClick={() => setTab("recordings")}>
          <FileAudio size={14} /> Gravações
        </button>
        <button className={`tab-btn ${tab === "record" ? "active" : ""}`} onClick={() => setTab("record")}>
          <Mic size={14} /> Gravar
        </button>
        <button
          className={`tab-btn ${tab === "devices" ? "active" : ""}`}
          onClick={() => {
            setTab("devices");
            if (devices.length === 0) handleScanDevices();
          }}
        >
          <Bluetooth size={14} /> Gravadores
        </button>
        <button className={`tab-btn ${tab === "prompts" ? "active" : ""}`} onClick={() => setTab("prompts")}>
          <Sparkles size={14} /> Prompts
        </button>
        <button className={`tab-btn ${tab === "search" ? "active" : ""}`} onClick={() => setTab("search")}>
          <Search size={14} /> Busca FTS
        </button>
        <button className={`tab-btn ${tab === "settings" ? "active" : ""}`} onClick={() => setTab("settings")}>
          <Settings size={14} /> Configurações
        </button>
      </nav>

      {tab === "recordings" && (
        <main className="workspace">
          <section className="list-pane">
            {filteredRecordings.length === 0 ? (
              <div className="card" style={{ color: "var(--muted)", textAlign: "center" }}>
                Nenhuma gravação ainda. Clique em <strong>Importar Áudio</strong> (Ctrl+I) ou grave pelo microfone.
              </div>
            ) : (
              filteredRecordings.map((rec) => (
                <div
                  key={rec.id}
                  className={`row-item ${rec.id === selectedId ? "selected" : ""}`}
                  onClick={() => setSelectedId(rec.id)}
                >
                  <div style={{ minWidth: 0 }}>
                    <div className="row-title">{rec.title}</div>
                    <div className="row-sub">
                      {Math.round(rec.duration_secs)}s • {rec.format.toUpperCase()} • {rec.source}
                    </div>
                  </div>
                  <span className={`badge ${rec.status === "transcribed" ? "ok" : ""}`}>
                    {rec.status === "transcribed" ? "Transcrito" : "Importado"}
                  </span>
                </div>
              ))
            )}
          </section>

          <section className="detail-pane">
            {activeRecording ? (
              <>
                <h2 style={{ fontSize: 17, marginBottom: 4 }}>{activeRecording.title}</h2>
                <div style={{ color: "var(--muted)", fontSize: 12 }}>
                  Original preservado: {activeRecording.original_path}
                </div>

                <div className="action-row">
                  <button
                    className="btn primary"
                    disabled={busy}
                    onClick={() => handleTranscribe(activeRecording.id)}
                  >
                    <AudioWaveform size={14} /> Transcrever Local ({whisperModel})
                  </button>
                  <button className="btn" onClick={() => handleExport(activeRecording.id, "md")}>
                    <Download size={14} /> MD
                  </button>
                  <button className="btn" onClick={() => handleExport(activeRecording.id, "docx")}>
                    <FileText size={14} /> DOCX
                  </button>
                  <button className="btn" onClick={() => handleExport(activeRecording.id, "pdf")}>
                    <FileText size={14} /> PDF
                  </button>
                  <button className="btn" onClick={() => handleExport(activeRecording.id, "srt")}>
                    SRT
                  </button>
                  <button
                    className="btn"
                    onClick={() => {
                      navigator.clipboard.writeText(generatedDoc || transcriptionText);
                      notify("Texto copiado para a área de transferência.");
                    }}
                  >
                    <Copy size={14} /> Copiar
                  </button>
                  <button className="btn danger" onClick={() => handleDelete(activeRecording.id)}>
                    <Trash2 size={14} />
                  </button>
                </div>

                {transcriptionText && (
                  <div className="card">
                    <div style={{ display: "flex", gap: 8, alignItems: "center", marginBottom: 10 }}>
                      <select
                        style={{
                          flex: 1,
                          background: "var(--bg)",
                          color: "var(--text)",
                          border: "1px solid var(--border)",
                          borderRadius: 8,
                          padding: "6px 8px",
                        }}
                        value={selectedPromptId}
                        onChange={(e) => setSelectedPromptId(e.target.value)}
                      >
                        {prompts.map((p) => (
                          <option key={p.id} value={p.id}>
                            {p.name}
                          </option>
                        ))}
                      </select>
                      <select
                        style={{
                          background: "var(--bg)",
                          color: "var(--text)",
                          border: "1px solid var(--border)",
                          borderRadius: 8,
                          padding: "6px 8px",
                        }}
                        value={llmProvider}
                        onChange={(e) => setLlmProvider(e.target.value)}
                      >
                        <option value="gemini">Gemini API</option>
                        <option value="groq">Groq API</option>
                        <option value="openai">OpenAI API</option>
                      </select>
                      <button
                        className="btn primary"
                        disabled={busy}
                        onClick={() => handleApplyPrompt(activeRecording.id)}
                      >
                        <Sparkles size={14} /> Aplicar Prompt
                      </button>
                    </div>
                    <div className="pre-box">{generatedDoc || transcriptionText}</div>
                  </div>
                )}
              </>
            ) : (
              <div style={{ color: "var(--muted)", marginTop: 40, textAlign: "center" }}>
                Selecione uma gravação à esquerda para transcrever, aplicar prompts ou exportar.
              </div>
            )}
          </section>
        </main>
      )}

      {tab === "record" && (
        <main className="workspace single">
          <section className="detail-pane" style={{ maxWidth: 560, margin: "40px auto", textAlign: "center" }}>
            <div className="card">
              <Mic size={36} color={isRecording ? "#ef4444" : "#8b5cf6"} style={{ marginBottom: 12 }} />
              <h2 style={{ marginBottom: 8 }}>
                {isRecording ? "Gravando pelo microfone..." : "Gravação Direta"}
              </h2>
              <p style={{ color: "var(--muted)", marginBottom: 20 }}>
                Captura nativa em WAV (WASAPI). Ao encerrar, o áudio entra automaticamente na lista do VOX.
              </p>
              <button
                className={`btn ${isRecording ? "danger" : "primary"}`}
                onClick={handleToggleMic}
              >
                {isRecording ? <Square size={14} /> : <Mic size={14} />}
                {isRecording ? "Encerrar e Importar" : "Iniciar Gravação"}
              </button>
            </div>
          </section>
        </main>
      )}

      {tab === "devices" && (
        <main className="workspace">
          <section className="list-pane">
            <div style={{ marginBottom: 10 }}>
              <button className="btn" onClick={handleScanDevices} disabled={busy}>
                <RefreshCw size={14} /> Buscar Bluetooth / USB
              </button>
            </div>
            {devices.map((d) => (
              <div
                key={d.id}
                className={`row-item ${selectedDevice?.id === d.id ? "selected" : ""}`}
                onClick={() => handleSelectDevice(d)}
              >
                <div>
                  <div className="row-title">{d.name}</div>
                  <div className="row-sub">
                    {d.adapter_type.toUpperCase()} {d.battery_percent !== undefined ? `• ${d.battery_percent}%` : ""}
                  </div>
                </div>
                <span className={`badge ${d.supports_direct_transfer ? "ok" : ""}`}>
                  {d.supports_direct_transfer ? "Transferível" : "Somente BLE"}
                </span>
              </div>
            ))}
          </section>
          <section className="detail-pane">
            {selectedDevice ? (
              selectedDevice.supports_direct_transfer ? (
                <>
                  <h3 style={{ marginBottom: 12 }}>Arquivos em {selectedDevice.name}</h3>
                  {deviceFiles.map((f) => (
                    <div key={f.id} className="row-item">
                      <div>
                        <div className="row-title">{f.name}</div>
                        <div className="row-sub">{(f.size_bytes / 1024 / 1024).toFixed(2)} MB</div>
                      </div>
                      {f.already_imported ? (
                        <span className="badge ok">Já importado</span>
                      ) : (
                        <button className="btn primary" onClick={() => handleTransferFile(f)}>
                          Transferir
                        </button>
                      )}
                    </div>
                  ))}
                </>
              ) : (
                <div className="card">
                  <h3>{selectedDevice.name}</h3>
                  <p style={{ color: "var(--muted)", marginTop: 8 }}>{selectedDevice.limitation_note}</p>
                </div>
              )
            ) : (
              <div style={{ color: "var(--muted)", marginTop: 40, textAlign: "center" }}>
                Selecione um dispositivo USB ou Bluetooth à esquerda.
              </div>
            )}
          </section>
        </main>
      )}

      {tab === "prompts" && (
        <main className="workspace">
          <section className="list-pane">
            {prompts.map((p) => (
              <div key={p.id} className="row-item">
                <div>
                  <div className="row-title">{p.name}</div>
                  <div className="row-sub">{p.description}</div>
                </div>
                {p.is_default && <span className="badge accent">Padrão</span>}
              </div>
            ))}
          </section>
          <section className="detail-pane">
            <div className="card">
              <h3 style={{ marginBottom: 12 }}>Novo Prompt Personalizado</h3>
              <div className="field">
                <label>Nome</label>
                <input value={newPromptName} onChange={(e) => setNewPromptName(e.target.value)} placeholder="Ex.: Ata de Comitê" />
              </div>
              <div className="field">
                <label>Descrição</label>
                <input value={newPromptDesc} onChange={(e) => setNewPromptDesc(e.target.value)} placeholder="Resumo curto do objetivo" />
              </div>
              <div className="field">
                <label>Template (variáveis: {"{{transcription}}"}, {"{{filename}}"}, {"{{date}}"}, {"{{participants}}"})</label>
                <textarea rows={6} value={newPromptBody} onChange={(e) => setNewPromptBody(e.target.value)} />
              </div>
              <button className="btn primary" onClick={handleCreatePrompt}>
                Salvar Prompt
              </button>
            </div>
          </section>
        </main>
      )}

      {tab === "search" && (
        <main className="workspace single">
          <section className="detail-pane">
            {searchHits.length === 0 ? (
              <div style={{ color: "var(--muted)", textAlign: "center", marginTop: 40 }}>
                Digite na barra superior para pesquisar instantaneamente em todas as transcrições (SQLite FTS5).
              </div>
            ) : (
              searchHits.map((h) => (
                <div
                  key={h.recording_id}
                  className="card"
                  style={{ cursor: "pointer" }}
                  onClick={() => {
                    setSelectedId(h.recording_id);
                    setTab("recordings");
                  }}
                >
                  <div style={{ fontWeight: 600, marginBottom: 4 }}>{h.title}</div>
                  <div style={{ color: "var(--muted)", fontSize: 12.5 }}>{h.snippet}</div>
                </div>
              ))
            )}
          </section>
        </main>
      )}

      {tab === "settings" && (
        <main className="workspace single">
          <section className="detail-pane" style={{ maxWidth: 620, margin: "0 auto" }}>
            <div className="card">
              <h3 style={{ marginBottom: 12 }}>Transcrição Local (whisper.cpp)</h3>
              <div className="field">
                <label>Modelo Whisper</label>
                <select value={whisperModel} onChange={(e) => setWhisperModel(e.target.value)}>
                  <option value="tiny">Tiny (mais rápido)</option>
                  <option value="base">Base</option>
                  <option value="small">Small (equilíbrio recomendado para PT-BR)</option>
                  <option value="medium">Medium (maior precisão)</option>
                </select>
              </div>
              <div className="field">
                <label>Idioma padrão</label>
                <select value={whisperLang} onChange={(e) => setWhisperLang(e.target.value)}>
                  <option value="pt">Português (Brasil)</option>
                  <option value="en">Inglês</option>
                  <option value="es">Espanhol</option>
                  <option value="auto">Automático</option>
                </select>
              </div>
            </div>

            <div className="card">
              <h3 style={{ marginBottom: 12 }}>Provedores Online (Opcional — Cofre Seguro do SO)</h3>
              <div className="field">
                <label>Provedor</label>
                <select value={apiProvider} onChange={(e) => setApiProvider(e.target.value)}>
                  <option value="gemini">Google Gemini API</option>
                  <option value="groq">Groq API</option>
                  <option value="openai">OpenAI API</option>
                </select>
              </div>
              <div className="field">
                <label>API Key (armazenada no Windows Credential Manager / macOS Keychain)</label>
                <input
                  type="password"
                  value={apiKeyInput}
                  onChange={(e) => setApiKeyInput(e.target.value)}
                  placeholder="Cole sua chave aqui"
                />
              </div>
              <button className="btn primary" onClick={handleSaveKey}>
                Salvar Chave com Segurança
              </button>
            </div>
          </section>
        </main>
      )}

      <footer className="status-bar">
        <div>
          <span className="kbd">Ctrl+K</span> Buscar • <span className="kbd">Ctrl+I</span> Importar •{" "}
          <span className="kbd">Ctrl+1..6</span> Abas
        </div>
        <div>{busy ? "Processando..." : "VOX Desktop v0.2.0 • 100% Local"}</div>
      </footer>

      {toast && <div className="toast">{toast}</div>}
    </div>
  );
}
