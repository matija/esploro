set -euo pipefail
cd "$(dirname "$0")/.."
for prerequisite in docker cargo npm node xcrun; do
  command -v "$prerequisite" >/dev/null || { echo "Missing prerequisite: $prerequisite" >&2; exit 1; }
done
docker info >/dev/null 2>&1 || { echo 'Docker is not running. Start Docker or Colima before verification; this command does not provision a VM.' >&2; exit 1; }
docker compose version >/dev/null
project="esploro-mcp-$(uuidgen | tr '[:upper:]' '[:lower:]')"
compose=(docker compose -p "$project" -f tools/mcp/compose.yml)
scratch=$(mktemp -d)
cleanup() {
  result=$?
  trap - EXIT INT TERM
  if [ "$result" -ne 0 ]; then "${compose[@]}" logs --tail 80 || true; fi
  "${compose[@]}" down --volumes --remove-orphans || result=1
  remaining=$(docker ps -aq --filter "label=com.docker.compose.project=$project") || result=1
  test -z "${remaining:-}" || result=1
  rm -r "$scratch" || result=1
  exit "$result"
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM
"${compose[@]}" up -d --wait --wait-timeout 180
port() { "${compose[@]}" port "$1" "$2" | awk -F: '{print $NF}'; }
export ESPLORO_TEST_POSTGRES_URL="postgres://postgres:acceptance@127.0.0.1:$(port postgres 5432)/acceptance"
export ESPLORO_TEST_MYSQL_URL="mysql://root:acceptance@127.0.0.1:$(port mysql 3306)/acceptance"
export ESPLORO_TEST_MARIADB_URL="mysql://root:acceptance@127.0.0.1:$(port mariadb 3306)/acceptance"
export ESPLORO_REQUIRE_DATABASES=1
export ESPLORO_VERIFY_SDK=1
node --input-type=module -e 'await import("@modelcontextprotocol/sdk/client/stdio.js")'
target_dir=$(cargo metadata --locked --format-version 1 --manifest-path Cargo.toml | node -p 'JSON.parse(require("node:fs").readFileSync(0, "utf8")).target_directory')
export ESPLORO_STDIO_TEST_EXECUTABLE="$target_dir/debug/examples/mcp_stdio_fixture"
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo clippy --locked -p esploro-core --all-targets --features integration-db -- -D warnings
cargo build --locked -p esploro-core --features integration-db --example mcp_stdio_fixture
cargo test --locked --workspace
cargo test --locked -p esploro-core --features integration-db -- --nocapture
git diff --check
bash build/mac-app.sh
test -x dist/Esploro.app/Contents/MacOS/Esploro
printf 'HTTP and stdio MCP acceptance passed with PostgreSQL, MySQL and MariaDB. Built %s/dist/Esploro.app\n' "$PWD"
