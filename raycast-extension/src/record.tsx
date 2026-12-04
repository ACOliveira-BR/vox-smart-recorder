import { Action, ActionPanel, Detail, Icon, showToast, Toast } from "@raycast/api";
import { useState } from "react";
import { voxFetch } from "./lib/client";

export default function Command() {
  const [recording, setRecording] = useState(false);
  const [lastPath, setLastPath] = useState<string>("");

  async function handleStart() {
    try {
      const res = await voxFetch<{ path: string }>("/record/start", { method: "POST" });
      setRecording(true);
      setLastPath(res.path);
      await showToast({ style: Toast.Style.Success, title: "Gravação iniciada" });
    } catch (e) {
      await showToast({ style: Toast.Style.Failure, title: "Erro ao gravar", message: String(e) });
    }
  }

  async function handleStop() {
    try {
      const res = await voxFetch<{ path: string }>("/record/stop", { method: "POST" });
      setRecording(false);
      await voxFetch("/recordings/import", {
        method: "POST",
        body: JSON.stringify({ path: res.path, source: "microphone" }),
      });
      await showToast({ style: Toast.Style.Success, title: "Gravação salva e importada" });
    } catch (e) {
      await showToast({ style: Toast.Style.Failure, title: "Erro ao encerrar", message: String(e) });
    }
  }

  const md = recording
    ? "## Gravando pelo microfone...\n\nPressione **Enter** para encerrar e importar automaticamente para o VOX."
    : `## VOX — Gravação Direta\n\nPressione **Enter** para iniciar a captura pelo microfone padrão.\n\n${lastPath ? `Último arquivo: \`${lastPath}\`` : ""}`;

  return (
    <Detail
      markdown={md}
      actions={
        <ActionPanel>
          {!recording ? (
            <Action title="Iniciar Gravação" icon={Icon.Microphone} onAction={handleStart} />
          ) : (
            <Action title="Encerrar Gravação" icon={Icon.Stop} onAction={handleStop} />
          )}
        </ActionPanel>
      }
    />
  );
}
