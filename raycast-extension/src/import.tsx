import { Action, ActionPanel, Form, popToRoot, showToast, Toast } from "@raycast/api";
import { voxFetch } from "./lib/client";

export default function Command() {
  async function handleSubmit(values: { files: string[] }) {
    if (!values.files?.length) return;
    const toast = await showToast({ style: Toast.Style.Animated, title: "Importando áudio..." });
    try {
      for (const file of values.files) {
        await voxFetch("/recordings/import", {
          method: "POST",
          body: JSON.stringify({ path: file, source: "file" }),
        });
      }
      toast.style = Toast.Style.Success;
      toast.title = "Áudio importado com sucesso";
      await popToRoot();
    } catch (e) {
      toast.style = Toast.Style.Failure;
      toast.title = "Erro na importação";
      toast.message = String(e);
    }
  }

  return (
    <Form
      actions={
        <ActionPanel>
          <Action.SubmitForm title="Importar para VOX" onSubmit={handleSubmit} />
        </ActionPanel>
      }
    >
      <Form.FilePicker id="files" title="Arquivos de Áudio" allowMultipleSelection />
    </Form>
  );
}
