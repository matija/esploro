import { SettingsSection } from "./SettingsSection";
import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { settingsApi } from "./api";
import { connectionsApi } from "../connections/api";

type Operation =
  | { phase: "idle" | "confirming" | "pending" }
  | { phase: "success" | "error"; message: string };

export function McpSettings() {
  const status = useQuery({ queryKey: ["mcp-status"], queryFn: settingsApi.getMcpStatus, refetchInterval: 5000 });
  const endpoint = useQuery({ queryKey: ["mcp-endpoint"], queryFn: settingsApi.getMcpEndpoint });
  const policy = useQuery({ queryKey: ["mcp-policy"], queryFn: settingsApi.getMcpPolicy });
  const localLaunchAllowed = !!(policy.data?.enabled && policy.data.localLaunchEnabled && !policy.error);
  const executablePath = useQuery({
    queryKey: ["mcp-executable-path"],
    queryFn: settingsApi.getMcpExecutablePath,
    enabled: localLaunchAllowed,
  });
  const profiles = useQuery({ queryKey: ["connections"], queryFn: connectionsApi.list });
  const [operation, setOperation] = useState<Operation>({ phase: "idle" });
  const [revealedToken, setRevealedToken] = useState<string>();
  const busy = operation.phase === "pending" || operation.phase === "confirming";

  async function change(action: () => Promise<unknown>, replacement = false) {
    setOperation({ phase: "pending" });
    setRevealedToken(undefined);
    let result: Operation;
    try {
      await action();
      result = {
        phase: "success",
        message: replacement ? "Token replaced. Replace the configuration in every agent." : "MCP settings updated.",
      };
    } catch {
      result = { phase: "error", message: "MCP change failed. Review the current listener and access settings, then retry." };
    }
    await Promise.all([policy.refetch(), status.refetch()]);
    setOperation(result);
  }

  async function act(action: "reveal" | "token" | "endpoint" | "config" | "local-config") {
    setOperation({ phase: "pending" });
    try {
      if (action === "endpoint") {
        await navigator.clipboard.writeText(endpoint.data!);
      } else if (action === "local-config") {
        await navigator.clipboard.writeText(JSON.stringify({
          mcpServers: { esploro: { command: executablePath.data, args: ["mcp", "--stdio"] } },
        }, null, 2));
      } else {
        const secret = await settingsApi.getMcpToken();
        if (action === "reveal") {
          setRevealedToken(secret);
          setOperation({ phase: "idle" });
          return;
        }
        await navigator.clipboard.writeText(action === "token" ? secret : JSON.stringify({
          mcpServers: { esploro: { type: "http", url: endpoint.data, headers: { Authorization: `Bearer ${secret}` } } },
        }, null, 2));
      }
      setOperation({ phase: "success", message: "Copied to clipboard." });
    } catch {
      setOperation({
        phase: "error",
        message: action === "local-config"
          ? "Could not copy the local configuration. Check clipboard access, then retry."
          : "Could not access the token or clipboard. Check Keychain and clipboard access, then retry.",
      });
    }
  }

  const buttonClass = "rounded-[var(--radius-control)] border border-separator px-2.5 py-1 text-[13px] hover:bg-hover disabled:opacity-50";

  return (
    <SettingsSection title="MCP">
      <div className="flex items-center justify-between gap-4 border-b border-separator pb-4">
        <p role="status" className="text-secondary">Server status: {status.data?.state ?? "Loading"}</p>
        <label className="flex items-center gap-2"><input type="checkbox" checked={policy.data?.enabled ?? false} disabled={busy || !policy.data || !!policy.error} onChange={(event) => void change(() => settingsApi.setMcpEnabled(event.target.checked))} /> Enable MCP</label>
      </div>
      {(status.data?.state === "error" || status.error) && <p role="alert">MCP listener unavailable. Check port 19482 and Keychain access, then retry.</p>}
      {endpoint.error && <p role="alert">Endpoint unavailable. Reopen Settings to retry.</p>}
      <p className="text-tertiary">Grant connections, then enable agent access. New connections start without access.</p>
      {policy.error && <p role="alert">Cannot load MCP access policy. Check local policy storage and reopen Settings.</p>}
      {(status.data?.state === "error" || status.data?.state === "stopped" || status.error) && <button className={buttonClass + " self-start"} disabled={busy || !policy.data?.enabled} onClick={() => void change(settingsApi.retryMcp)}>Retry listener</button>}
      <fieldset disabled={busy || !policy.data || !!policy.error} className="space-y-2">
        <legend className="mb-2 font-medium text-label">Permitted Connection profiles</legend>
        {profiles.error && <p role="alert">Cannot load Connection profiles. Reopen Settings to retry.</p>}
        {profiles.data?.length === 0 && <p>No saved Connection profiles.</p>}
        {profiles.data?.map((profile) => <label key={profile.id} className="flex items-center gap-2 rounded-[var(--radius-control)] py-2"><input type="checkbox" checked={policy.data?.permittedConnectionIds?.includes(profile.id) ?? false} onChange={(event) => {
          const ids = policy.data!.permittedConnectionIds ?? [];
          const next = event.target.checked ? [...ids, profile.id] : ids.filter((id) => id !== profile.id);
          void change(() => settingsApi.setMcpGrants(next));
        }} /> {profile.displayName}</label>)}
      </fieldset>
      <div className="space-y-2">
        <p>Endpoint</p>
        <code className="block break-all">{endpoint.data ?? "Loading…"}</code>
        <button className={buttonClass} disabled={busy || !endpoint.data} onClick={() => void act("endpoint")}>Copy endpoint</button>
      </div>
      <div className="space-y-2">
        <h3 className="font-medium">Bearer token</h3>
        <code className="block break-all">{revealedToken ?? "••••••••"}</code>
        <div className="flex gap-2">
          <button className={buttonClass} disabled={busy} onClick={() => revealedToken ? setRevealedToken(undefined) : void act("reveal")}>{revealedToken ? "Hide token" : "Reveal token"}</button>
          <button className={buttonClass} disabled={busy} onClick={() => void act("token")}>Copy token</button>
        </div>
        <p className="text-tertiary">Keep this token secret. It grants access to permitted connections.</p>
      </div>
      <div className="space-y-2">
        <button className={buttonClass} disabled={busy} onClick={() => setOperation({ phase: "confirming" })}>Replace token</button>
        {operation.phase === "confirming" && <div role="dialog" aria-label="Replace MCP token" aria-modal="true">
          <p>Replace the token? This stops current HTTP work and invalidates the old token. Update every HTTP agent afterward. Local launch is unaffected. If replacement fails, check listener status before retrying.</p>
          <button className={buttonClass} onClick={() => void change(settingsApi.replaceMcpToken, true)}>Confirm replacement</button>
          <button className={buttonClass} onClick={() => setOperation({ phase: "idle" })}>Cancel</button>
        </div>}
      </div>
      <div className="space-y-2">
        <h3 className="font-medium">Agent configuration</h3>
        <p className="text-tertiary">The configuration includes your bearer token.</p>
        <button className={buttonClass} disabled={busy || !endpoint.data} onClick={() => void act("config")}>Copy configuration</button>
      </div>
      <div className="space-y-2">
        <label className="flex items-center gap-2"><input type="checkbox" checked={policy.data?.localLaunchEnabled ?? false} disabled={busy || !policy.data || !!policy.error} onChange={(event) => void change(() => settingsApi.setMcpLocalLaunchEnabled(event.target.checked))} /> Allow local MCP launch</label>
        <p className="text-tertiary">The MCP client starts Esploro under your macOS account and uses the selected profiles.</p>
        {localLaunchAllowed && executablePath.error && <p role="alert">Esploro executable path unavailable. Reopen Settings to retry.</p>}
        <button className={buttonClass} disabled={busy || !localLaunchAllowed || !executablePath.data || !!executablePath.error} onClick={() => void act("local-config")}>Copy local configuration</button>
      </div>
      <p className="text-tertiary">Only permitted Connection profiles are exposed read-only. Query results can reach cloud agents. Use restricted database Roles to limit access to sensitive data. Read-only access is not absolute isolation and does not prevent data disclosure.</p>
      {operation.phase === "success" && <p role="status">{operation.message}</p>}
      {operation.phase === "error" && <p role="alert">{operation.message}</p>}
    </SettingsSection>
  );
}
