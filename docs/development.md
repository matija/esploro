# Development

## Local verification

Run from the repository root:

```sh
make verify
```

This runs `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, and `cargo test --workspace --locked`. Use isolated app data while developing:

```sh
ESPLORO_APP_DATA_DIR=/tmp/esploro-dev make dev
```

`make dev` runs the Rune binary. The welcome screen includes **Atelier Demo**, a mock database for exploring the schema tree, table viewer, filters, edits, queries, and roles without a database connection.

## Scenes and snapshots

Scenes render the shell in fixed states for visual checks:

```sh
cargo run -p esploro-app -- --scene demo --snap /tmp/esploro.png
cargo run -p esploro-app -- --scene dark-demo --snap /tmp/esploro.png
cargo run -p esploro-app -- --scene table --snap /tmp/esploro.png
cargo run -p esploro-app -- --scene filter --snap /tmp/esploro.png
cargo run -p esploro-app -- --scene suggest --snap /tmp/esploro.png
cargo run -p esploro-app -- --scene query --snap /tmp/esploro.png
cargo run -p esploro-app -- --scene form --snap /tmp/esploro.png
cargo run -p esploro-app -- --scene settings --snap /tmp/esploro.png
cargo run -p esploro-app -- --scene appearance --snap /tmp/esploro.png
cargo run -p esploro-app -- --scene palette --snap /tmp/esploro.png
cargo run -p esploro-app -- --scene table --tree /tmp/esploro-tree.json
```

Headless tests live in `crates/esploro-app/src/headless_tests.rs`. Run one with `cargo test -p esploro-app --lib <name>`.

## Packaging

`build/mac-app.sh` builds `dist/Esploro.app` from the Rune binary. It ad-hoc signs unless `SIGN_IDENTITY` names a Developer ID certificate. Set `NOTARIZE=1` with `APPLE_API_KEY_PATH`, `APPLE_API_KEY`, and `APPLE_API_ISSUER` to notarize the zip beside the bundle. For releases, GitHub Actions and `make release` use the same scripts to build and publish both architectures. See the [release setup](../README.md#release).

Each release publishes:

- `Esploro_<version>_aarch64.dmg` and `Esploro_<version>_x64.dmg` for manual downloads.
- `Esploro-arm64.zip` and `Esploro-x64.zip` for the Rune app updater.
- `Esploro.app.tar.gz` / `Esploro-x86_64.app.tar.gz` plus a Tauri-format `latest.json` signed with the existing Tauri minisign key at `~/.tauri/esploro.key` (override with `TAURI_SIGNING_PRIVATE_KEY_PATH`). This lets existing Tauri installs update to the Rune app.

The Rune app checks GitHub Releases once a day and from **Settings → About**, then **Esploro → Check for Updates…**. It downloads the architecture-specific zip, verifies the Developer ID signature for `app.esploro` (Team `7FBV4ZK9AA`) and the bundle version, swaps the app in place, and relaunches.

## MCP acceptance tests

Install Node.js, Rust, Xcode Command Line Tools, and Docker with Compose support. Install the pinned MCP SDK client with `npm ci`, then run:

```sh
npm run verify:mcp
```

The command creates disposable PostgreSQL 17, MySQL 8.4, and MariaDB 11.4 containers with dummy credentials. It does not provision a host VM.

The suite runs formatting, Clippy, Rust tests, the `integration-db` acceptance suite, and `git diff --check`. It also builds `dist/Esploro.app` without signing or notarization.

The system client in `tools/mcp/verify-client.mjs` uses the pinned TypeScript MCP SDK with both transports. The HTTP case covers negotiation, discovery, grants, pagination, queries, errors, cancellation, and token replacement.

The stdio case starts the test-only `mcp_stdio_fixture` example with a temporary profile configuration and fixture passwords. It inspects schemas and queries all three engines, checks for password disclosure, and verifies that denied and unknown profiles return the same error. It also checks that revoking a grant cancels a blocked PostgreSQL query on the server and that disabling MCP denies further work.

Missing databases fail the command. The command removes its containers and database volumes on success or failure. The test verifies that the SDK child exits and the fixture listener closes.

The native app is `dist/Esploro.app`; the build does not require an updater signing key.

## MCP behavior and client setup

MCP defaults to disabled with no profile grants, including on existing installations without a policy file. The versioned `mcp_policy.json` lives in the app-data directory, separate from credentials and UI preferences. Invalid or unreadable policy storage denies access. Policy saves use an atomic replacement.

In **Settings → MCP**, grant individual Connection profiles before enabling access. New profiles receive no automatic grant. Enable, disable, listener retry, grant changes, and token replacement require no app restart. Revocation cancels MCP work. Normal app Sessions remain open.

Token replacement stops MCP work before saving a fresh token in Keychain. Success invalidates the old token on new and existing HTTP connections. Replace every agent configuration afterward. If persistence fails, the previous token remains valid and the listener stays stopped. Settings reports the resulting state.

Supported clients use Streamable HTTP with an `Authorization: Bearer` header at `http://127.0.0.1:19482/mcp`. Esploro negotiates protocol version `2025-06-18`. The Settings configuration and an SDK example appear in the [MCP reference](mcp.md).

For stdio, grant profiles in **Settings → MCP** and select **Enable MCP** and **Allow local MCP launch**. Copy the local configuration into the client and quit Esploro. The client starts the executable with `mcp --stdio` and discovers profiles with `list_connections`. Esploro opens each database connection when a tool needs it.

The stdio child reads the passwords from the Keychain of the account that saved the profiles. If Keychain is locked or access needs approval, the tool returns a Keychain error. Unlock Keychain or approve access in the desktop app, then retry. Services under another user or before Keychain is available need separate credential provisioning.

Remove a grant to revoke profile access. Clear **Allow local MCP launch** to stop stdio access, or clear **Enable MCP** to stop both transports. A running stdio child checks the saved policy and cancels work accepted under an earlier revision.

`inspect_schema` returns schema pages with only `connectionId`. Adding `schema` selects table/view pages. Adding `schema` and `object` selects column pages. Limits range from 1 through 100, with a default of 50. Continue with the same target and the returned opaque `nextCursor`. Pages stay within 256,000 UTF-8 bytes and report truncation and omitted entries.

Inspection and queries share two slots per process and a 30-second deadline per accepted request. The deadline includes profile loading, authorization, Session acquisition, database work, and result construction. When both slots are busy, a third request receives a retryable busy error. The client owns its stdio child, and the child owns its database pools. HTTP allows 16 active sockets, five seconds each for headers and bodies, and 15 seconds for idle keep-alive sockets.

PostgreSQL queries use transaction-local statement and lock timeouts. MySQL and MariaDB queries use supported server-side SELECT limits. Unsupported versions fail closed. Explicit cancellation, disable, and revocation cancel MCP work. Token replacement cancels HTTP work. HTTP disconnect alone does not cancel a request.

Read-only access does not prevent disclosure to an agent or its cloud provider. Restricted database Roles remain necessary. Payload limits do not cap process memory for individual values received by database drivers.

**Settings → MCP Activity** retains the latest 20 query attempts, without result rows or bearer tokens. SQL literals and database error messages can contain sensitive information. Storage failures preserve successful tool output and allow startup. History falls back to memory. Accessible corrupt files receive unique recovery names. **Clear History** and **Retry Storage** provide recovery controls.

## Manual release review

Human native interaction belongs to release review and does not gate implementation tasks. Automated tests do not establish manual native acceptance.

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
