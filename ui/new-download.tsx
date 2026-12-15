import { NewDownloadForm, createDownloadDraft } from "./new-download-form";
import { backend, refresh } from "./state";

export const draft = createDownloadDraft();

export function NewDownload() {
  return <NewDownloadForm api={backend} draft={draft} onEnqueued={refresh} />;
}
