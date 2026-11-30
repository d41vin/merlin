import { FilePlus2, FolderPlus } from "lucide-react"
import { useState } from "react"

import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"
import { Textarea } from "@/components/ui/textarea"
import type { DocsActiveSide } from "@/docs/model"
import type { DocsStore } from "@/docs/store"

export interface DocsCreateResult {
  kind: "file" | "folder"
  relativePath: string
  activeSide: DocsActiveSide
}

interface DocsCreateActionsProps {
  projectId: string
  store: DocsStore
  onCreated(result: DocsCreateResult): void
  disabled?: boolean
}

/**
 * Shared explicit Docs file/folder creation controls. The workbench panel and
 * the full browser use the same Phase 2 create commands and validation.
 */
export function DocsCreateActions({
  projectId,
  store,
  onCreated,
  disabled = false,
}: DocsCreateActionsProps) {
  const [createKind, setCreateKind] = useState<"file" | "folder" | null>(null)
  const [createPath, setCreatePath] = useState("")
  const [createContent, setCreateContent] = useState("")
  const [createError, setCreateError] = useState<string | null>(null)
  const [creating, setCreating] = useState(false)

  async function handleCreate() {
    const relativePath = createPath.trim()
    if (!relativePath) {
      setCreateError("Enter a file or folder path.")
      return
    }
    if (!createKind) return
    const kind = createKind
    setCreating(true)
    setCreateError(null)
    try {
      const result =
        kind === "file"
          ? await store.createDocument(projectId, relativePath, createContent)
          : await store.createFolder(projectId, relativePath)
      setCreateKind(null)
      setCreatePath("")
      setCreateContent("")
      onCreated({ kind, relativePath: result.relativePath, activeSide: result.activeSide })
    } catch {
      setCreateError(
        "The path could not be created. It may already exist, the Docs root may be unavailable, or a Project Store backup may be required before editing a repository.",
      )
    } finally {
      setCreating(false)
    }
  }

  return (
    <>
      <Dialog
        open={createKind === "file"}
        onOpenChange={(open) => {
          setCreateKind(open ? "file" : null)
          if (!open) {
            setCreatePath("")
            setCreateContent("")
            setCreateError(null)
          }
        }}
        trigger={
          <Button type="button" size="sm" variant="outline" disabled={disabled}>
            <FilePlus2 aria-hidden="true" size={14} />
            New file
          </Button>
        }
        title="New Markdown file"
        description="Create a file in the active Docs copy. Existing files are never overwritten."
        footer={
          <Button type="button" onClick={() => void handleCreate()} disabled={creating}>
            Create file
          </Button>
        }
      >
        <div>
          <Label htmlFor="new-doc-file-path">File path</Label>
          <Input
            id="new-doc-file-path"
            value={createPath}
            onChange={(event) => setCreatePath(event.target.value)}
            placeholder="notes/new-page.md"
            autoComplete="off"
          />
        </div>
        <div>
          <Label htmlFor="new-doc-file-content">Initial content (optional)</Label>
          <Textarea
            id="new-doc-file-content"
            rows={4}
            value={createContent}
            onChange={(event) => setCreateContent(event.target.value)}
          />
        </div>
        {createError ? (
          <p className="merlin-status" data-kind="error" role="alert">
            {createError}
          </p>
        ) : null}
      </Dialog>
      <Dialog
        open={createKind === "folder"}
        onOpenChange={(open) => {
          setCreateKind(open ? "folder" : null)
          if (!open) {
            setCreatePath("")
            setCreateError(null)
          }
        }}
        trigger={
          <Button type="button" size="sm" variant="outline" disabled={disabled}>
            <FolderPlus aria-hidden="true" size={14} />
            New folder
          </Button>
        }
        title="New folder"
        description="Create a folder in the active Docs copy. Existing paths are never overwritten."
        footer={
          <Button type="button" onClick={() => void handleCreate()} disabled={creating}>
            Create folder
          </Button>
        }
      >
        <div>
          <Label htmlFor="new-doc-folder-path">Folder path</Label>
          <Input
            id="new-doc-folder-path"
            value={createPath}
            onChange={(event) => setCreatePath(event.target.value)}
            placeholder="notes/archive"
            autoComplete="off"
          />
        </div>
        {createError ? (
          <p className="merlin-status" data-kind="error" role="alert">
            {createError}
          </p>
        ) : null}
      </Dialog>
    </>
  )
}
