import { Action, ActionPanel, Form, popToRoot, showToast, Toast } from "@raycast/api";
import { useEffect, useState } from "react";
import { voxFetch } from "./lib/client";

interface Recording {
  id: string;
  title: string;
}

export default function Command() {
  const [recordings, setRecordings] = useState<Recording[]>([]);

  useEffect(() => {
    voxFetch<Recording[]>("/recordings").then(setRecordings).catch(() => {});
  }, []);

  async function handleSubmit(values: { recordingId: string; model: string; language: string }) {
    if (!values.recordingId) return;
    const toast = await showToast({ style: Toast.Style.Animated, title: "Transcrevendo localmente..." });
    try {
      await voxFetch("/transcribe", {
        method: "POST",
        body: JSON.stringify({
          recording_id: values.recordingId,
          model: values.model,
          language: values.language,
        }),
      });
      toast.style = Toast.Style.Success;
      toast.title = "Transcrição concluída";
      await popToRoot();
    } catch (e) {
      toast.style = Toast.Style.Failure;
      toast.title = "Erro na transcrição";
      toast.message = String(e);
    }
  }

  return (
    <Form
      actions={
        <ActionPanel>
          <Action.SubmitForm title="Iniciar Transcrição Local" onSubmit={handleSubmit} />
        </ActionPanel>
      }
    >
      <Form.Dropdown id="recordingId" title="Gravação">
        {recordings.map((r) => (
          <Form.Dropdown.Item key={r.id} value={r.id} title={r.title} />
        ))}
      </Form.Dropdown>
      <Form.Dropdown id="model" title="Modelo Whisper" defaultValue="small">
        <Form.Dropdown.Item value="tiny" title="Tiny (Mais rápido)" />
        <Form.Dropdown.Item value="base" title="Base" />
        <Form.Dropdown.Item value="small" title="Small (Equilibrado - Recomendado)" />
        <Form.Dropdown.Item value="medium" title="Medium (Maior precisão)" />
      </Form.Dropdown>
      <Form.Dropdown id="language" title="Idioma" defaultValue="pt">
        <Form.Dropdown.Item value="pt" title="Português (Brasil)" />
        <Form.Dropdown.Item value="en" title="Inglês" />
        <Form.Dropdown.Item value="es" title="Espanhol" />
        <Form.Dropdown.Item value="auto" title="Detecção automática" />
      </Form.Dropdown>
    </Form>
  );
}
