# Development

## Local verification

Run these commands from the repository root:

```sh
npm ci
npm run verify
```

The verification suite runs TypeScript checks, ESLint, and frontend tests.

It includes automated Settings and MCP Activity interface tests. To run those tests separately:

```sh
npm test -- src/features/settings/McpSettings.test.tsx src/features/settings/McpActivitySettings.test.tsx
```

These tests cover listener controls, profile grants, confirmed token replacement, secret-safe errors, activity display, and degraded history controls.

## MCP acceptance tests

On macOS, install Node.js, Rust, Xcode Command Line Tools, and Docker with Compose support.

If the Docker daemon is running, run:

```sh
npm run verify:mcp
```

The command creates disposable PostgreSQL 17, MySQL 8.4, and MariaDB 11.4 containers with dummy credentials. It does not provision a host VM.

The suite runs locked Cargo dependency resolution, formatting, Clippy, Rust tests, `npm run verify`, and `git diff --check`. It also builds the native app without updater artifacts.

The system client in `tools/mcp/verify-client.mjs` uses the pinned TypeScript MCP SDK with both transports. The HTTP case covers negotiation, discovery, grants, pagination, queries, errors, cancellation, and token replacement.

The stdio case starts a test-only executable using the configuration copied by the automated Settings test. The executable runs the production stdio loop with temporary profiles and fixture passwords. The case inspects schemas and queries all three engines. It checks for password disclosure and verifies that denied and unknown profiles return the same error. It also checks that revoking a grant cancels a blocked PostgreSQL query on the server and that disabling MCP denies further work.

Missing databases fail the command. The command removes its containers and database volumes on success or failure. The test verifies that the SDK child exits and the fixture listener closes.

The native app is `target/release/bundle/macos/Esploro.app`. This local build does not require an updater signing key.

## MCP behavior and client setup

MCP defaults to disabled with no profile grants, including on existing installations without a policy file. The versioned `mcp_policy.json` lives in the app-data directory, separate from credentials and UI preferences. Invalid or unreadable policy storage denies access. Policy saves use an atomic replacement.

In **Settings → MCP**, grant individual Connection profiles before enabling access. New profiles receive no automatic grant. Enable, disable, listener retry, grant changes, and token replacement require no app restart. Revocation cancels MCP work. Normal app Sessions remain open.

Token replacement stops MCP work before saving a fresh token in Keychain. Success invalidates the old token on new and existing HTTP connections. Replace every agent configuration afterward. If persistence fails, the previous token remains valid and the listener stays stopped. Settings reports the resulting state.

Supported clients use Streamable HTTP with an `Authorization: Bearer` header at `http://127.0.0.1:19482/mcp`. Esploro negotiates protocol version `2025-06-18`. The Settings configuration and an SDK example appear in the [MCP reference](../src-tauri/src/mcp/README.md).

For stdio, grant profiles in **Settings → MCP** and select **Enable MCP** and **Allow local MCP launch**. Copy the local configuration into the client and quit Esploro. The client starts the executable with `mcp --stdio` and discovers profiles with `list_connections`. Esploro opens each database connection when a tool needs it.

The stdio child reads the passwords from the Keychain of the account that saved the profiles. If Keychain is locked or access needs approval, the tool returns a Keychain error. Unlock Keychain or approve access in the desktop app, then retry. Services under another user or before Keychain is available need separate credential provisioning.

Remove a grant to revoke profile access. Clear **Allow local MCP launch** to stop stdio access, or clear **Enable MCP** to stop both transports. A running stdio child checks the saved policy and cancels work accepted under an earlier revision.

`inspect_schema` returns schema pages with only `connectionId`. Adding `schema` selects table/view pages. Adding `schema` and `object` selects column pages. Limits range from 1 through 100, with a default of 50. Continue with the same target and the returned opaque `nextCursor`. Pages stay within 256,000 UTF-8 bytes and report truncation and omitted entries.

Inspection and queries share two slots per process and a 30-second deadline per accepted request. The deadline includes profile loading, authorization, Session acquisition, database work, and result construction. When both slots are busy, a third request receives a retryable busy error. The client owns its stdio child, and the child owns its database pools. HTTP allows 16 active sockets, five seconds each for headers and bodies, and 15 seconds for idle keep-alive sockets.

PostgreSQL queries use transaction-local statement and lock timeouts. MySQL and MariaDB queries use supported server-side SELECT limits. Unsupported versions fail closed. Explicit cancellation, disable, and revocation cancel MCP work. Token replacement cancels HTTP work. HTTP disconnect alone does not cancel a request.

Read-only access does not prevent disclosure to an agent or its cloud provider. Restricted database Roles remain necessary. Payload limits do not cap process memory for individual values received by database drivers.

**Settings → MCP Activity** retains the latest 20 query attempts, without result rows or bearer tokens. SQL literals and database error messages can contain sensitive information. Storage failures preserve successful tool output and allow startup. History falls back to memory. Accessible corrupt files receive unique recovery names. **Clear History** and **Retry Storage** provide recovery controls.

## Manual release review

Human native interaction belongs to release review and does not gate implementation tasks. Automated interface tests do not establish manual native acceptance.

Before release, review these items in the native release candidate:

- Settings and MCP Activity presentation
- Enable/disable state and listener retry after a port conflict
- Profile grant and revocation behavior
- Token replacement cancellation and confirmation with disposable credentials
- Rejection of the old token after replacement
- Status, errors, and activity for unintended token disclosure

These manual checks remain pending human release review until a reviewer records the results.

For stdio, use an authorized signed candidate and a disposable database on Apple Silicon and Intel. Start with a profile and Keychain entry saved by the current signed release. Use the same release signing identity for the candidate.

1. Enable local launch, copy the configuration, and quit the desktop app.
2. Start the candidate from the client. Inspect a schema and run `SELECT 1` with the saved profile.
3. If macOS requires approval, approve access in the desktop app and retry the client.
4. Reopen Settings and revoke the profile while a query waits on a table lock. Verify cancellation, denial of the next client request, and normal desktop access.
5. Start a fresh child with a locked or unavailable test Keychain. Verify that the error arrives within 30 seconds and that macOS displays no dialog.
6. Restore the test Keychain state and close both processes.

Record the candidate version, signing identity, macOS version, architecture, prompts, and query result. Record the missing prerequisite for any architecture that remains pending.

## Rune app

The Rune migration builds with Rust 1.99.1 from the workspace root:

```sh
cargo test -p esploro-core --lib
cargo test -p esploro-app --lib
cargo clippy -p esploro-app -p esploro-core --all-targets -- -D warnings
cargo run -p esploro-app -- --scene table --snap /tmp/esploro.png
```

Use `ESPLORO_APP_DATA_DIR=/tmp/esploro-dev` to keep local runs away from installed app
data. Packaging uses `build/mac-app-rune.sh`. See [rune-migration.md](rune-migration.md)
for the architecture and the parity gaps that remain before replacing Tauri.
