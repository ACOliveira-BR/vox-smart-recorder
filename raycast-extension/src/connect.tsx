import { Action, ActionPanel, Icon, List, showToast, Toast, useNavigation } from "@raycast/api";
import { useEffect, useState } from "react";
import { voxFetch } from "./lib/client";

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

function DeviceFilesView({ device }: { device: DeviceInfo }) {
  const [files, setFiles] = useState<DeviceFile[]>([]);
  const [loading, setLoading] = useState(true);

  async function loadFiles() {
    try {
      setLoading(true);
      const data = await voxFetch<DeviceFile[]>(`/devices/files?device_id=${encodeURIComponent(device.id)}`);
      setFiles(data);
    } catch (e) {
      await showToast({ style: Toast.Style.Failure, title: "Erro ao listar gravações", message: String(e) });
    } finally {
      setLoading(false);
    }
  }

  useEffect(() => {
    loadFiles();
  }, []);

  async function handleTransfer(file: DeviceFile) {
    const toast = await showToast({ style: Toast.Style.Animated, title: `Transferindo ${file.name}...` });
    try {
      await voxFetch("/devices/transfer", {
        method: "POST",
        body: JSON.stringify({ device_id: device.id, file_path: file.path }),
      });
      toast.style = Toast.Style.Success;
      toast.title = "Gravação importada";
      await loadFiles();
    } catch (e) {
      toast.style = Toast.Style.Failure;
      toast.title = "Falha na transferência";
      toast.message = String(e);
    }
  }

  return (
    <List isLoading={loading} navigationTitle={device.name} searchBarPlaceholder="Filtrar arquivos do gravador...">
      {files.map((f) => (
        <List.Item
          key={f.id}
          title={f.name}
          subtitle={`${(f.size_bytes / 1024 / 1024).toFixed(2)} MB`}
          accessories={[f.already_imported ? { tag: "Já importado" } : { tag: "Novo" }]}
          actions={
            <ActionPanel>
              {!f.already_imported && (
                <Action title="Transferir para VOX" icon={Icon.Download} onAction={() => handleTransfer(f)} />
              )}
            </ActionPanel>
          }
        />
      ))}
    </List>
  );
}

export default function Command() {
  const [devices, setDevices] = useState<DeviceInfo[]>([]);
  const [loading, setLoading] = useState(true);
  const { push } = useNavigation();

  async function scan() {
    try {
      setLoading(true);
      const data = await voxFetch<DeviceInfo[]>("/devices/scan");
      setDevices(data);
    } catch (e) {
      await showToast({ style: Toast.Style.Failure, title: "Erro ao buscar dispositivos", message: String(e) });
    } finally {
      setLoading(false);
    }
  }

  useEffect(() => {
    scan();
  }, []);

  return (
    <List isLoading={loading} searchBarPlaceholder="Buscar gravadores Bluetooth ou USB...">
      {devices.map((d) => (
        <List.Item
          key={d.id}
          title={d.name}
          subtitle={d.limitation_note || (d.connected ? "Conectado" : "Disponível")}
          accessories={[
            ...(d.battery_percent !== undefined ? [{ text: `${d.battery_percent}%` }] : []),
            { tag: d.adapter_type.toUpperCase() },
          ]}
          actions={
            <ActionPanel>
              {d.supports_direct_transfer ? (
                <Action
                  title="Ver Gravações no Dispositivo"
                  icon={Icon.Folder}
                  onAction={() => push(<DeviceFilesView device={d} />)}
                />
              ) : (
                <Action
                  title="Ver Aviso de Compatibilidade"
                  icon={Icon.Info}
                  onAction={() =>
                    showToast({
                      style: Toast.Style.Animated,
                      title: "Limitação de Protocolo BLE",
                      message: d.limitation_note || "Use cabo USB ou Pasta Sincronizada.",
                    })
                  }
                />
              )}
              <Action title="Atualizar Busca" icon={Icon.ArrowClockwise} onAction={scan} />
            </ActionPanel>
          }
        />
      ))}
    </List>
  );
}
