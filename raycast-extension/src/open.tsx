import { Action, ActionPanel, Icon, List, showToast, Toast } from "@raycast/api";
import { useEffect, useState } from "react";
import { voxFetch } from "./lib/client";

interface Recording {
  id: string;
  title: string;
  source: string;
  duration_secs: number;
  status: string;
  created_at: string;
  original_path: string;
}

export default function Command() {
  const [items, setItems] = useState<Recording[]>([]);
  const [loading, setLoading] = useState(true);

  async function load() {
    try {
      setLoading(true);
      const data = await voxFetch<Recording[]>("/recordings");
      setItems(data);
    } catch (e) {
      await showToast({ style: Toast.Style.Failure, title: "Erro ao conectar ao VOX Core", message: String(e) });
    } finally {
      setLoading(false);
    }
  }

  useEffect(() => {
    load();
  }, []);

  async function handleTranscribe(id: string) {
    const toast = await showToast({ style: Toast.Style.Animated, title: "Transcrevendo localmente (whisper.cpp)..." });
    try {
      await voxFetch("/transcribe", {
        method: "POST",
        body: JSON.stringify({ recording_id: id, model: "small", language: "pt" }),
      });
      toast.style = Toast.Style.Success;
      toast.title = "Transcrição concluída";
      await load();
    } catch (e) {
      toast.style = Toast.Style.Failure;
      toast.title = "Falha na transcrição";
      toast.message = String(e);
    }
  }

  async function handleExport(id: string, format: string) {
    try {
      const res = await voxFetch<{ exported_path: string }>("/export", {
        method: "POST",
        body: JSON.stringify({ recording_id: id, format }),
      });
      await showToast({ style: Toast.Style.Success, title: `Exportado (${format.toUpperCase()})`, message: res.exported_path });
    } catch (e) {
      await showToast({ style: Toast.Style.Failure, title: "Erro ao exportar", message: String(e) });
    }
  }

  return (
    <List isLoading={loading} searchBarPlaceholder="Filtrar gravações...">
      {items.map((rec) => (
        <List.Item
          key={rec.id}
          title={rec.title}
          subtitle={`${Math.round(rec.duration_secs)}s • ${rec.source}`}
          accessories={[{ text: rec.status }, { date: new Date(rec.created_at) }]}
          actions={
            <ActionPanel>
              <Action title="Transcrever (Local)" icon={Icon.Waveform} onAction={() => handleTranscribe(rec.id)} />
              <Action title="Exportar Markdown" icon={Icon.Document} onAction={() => handleExport(rec.id, "md")} />
              <Action title="Exportar DOCX" icon={Icon.Document} onAction={() => handleExport(rec.id, "docx")} />
              <Action title="Exportar PDF" icon={Icon.Document} onAction={() => handleExport(rec.id, "pdf")} />
              <Action.ShowInFinder path={rec.original_path} />
            </ActionPanel>
          }
        />
      ))}
    </List>
  );
}
