# Esploro

A SQL client for Mac. Browse and edit PostgreSQL, MySQL, and MariaDB databases, run queries, and give your AI agent read-only database access.

[Download for Mac](https://github.com/matija/esploro/releases) · [Website](https://esploro.app) · [Issues](https://github.com/matija/esploro/issues)

![Esploro table browser](assets/readme/table-browser.png)

## Features

- Browse schemas and edit table data in a grid
- Write, run, and save SQL queries
- Let AI agents inspect schemas and query saved databases through local MCP access
- Filter table data and copy the generated SQL
- Copy values, columns, and rows as JSON or CSV
- Review database roles and table privileges
- Customize themes, fonts, and row density

## MCP access

MCP starts disabled. Grant each saved Connection profile that you want a client to access.

1. Save a database connection in Esploro.
2. Open **Settings → MCP** and select the Connection profiles to grant.
3. Select **Enable MCP** and **Allow local MCP launch**.
4. Select **Copy local configuration** and paste it into a client that supports launching an MCP command.
5. Quit Esploro and start the client. The client starts Esploro in stdio mode and discovers granted profiles with `list_connections`.

The client runs under the macOS account that saved the profiles. If a tool reports a Keychain error, unlock Keychain or approve access in the desktop app and retry. A service that starts before Keychain is available or runs under another account needs its own credential setup.

Use **Copy configuration** for Streamable HTTP at `http://127.0.0.1:19482/mcp`. Keep the desktop app open for HTTP. **Retry listener** retries the HTTP listener without restarting Esploro. **Replace token** cancels HTTP work and invalidates the old token after Keychain saves the replacement. Copy the new HTTP configuration into each client.

Remove a profile grant or clear **Enable MCP** to stop access and cancel MCP work. Clear **Allow local MCP launch** to stop only stdio access. Normal desktop Sessions stay open. Each Esploro process has two slots for inspection and queries. Each accepted database request has a 30-second deadline.

**Settings → MCP Activity** shows the latest 20 query attempts. SQL literals and database errors can contain sensitive information. History excludes result rows and bearer tokens. If storage fails, history stays in memory without blocking startup or successful query results.

See the [MCP reference](docs/mcp.md) for client setup, pagination, limits, and SQL support.

## Download

Esploro supports macOS 13 or later. Apple Silicon and Intel builds are available on [GitHub Releases](https://github.com/matija/esploro/releases).

Personal, non-commercial use is free. Commercial use of distributed Esploro builds requires a paid license. See the [pricing page](https://esploro.app/pricing).

## Privacy

Esploro connects directly from your Mac to your database server. Queries and results do not pass through an Esploro cloud service. Database passwords stay in macOS Keychain.

MCP exposes only permitted Connection profiles. Read-only access does not prevent data disclosure. Query results can reach cloud agents. Use restricted database Roles for sensitive data. Result limits do not cap process memory for individual values received by database drivers.

Commercial license checks use an online service. See the [privacy policy](https://esploro.app/privacy) for details.

## Development

Esploro is a native macOS app written in Rust and drawn with [Rune](https://github.com/anomalyco/rune). Issues and pull requests are welcome.

Run `make dev` to start the app with the built-in Atelier Demo database, and `make verify` to run formatting, Clippy, and tests. See the [development guide](docs/development.md) for snapshots, packaging, and MCP acceptance tests.

## Release

Run `./build/bump.sh <version>`, then commit the bump and push it to `main`.
After CI passes, GitHub Actions builds and notarizes the Apple Silicon and
Intel packages. It publishes both together under the version tag, such as
`0.13.1`. The release includes updates for current Rune installs and older
Tauri installs. Ordinary pushes and prerelease versions such as `0.13.1-rc.1`
do not publish a release.

### Configure GitHub Actions

In **Settings → Environments**, create an environment named `esploro-prod-release`.
Restrict deployments to the `main` branch. Add these environment secrets:

| Secret | Value |
| --- | --- |
| `APPLE_CERTIFICATE_BASE64` | Base64 text of the `.p12` export of your **Developer ID Application** certificate and its private key. Use `base64 -i certificate.p12 \| tr -d '\n'` on macOS. |
| `APPLE_CERTIFICATE_PASSWORD` | Password for the `.p12` export. |
| `APPLE_SIGNING_IDENTITY` | Full identity name from `security find-identity -v -p codesigning`. |
| `APPLE_API_KEY` | App Store Connect key ID. |
| `APPLE_API_KEY_P8` | Full text of the App Store Connect `.p8` key, including its header and footer. |
| `APPLE_API_ISSUER` | App Store Connect issuer ID. |
| `TAURI_SIGNING_PRIVATE_KEY` | Full text of the existing Tauri updater key, usually `~/.tauri/esploro.key`. |
| `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | Tauri updater key password, if it has one. |

Use the existing Tauri key. Older installs only accept updates signed with that
key. Do not store local paths as secrets. The runner creates temporary files
and sets `APPLE_API_KEY_PATH` and `TAURI_SIGNING_PRIVATE_KEY_PATH` itself.

If a release fails, fix the error and rerun the failed jobs. To release the
current unpublished version without another bump, use **Actions → CI → Run
workflow** on `main`. The workflow never replaces a published release. If an
interrupted upload leaves a draft for that version, remove the draft before
you retry. If your agent bumps the version from another GitHub Actions workflow
using `GITHUB_TOKEN`, use a manual dispatch or an explicit workflow dispatch.
Pushes made with that token do not start a push workflow.

### Update the Homebrew tap and website

After GitHub publishes the release, run `npm run release:tap` and then
`npm run release:website` from a checkout at the released version. Use clean
checkouts of `../homebrew-tap` and `../esploro.web` on their default branches.
GitHub Actions deploys the website after the script pushes the update.

If you need to publish from your Mac instead of CI, run `make release` after
pushing the bump. Install both macOS Rust targets and configure the local
certificate and signing environment. Use `APPLE_API_KEY_PATH` for the local
`.p8` file and `TAURI_SIGNING_PRIVATE_KEY_PATH` if the Tauri key is not at
`~/.tauri/esploro.key`. This command also updates the tap and website.
Do not run the local release and the GitHub workflow for the same version.

## License

The source code uses the [MIT License](LICENSE). Commercial use of distributed Esploro builds requires a paid license.
