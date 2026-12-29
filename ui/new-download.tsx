import { NewDownloadForm, createDownloadDraft } from "./new-download-form";
import { backend, refresh, snapshot } from "./state";

export const draft = createDownloadDraft();

export function NewDownload() {
  return <NewDownloadForm api={backend} draft={draft} settings={snapshot()?.settings} onEnqueued={refresh} />;
}
