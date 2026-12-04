import { Action, ActionPanel, List, showToast, Toast } from "@raycast/api";
import { useState } from "react";
import { voxFetch } from "./lib/client";

interface SearchHit {
  recording_id: string;
  title: string;
  snippet: string;
}

export default function Command() {
  const [hits, setHits] = useState<SearchHit[]>([]);
  const [loading, setLoading] = useState(false);

  async function onSearch(text: string) {
    if (text.trim().length < 2) {
      setHits([]);
      return;
    }
    try {
      setLoading(true);
      const data = await voxFetch<SearchHit[]>(`/search?q=${encodeURIComponent(text)}`);
      setHits(data);
    } catch (e) {
      await showToast({ style: Toast.Style.Failure, title: "Erro na busca", message: String(e) });
    } finally {
      setLoading(false);
    }
  }

  return (
    <List isLoading={loading} onSearchTextChange={onSearch} throttle searchBarPlaceholder="Pesquisar em transcrições...">
      {hits.map((h) => (
        <List.Item
          key={h.recording_id}
          title={h.title}
          subtitle={h.snippet}
          actions={
            <ActionPanel>
              <Action.CopyToClipboard title="Copiar Trecho" content={h.snippet} />
            </ActionPanel>
          }
        />
      ))}
    </List>
  );
}
