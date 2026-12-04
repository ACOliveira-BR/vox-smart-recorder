import { Action, ActionPanel, List, showToast, Toast } from "@raycast/api";
import { useEffect, useState } from "react";
import { voxFetch } from "./lib/client";

interface PromptTemplate {
  id: string;
  name: string;
  description: string;
  body: string;
  is_default: boolean;
}

export default function Command() {
  const [prompts, setPrompts] = useState<PromptTemplate[]>([]);
  const [loading, setLoading] = useState(true);

  useEffect(() => {
    voxFetch<PromptTemplate[]>("/prompts")
      .then(setPrompts)
      .catch((e) => showToast({ style: Toast.Style.Failure, title: "Erro ao carregar prompts", message: String(e) }))
      .finally(() => setLoading(false));
  }, []);

  return (
    <List isLoading={loading} searchBarPlaceholder="Pesquisar prompts...">
      {prompts.map((p) => (
        <List.Item
          key={p.id}
          title={p.name}
          subtitle={p.description}
          accessories={p.is_default ? [{ tag: "Padrão" }] : []}
          actions={
            <ActionPanel>
              <Action.CopyToClipboard title="Copiar Template" content={p.body} />
            </ActionPanel>
          }
        />
      ))}
    </List>
  );
}
