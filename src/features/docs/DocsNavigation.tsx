import { ChevronDown, ChevronRight, FileQuestion, FileText } from "lucide-react"
import { useEffect, useMemo, useRef, useState, type KeyboardEvent } from "react"

import {
  buildDocsTree,
  folderAncestors,
  recentDocuments,
  type DocsFileSummary,
  type DocsManifest,
} from "@/docs/model"
import {
  docsRowIdForPath,
  flattenDocsRows,
  mergeExpandedFolders,
} from "@/docs/navigation"

export interface DocsFocusRequest {
  path: string | null
  nonce: number
}

function parentFolderPath(path: string): string | null {
  const segments = path.split("/").filter(Boolean)
  if (segments.length < 2) return null
  return segments.slice(0, -1).join("/")
}

export interface DocsFocusRequest {
  path: string | null
  nonce: number
}

interface DocsNavigationProps {
  manifest: DocsManifest | null
  selectedPath?: string | null
  onOpenFile(file: DocsFileSummary): void
  focusRequest?: DocsFocusRequest | null
}

/**
 * Shared Phase 2 Docs tree, folder, and recent-document navigation. Both the
 * full Docs browser and the workbench Docs panel render this component so the
 * tree protocol is not duplicated.
 */
export function DocsNavigation({
  manifest,
  selectedPath = null,
  onOpenFile,
  focusRequest = null,
}: DocsNavigationProps) {
  const [expanded, setExpanded] = useState<Set<string>>(new Set())
  const [activeRowId, setActiveRowId] = useState<string | null>(null)
  const rowRefs = useRef(new Map<string, HTMLElement>())
  const handledFocusNonce = useRef<number>(-1)

  const tree = useMemo(
    () => buildDocsTree(manifest?.files ?? [], manifest?.folders ?? []),
    [manifest],
  )
  const rows = useMemo(() => flattenDocsRows(tree, expanded), [tree, expanded])
  const recent = useMemo(() => recentDocuments(manifest?.files ?? []), [manifest])

  useEffect(() => {
    setExpanded((current) =>
      mergeExpandedFolders(current, manifest?.files ?? [], manifest?.folders ?? []),
    )
  }, [manifest])

  useEffect(() => {
    if (rows.length === 0) {
      setActiveRowId(null)
      return
    }
    if (!activeRowId || !rows.some((row) => row.id === activeRowId)) {
      setActiveRowId(rows[0].id)
    }
  }, [rows, activeRowId])

  useEffect(() => {
    if (!focusRequest || focusRequest.nonce === handledFocusNonce.current) return
    const requestedPath = focusRequest.path
    const target = requestedPath
      ? rows.find((row) => row.id === docsRowIdForPath(requestedPath))
      : null
    if (requestedPath && !target) {
      const ancestors = folderAncestors(requestedPath)
      if (ancestors.some((path) => !expanded.has(path))) {
        setExpanded((current) => {
          const next = new Set(current)
          for (const path of ancestors) next.add(path)
          return next
        })
        return
      }
    }
    if (rows.length === 0) return
    handledFocusNonce.current = focusRequest.nonce
    const focusTarget = target ?? rows[0]
    setActiveRowId(focusTarget.id)
    window.requestAnimationFrame(() => rowRefs.current.get(focusTarget.id)?.focus())
  }, [focusRequest, rows, expanded])

  function focusRow(rowId: string) {
    setActiveRowId(rowId)
    rowRefs.current.get(rowId)?.focus()
  }

  function setFolderExpanded(path: string, nextExpanded: boolean) {
    setExpanded((current) => {
      const next = new Set(current)
      if (nextExpanded) next.add(path)
      else next.delete(path)
      return next
    })
  }

  function openRecent(file: DocsFileSummary) {
    setExpanded((current) => {
      const next = new Set(current)
      for (const path of folderAncestors(file.relativePath)) next.add(path)
      return next
    })
    setActiveRowId(docsRowIdForPath(file.relativePath))
    onOpenFile(file)
  }

  function handleTreeKeyDown(event: KeyboardEvent<HTMLUListElement>) {
    if (!activeRowId) return
    const index = rows.findIndex((row) => row.id === activeRowId)
    if (index < 0) return
    const row = rows[index]

    if (event.key === "ArrowDown") {
      event.preventDefault()
      focusRow(rows[Math.min(index + 1, rows.length - 1)].id)
      return
    }
    if (event.key === "ArrowUp") {
      event.preventDefault()
      focusRow(rows[Math.max(index - 1, 0)].id)
      return
    }
    if (event.key === "Home") {
      event.preventDefault()
      focusRow(rows[0].id)
      return
    }
    if (event.key === "End") {
      event.preventDefault()
      focusRow(rows[rows.length - 1].id)
      return
    }
    if (event.key === "ArrowRight") {
      if (row.node.kind !== "folder") return
      event.preventDefault()
      if (!row.expanded) {
        setFolderExpanded(row.node.path, true)
      } else if (row.node.children.length > 0) {
        focusRow(
          row.node.children[0].kind === "folder"
            ? `folder:${row.node.children[0].path}`
            : `file:${row.node.children[0].path}`,
        )
      }
      return
    }
    if (event.key === "ArrowLeft") {
      event.preventDefault()
      if (row.node.kind === "folder" && row.expanded) {
        setFolderExpanded(row.node.path, false)
        return
      }
      const parent = parentFolderPath(row.node.path)
      if (parent) focusRow(`folder:${parent}`)
      return
    }
    if (event.key === "Enter" || event.key === " ") {
      event.preventDefault()
      if (row.node.kind === "folder") {
        setFolderExpanded(row.node.path, !row.expanded)
      } else {
        onOpenFile(row.node.file)
      }
    }
  }

  if (rows.length === 0 && recent.length === 0) return null

  return (
    <div className="merlin-docs-navigation">
      {recent.length > 0 ? (
        <div className="merlin-docs-recent">
          <h4 className="merlin-label" id="docs-recent-title">
            Recent documents
          </h4>
          <ul className="merlin-docs-recent-list" aria-labelledby="docs-recent-title">
            {recent.map((file) => (
              <li key={file.relativePath}>
                <button
                  type="button"
                  className="merlin-docs-recent-button"
                  onClick={() => openRecent(file)}
                >
                  {file.relativePath}
                </button>
              </li>
            ))}
          </ul>
        </div>
      ) : null}

      {rows.length > 0 ? (
        <ul
          className="merlin-docs-tree"
          role="tree"
          aria-label="Docs files"
          onKeyDown={handleTreeKeyDown}
        >
          {rows.map((row) => {
            const selected = row.node.kind === "file" && row.node.path === selectedPath
            return (
              <li
                key={row.id}
                role="treeitem"
                aria-level={row.level}
                aria-expanded={row.node.kind === "folder" ? row.expanded : undefined}
                aria-selected={row.node.kind === "file" ? selected : undefined}
                tabIndex={activeRowId === row.id ? 0 : -1}
                className="merlin-docs-tree-row"
                style={{ paddingInlineStart: `${(row.level - 1) * 14 + 6}px` }}
                ref={(element) => {
                  if (element) rowRefs.current.set(row.id, element)
                  else rowRefs.current.delete(row.id)
                }}
                onFocus={() => setActiveRowId(row.id)}
                onClick={() => {
                  if (row.node.kind === "folder") {
                    setFolderExpanded(row.node.path, !row.expanded)
                  } else {
                    onOpenFile(row.node.file)
                  }
                }}
              >
                {row.node.kind === "folder" ? (
                  row.expanded ? (
                    <ChevronDown aria-hidden="true" size={14} />
                  ) : (
                    <ChevronRight aria-hidden="true" size={14} />
                  )
                ) : row.node.file.kind === "file" ? (
                  <FileQuestion aria-hidden="true" size={14} />
                ) : (
                  <FileText aria-hidden="true" size={14} />
                )}
                <span className="merlin-docs-tree-name">{row.name}</span>
                {row.node.kind === "file" &&
                (row.node.file.status !== "present" || row.node.file.kind === "file") ? (
                  <span className="merlin-docs-tree-meta">
                    {row.node.file.status === "present"
                      ? "not Markdown"
                      : row.node.file.status === "unsupported_link"
                        ? "link"
                        : row.node.file.status === "too_large"
                          ? "too large"
                          : row.node.file.status === "invalid_encoding"
                            ? "encoding"
                            : row.node.file.status}
                  </span>
                ) : null}
              </li>
            )
          })}
        </ul>
      ) : null}
    </div>
  )
}
