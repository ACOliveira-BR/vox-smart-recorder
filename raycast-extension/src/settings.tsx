import { Action, ActionPanel, Form, showToast, Toast } from "@raycast/api";
import { voxFetch } from "./lib/client";

export default function Command() {
  async function handleSubmit(values: { provider: string; apiKey: string }) {
    if (!values.apiKey.trim()) return;
    try {
      await voxFetch("/settings/key", {
        method: "POST",
        body: JSON.stringify({ provider: values.provider, api_key: values.apiKey.trim() }),
      });
      await showToast({
        style: Toast.Style.Success,
        title: "Chave salva com segurança",
        message: `Armazenada no cofre nativo do sistema para ${values.provider}.`,
      });
    } catch (e) {
      await showToast({ style: Toast.Style.Failure, title: "Erro ao salvar chave", message: String(e) });
    }
  }

  return (
    <Form
      actions={
        <ActionPanel>
          <Action.SubmitForm title="Salvar no Cofre do Sistema" onSubmit={handleSubmit} />
        </ActionPanel>
      }
    >
      <Form.Dropdown id="provider" title="Provedor Online (Opcional)">
        <Form.Dropdown.Item value="gemini" title="Google Gemini API" />
        <Form.Dropdown.Item value="groq" title="Groq API" />
        <Form.Dropdown.Item value="openai" title="OpenAI API" />
      </Form.Dropdown>
      <Form.PasswordField id="apiKey" title="API Key" placeholder="Cole sua chave aqui" />
      <Form.Description text="As chaves são gravadas no Windows Credential Manager / macOS Keychain e nunca são salvas em texto plano." />
    </Form>
  );
}
