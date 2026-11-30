import {
  buildDocsTree,
  collectFolderPaths,
  type DocsFileSummary,
  type DocsTreeNode,
} from "@/docs/model"

export interface FlatDocsRow {
  id: string
  level: number
  name: string
  expanded?: boolean
  node: DocsTreeNode
}

export function flattenDocsRows(
  nodes: DocsTreeNode[],
  expanded: ReadonlySet<string>,
): FlatDocsRow[] {
  const rows: FlatDocsRow[] = []
  const visit = (node: DocsTreeNode, level: number) => {
    if (node.kind === "folder") {
      const isExpanded = expanded.has(node.path)
      rows.push({
        id: `folder:${node.path}`,
        level,
        name: node.name,
        expanded: isExpanded,
        node,
      })
      if (isExpanded) {
        for (const child of node.children) visit(child, level + 1)
      }
      return
    }
    rows.push({ id: `file:${node.path}`, level, name: node.name, node })
  }
  for (const node of nodes) visit(node, 1)
  return rows
}

export function mergeExpandedFolders(
  current: ReadonlySet<string>,
  files: DocsFileSummary[],
  folders: string[],
): Set<string> {
  const merged = new Set(current)
  for (const path of collectFolderPaths(buildDocsTree(files, folders))) merged.add(path)
  return merged
}

export function docsRowIdForPath(relativePath: string): string {
  return `file:${relativePath}`
}
