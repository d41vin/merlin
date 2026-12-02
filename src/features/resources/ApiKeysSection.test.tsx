import { render, screen, waitFor } from "@testing-library/react"
import userEvent from "@testing-library/user-event"
import { describe, expect, it, vi } from "vitest"

import { ApiKeysSection, type ApiKeyActions } from "@/features/resources/ApiKeysSection"
import type { ApiKeySummary, ResourceAccountSummary } from "@/resources/model"

function account(overrides: Partial<ResourceAccountSummary> = {}): ResourceAccountSummary {
  return {
    id: "account-primary",
    resourceId: "resource-copilot",
    label: "Primary account",
    email: null,
    notes: "",
    status: "active",
    createdAt: "2026-12-01T00:00:00Z",
    updatedAt: "2026-12-01T00:00:00Z",
    ...overrides,
  }
}

function apiKey(overrides: Partial<ApiKeySummary> = {}): ApiKeySummary {
  return {
    id: "key-primary",
    resourceId: "resource-copilot",
    accountId: "account-primary",
    label: "Primary key",
    maskedIdentifier: "sk-...abcd",
    lastUsedAt: null,
    archivedAt: null,
    createdAt: "2026-12-01T00:00:00Z",
    updatedAt: "2026-12-01T00:00:00Z",
    ...overrides,
  }
}

function actions(overrides: Partial<ApiKeyActions> = {}) {
  return {
    onCreate: vi.fn(async () => undefined),
    onUpdateLabel: vi.fn(async () => undefined),
    onArchive: vi.fn(async () => undefined),
    onReveal: vi.fn(async (_accountId: string, keyId: string) => ({
      key: apiKey({ id: keyId }),
      secret: `revealed-${keyId}`,
    })),
    onHide: vi.fn(async (_accountId: string, keyId: string) => apiKey({ id: keyId })),
    onCopy: vi.fn(async () => undefined),
    ...overrides,
  }
}

