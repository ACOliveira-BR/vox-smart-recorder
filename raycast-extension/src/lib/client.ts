import { getPreferenceValues } from "@raycast/api";
import { spawn } from "child_process";
import fs from "fs";
import os from "os";
import path from "path";

const BASE_URL = "http://127.0.0.1:48215";

interface Preferences {
  voxCorePath?: string;
  voxHome?: string;
}

function getVoxHome(): string {
  const prefs = getPreferenceValues<Preferences>();
  return prefs.voxHome || path.join(os.homedir(), "Documents", "VOX");
}

function getSessionToken(): string {
  const tokenFile = path.join(getVoxHome(), "session.token");
  return fs.existsSync(tokenFile) ? fs.readFileSync(tokenFile, "utf-8").trim() : "";
}

export async function ensureCoreRunning(): Promise<void> {
  try {
    const res = await fetch(`${BASE_URL}/health`);
    if (res.ok) return;
  } catch {
    // Serviço inativo — inicia sob demanda sem janela de terminal
  }

  const prefs = getPreferenceValues<Preferences>();
  const bin = prefs.voxCorePath || (process.platform === "win32" ? "vox-core.exe" : "vox-core");

  const child = spawn(bin, [], {
    detached: true,
    stdio: "ignore",
    windowsHide: true,
  });
  child.unref();

  for (let i = 0; i < 15; i++) {
    await new Promise((r) => setTimeout(r, 250));
    try {
      const res = await fetch(`${BASE_URL}/health`);
      if (res.ok) return;
    } catch {
      // aguardando inicialização
    }
  }
  throw new Error("Não foi possível iniciar o serviço local VOX Core.");
}

export async function voxFetch<T>(endpoint: string, options: RequestInit = {}): Promise<T> {
  await ensureCoreRunning();
  const token = getSessionToken();

  const res = await fetch(`${BASE_URL}${endpoint}`, {
    ...options,
    headers: {
      "Content-Type": "application/json",
      Authorization: `Bearer ${token}`,
      ...(options.headers || {}),
    },
  });

  if (!res.ok) {
    const errText = await res.text();
    throw new Error(errText || `Erro HTTP ${res.status}`);
  }
  return (await res.json()) as T;
}