describe("api keys section", () => {
  it("shows multiple keys masked by default with accessible names", () => {
    const keyActions = actions()
    render(
      <ApiKeysSection
        account={account()}
        keys={[
          apiKey(),
          apiKey({ id: "key-secondary", label: "Backup key", maskedIdentifier: null }),
        ]}
        editable
        busy={false}
        actions={keyActions}
      />,
    )

    const list = screen.getByRole("list", { name: "API keys for Primary account" })
    expect(list).toBeInTheDocument()
    expect(screen.getByText("sk-...abcd")).toBeInTheDocument()
    expect(screen.getByText("••••••••")).toBeInTheDocument()
    expect(screen.queryByText("revealed-key-primary")).toBeNull()
    expect(screen.getByRole("button", { name: "Reveal API key Primary key" })).toBeInTheDocument()
    expect(screen.getByRole("button", { name: "Copy API key Backup key" })).toBeInTheDocument()
    expect(screen.getByRole("button", { name: "Add API key" })).toBeInTheDocument()
    expect(screen.getAllByText(/Last used: Unknown \(no reliable use signal\)/)).toHaveLength(2)
  })

  it("reveals only on explicit keyboard action and clears the value on hide", async () => {
    const user = userEvent.setup()
    const keyActions = actions()
    render(
      <ApiKeysSection
        account={account()}
        keys={[apiKey()]}
        editable
        busy={false}
        actions={keyActions}
      />,
    )

    const reveal = screen.getByRole("button", { name: "Reveal API key Primary key" })
    reveal.focus()
    await user.keyboard("{Enter}")
    expect(await screen.findByText("revealed-key-primary")).toBeInTheDocument()
    expect(keyActions.onReveal).toHaveBeenCalledWith("account-primary", "key-primary")
    expect(screen.getByText(/stays visible only until you hide it/)).toBeInTheDocument()

    const hide = screen.getByRole("button", { name: "Hide API key Primary key" })
    hide.focus()
    await user.keyboard("{Enter}")
    await waitFor(() => expect(screen.queryByText("revealed-key-primary")).toBeNull())
    expect(screen.getByText("sk-...abcd")).toBeInTheDocument()
    expect(keyActions.onHide).toHaveBeenCalledWith("account-primary", "key-primary")
  })

  it("copies without rendering the secret and announces a content-free confirmation", async () => {
    const user = userEvent.setup()
    const keyActions = actions()
    render(
      <ApiKeysSection
        account={account()}
        keys={[apiKey()]}
        editable
        busy={false}
        actions={keyActions}
      />,
    )

    await user.click(screen.getByRole("button", { name: "Copy API key Primary key" }))
    expect(keyActions.onCopy).toHaveBeenCalledWith("account-primary", "key-primary")
    expect(screen.getByRole("status")).toHaveTextContent(
      "API key Primary key copied to the clipboard.",
    )
    expect(screen.queryByText("revealed-key-primary")).toBeNull()
  })

  it("requires archive confirmation and explains what is retained", async () => {
    const user = userEvent.setup()
    const keyActions = actions()
    render(
      <ApiKeysSection
        account={account()}
        keys={[apiKey()]}
        editable
        busy={false}
        actions={keyActions}
      />,
    )

    await user.click(screen.getByRole("button", { name: "Archive API key Primary key" }))
    expect(screen.getByText("Archive API key Primary key")).toBeInTheDocument()
    expect(keyActions.onArchive).not.toHaveBeenCalled()

    await user.click(screen.getByRole("button", { name: "Archive key" }))
    await waitFor(() =>
      expect(keyActions.onArchive).toHaveBeenCalledWith("account-primary", "key-primary"),
    )
    expect(screen.getByRole("status")).toHaveTextContent(
      "API key archived. Metadata remains and the Credential Manager secret was not deleted.",
    )
  })

  it("hides actions for archived keys and archived accounts without erasing metadata", () => {
    const keyActions = actions()
    const { rerender } = render(
      <ApiKeysSection
        account={account()}
        keys={[apiKey({ archivedAt: "2026-12-02T00:00:00Z" })]}
        editable
        busy={false}
        actions={keyActions}
      />,
    )
    expect(screen.getByText("Archived")).toBeInTheDocument()
    expect(screen.queryByRole("button", { name: "Reveal API key Primary key" })).toBeNull()
    expect(screen.queryByRole("button", { name: "Copy API key Primary key" })).toBeNull()
    expect(screen.queryByRole("button", { name: "Archive API key Primary key" })).toBeNull()

    rerender(
      <ApiKeysSection
        account={account({ status: "archived" })}
        keys={[apiKey()]}
        editable
        busy={false}
        actions={keyActions}
      />,
    )
    expect(
      screen.getByText(/This account is archived\. Key actions are hidden/),
    ).toBeInTheDocument()
    expect(screen.queryByRole("button", { name: "Add API key" })).toBeNull()
    expect(screen.queryByRole("button", { name: "Reveal API key Primary key" })).toBeNull()
    expect(screen.getByText("Primary key")).toBeInTheDocument()
  })

  it("creates a key with a password field and clears the form after success", async () => {
    const user = userEvent.setup()
    const keyActions = actions()
    render(
      <ApiKeysSection account={account()} keys={[]} editable busy={false} actions={keyActions} />,
    )

    await user.click(screen.getByRole("button", { name: "Add API key" }))
    const secretInput = screen.getByLabelText("API key value")
    expect(secretInput).toHaveAttribute("type", "password")
    await user.type(screen.getByLabelText("API key label"), "New key")
    await user.type(screen.getByLabelText("Masked identifier hint (optional)"), "sk-...wxyz")
    await user.type(secretInput, "synthetic-secret-value")
    await user.click(screen.getByRole("button", { name: "Create API key" }))

    await waitFor(() =>
      expect(keyActions.onCreate).toHaveBeenCalledWith("account-primary", {
        label: "New key",
        maskedIdentifier: "sk-...wxyz",
        secret: "synthetic-secret-value",
      }),
    )
    await waitFor(() => expect(screen.queryByLabelText("API key value")).toBeNull())
    expect(screen.getByRole("status")).toHaveTextContent(
      "API key added. The secret was stored in Windows Credential Manager.",
    )
  })
})
