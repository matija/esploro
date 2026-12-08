import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createInterface } from 'node:readline';
import { Client } from '@modelcontextprotocol/sdk/client/index.js';
import { StdioClientTransport } from '@modelcontextprotocol/sdk/client/stdio.js';
import { StreamableHTTPClientTransport } from '@modelcontextprotocol/sdk/client/streamableHttp.js';
import { LATEST_PROTOCOL_VERSION } from '@modelcontextprotocol/sdk/types.js';

const input = createInterface({ input: process.stdin });
const lines = input[Symbol.asyncIterator]();
const clients = [];
const databaseIds = ['postgres', 'mysql', 'mariadb'];
const options = { timeout: 10_000 };

async function receive() {
  const line = await lines.next();
  assert.equal(line.done, false, 'Fixture host closed its control pipe');
  return JSON.parse(line.value);
}

async function fixture(command, connectionId) {
  process.stdout.write(`${JSON.stringify({ command, connectionId })}\n`);
  const result = await receive();
  assert.equal(result.ok, true, `Fixture command failed: ${command}`);
  return result;
}

function createClient() {
  const client = new Client({ name: 'esploro-sdk-acceptance', version: '1.0.0' });
  clients.push(client);
  return client;
}

async function connect(url, token) {
  const client = createClient();
  const transport = new StreamableHTTPClientTransport(new URL(url), {
    requestInit: { headers: { Authorization: `Bearer ${token}` } },
  });
  await client.connect(transport, options);
  assert.notEqual(LATEST_PROTOCOL_VERSION, '2025-06-18');
  assert.equal(transport.protocolVersion, '2025-06-18');
  assert.equal(client.getServerVersion().name, 'esploro');
  assert.deepEqual(client.getServerCapabilities(), { tools: {} });
  return client;
}

async function verifyTools(client) {
  const tools = (await client.listTools({}, options)).tools;
  assert.deepEqual(tools.map(tool => tool.name).sort(), ['execute_query', 'inspect_schema', 'list_connections']);
  for (const tool of tools) assert.equal(tool.inputSchema.type, 'object');
}

async function call(client, name, args = {}) {
  const result = await client.callTool({ name, arguments: args }, undefined, options);
  assert.equal(result.isError, false, JSON.stringify(result));
  assert.deepEqual(JSON.parse(result.content[0].text), result.structuredContent.connections ?? result.structuredContent);
  return result.structuredContent;
}

async function verifyStdio(directory) {
  const passwords = Object.fromEntries(databaseIds.map(id => [
    id, decodeURIComponent(new URL(process.env[`ESPLORO_TEST_${id.toUpperCase()}_URL`]).password),
  ]));
  assert.ok(Object.values(passwords).every(Boolean), 'Expected passwords for the disposable profiles');
  const assertNoPasswords = text => {
    assert.ok(Object.values(passwords).every(password => !text.includes(password)), 'Fixture password leaked');
  };
  const copied = readFileSync(process.env.ESPLORO_STDIO_TEST_CONFIGURATION, 'utf8');
  assertNoPasswords(copied);
  const configuration = JSON.parse(copied);
  assert.deepEqual(configuration, {
    mcpServers: { esploro: { command: process.env.ESPLORO_STDIO_TEST_EXECUTABLE, args: ['mcp', '--stdio'] } },
  });
  const transport = new StdioClientTransport({
    ...configuration.mcpServers.esploro,
    env: {
      ESPLORO_STDIO_FIXTURE_DIRECTORY: directory,
      ESPLORO_STDIO_FIXTURE_PASSWORDS: JSON.stringify(passwords),
    },
    stderr: 'pipe',
  });
  const client = createClient();
  const messages = [];
  const errors = [];
  let diagnostics = '';
  let pid;
  client.onerror = error => errors.push(error);
  transport.stderr.setEncoding('utf8').on('data', chunk => { diagnostics += chunk; });
  const start = transport.start.bind(transport);
  transport.start = async () => {
    const onmessage = transport.onmessage;
    transport.onmessage = message => {
      messages.push(message);
      onmessage(message);
    };
    await start();
    pid = transport.pid;
  };
  try {
    await client.connect(transport, options);
    assert.ok(pid > 0);
    assert.equal(messages[0].result.protocolVersion, '2025-06-18');
    assert.equal(client.getServerVersion().name, 'esploro');
    assert.deepEqual(client.getServerCapabilities(), { tools: {} });
    await verifyTools(client);
    assert.deepEqual((await call(client, 'list_connections')).connections, [{ connectionId: 'postgres', label: 'postgres' }]);

    const argumentsFor = (name, connectionId) => ({ connectionId, ...(name === 'execute_query' ? { sql: 'SELECT 1' } : {}) });
    const unavailable = new Map();
    for (const name of ['inspect_schema', 'execute_query']) {
      const denied = await client.callTool({ name, arguments: argumentsFor(name, 'mysql') }, undefined, options);
      const unknown = await client.callTool({ name, arguments: argumentsFor(name, 'missing') }, undefined, options);
      assert.equal(denied.isError, true);
      assert.match(denied.structuredContent.error, /Connection unavailable/);
      assert.deepEqual(denied, unknown);
      unavailable.set(name, denied);
    }

    await fixture('stdio-grant');
    assert.deepEqual((await call(client, 'list_connections')).connections.map(entry => entry.connectionId).sort(), [...databaseIds].sort());
    for (const connectionId of databaseIds) {
      const { objects } = await call(client, 'inspect_schema', { connectionId, schema: 't6_metadata' });
      assert.ok(objects.some(object => object.name === 'columns_page'));
      const result = await call(client, 'execute_query', { connectionId, sql: 'SELECT 42 AS value' });
      assert.deepEqual(result.columns, ['value']);
      assert.deepEqual(result.rows, [[{ t: 'text', v: '42' }]]);
      process.stderr.write(`Stdio SDK discovery, inspection and query passed: ${connectionId}\n`);
    }

    await fixture('lock', 'postgres');
    const pending = client.callTool({
      name: 'execute_query',
      arguments: { connectionId: 'postgres', sql: 'SELECT c000 FROM t6_metadata.columns_page' },
    }, undefined, options).then(result => ({ result }), error => ({ error }));
    await fixture('active');
    await fixture('stdio-revoke', 'postgres');
    const { error } = await pending;
    assert.equal(error?.code, -32800, 'Expected cancellation from the server after revocation');
    await fixture('cancelled');
    assert.deepEqual((await call(client, 'list_connections')).connections.map(entry => entry.connectionId).sort(), ['mariadb', 'mysql']);
    assert.deepEqual(await client.callTool({
      name: 'execute_query', arguments: argumentsFor('execute_query', 'postgres'),
    }, undefined, options), unavailable.get('execute_query'));

    await fixture('stdio-disable');
    assert.deepEqual((await call(client, 'list_connections')).connections, []);
    for (const [name, denied] of unavailable) {
      assert.deepEqual(await client.callTool({ name, arguments: argumentsFor(name, 'mysql') }, undefined, options), denied);
    }
  } finally {
    await client.close();
    if (pid) assert.throws(() => process.kill(pid, 0), { code: 'ESRCH' }, `Stdio child ${pid} remains running`);
    assertNoPasswords(JSON.stringify(messages));
    assertNoPasswords(diagnostics);
    assertNoPasswords(errors.map(error => error.message).join('\n'));
    assert.deepEqual(errors.map(error => error.message), []);
  }
  await fixture('unlock');
  process.stderr.write('Stdio SDK launch, revocation, database cancellation, disable and child exit passed\n');
}

async function pages(client, args, key) {
  const entries = [];
  const cursors = new Set();
  let cursor;
  do {
    const page = await call(client, 'inspect_schema', { ...args, limit: 1, ...(cursor ? { cursor } : {}) });
    assert.ok(Buffer.byteLength(JSON.stringify(page)) <= 256_000);
    assert.equal(page.omittedEntries, 0);
    assert.ok(page[key].length <= 1);
    entries.push(...page[key]);
    cursor = page.nextCursor;
    assert.equal(page.truncated, Boolean(cursor));
    assert.deepEqual(page.truncationReasons, cursor ? ['pageLimit'] : []);
    if (cursor) {
      assert.equal(typeof cursor, 'string');
      assert.equal(cursors.has(cursor), false, 'Inspection cursor did not advance');
      cursors.add(cursor);
      assert.ok(cursors.size < 1000, 'Inspection did not terminate');
    }
  } while (cursor);
  const names = entries.map(entry => entry.name);
  assert.deepEqual(names, [...new Set(names)].sort());
  assert.ok(cursors.size > 0, `${key} inspection did not paginate`);
  return entries;
}

try {
  const { url, token, directory } = await receive();
  const client = await connect(url, token);
  await verifyTools(client);
  assert.deepEqual((await call(client, 'list_connections')).connections, [{ connectionId: 'postgres', label: 'postgres' }]);
  for (const name of ['inspect_schema', 'execute_query']) {
    let expected;
    for (const connectionId of ['mysql', 'mariadb', 'missing']) {
      const result = await client.callTool({ name, arguments: { connectionId, ...(name === 'execute_query' ? { sql: 'SELECT 1' } : {}) } }, undefined, options);
      assert.equal(result.isError, true);
      assert.equal(result.structuredContent.rows, undefined);
      assert.equal(result.structuredContent.schemas, undefined);
      if (expected) assert.deepEqual(result, expected);
      expected = result;
    }
  }
  await fixture('grant');
  assert.deepEqual((await call(client, 'list_connections')).connections.map(entry => entry.connectionId).sort(), [...databaseIds].sort());
  for (const connectionId of databaseIds) {
    const rows = [[{ t: 'text', v: '42' }]];
    const schemas = await pages(client, { connectionId }, 'schemas');
    assert.ok(schemas.some(schema => schema.name === 't6_metadata'));
    const objects = await pages(client, { connectionId, schema: 't6_metadata' }, 'objects');
    assert.deepEqual(objects.map(object => object.name), ['a_view', 'byte_pages', 'columns_page', 'oversized']);
    assert.equal(objects[0].kind, 'VIEW');
    const columns = await pages(client, { connectionId, schema: 't6_metadata', object: 'columns_page' }, 'columns');
    assert.deepEqual(columns.map(column => column.name), Array.from({ length: 105 }, (_, n) => `c${String(n).padStart(3, '0')}`));
    for (const column of columns) {
      assert.equal(typeof column.dataType, 'string');
      assert.equal(column.isNullable, true);
    }
    const result = await call(client, 'execute_query', { connectionId, sql: 'SELECT 42 AS acceptance' });
    assert.deepEqual(result.columns, ['acceptance']);
    assert.deepEqual(result.rows, rows);
    assert.equal(result.truncated, false);
    for (const sql of ['DELETE FROM acceptance', 'SELECT 1; SELECT 2', 'SELECT * FROM missing_acceptance_table']) {
      const error = await client.callTool({ name: 'execute_query', arguments: { connectionId, sql } }, undefined, options);
      assert.equal(error.isError, true);
      assert.equal(typeof error.structuredContent.error, 'string');
      assert.equal(error.structuredContent.rows, undefined);
    }
    await assert.rejects(client.callTool({ name: 'inspect_schema', arguments: { connectionId, cursor: 'invalid' } }, undefined, options), error => error.code === -32602);
    await fixture('lock', connectionId);
    const abort = new AbortController();
    let settled = false;
    const cancelled = client.callTool({ name: 'execute_query', arguments: { connectionId, sql: 'SELECT c000 FROM t6_metadata.columns_page' } }, undefined, { ...options, signal: abort.signal });
    const rejected = assert.rejects(cancelled, /SDK acceptance cancellation/).finally(() => { settled = true; });
    await fixture('active');
    assert.equal(settled, false, 'Query must be running when cancelled');
    abort.abort(new Error('SDK acceptance cancellation'));
    await rejected;
    await fixture('cancelled');
    await fixture('unlock');
    assert.deepEqual((await call(client, 'execute_query', { connectionId, sql: 'SELECT 42 AS acceptance' })).rows, rows);
    await call(client, 'inspect_schema', { connectionId });
    process.stderr.write(`HTTP SDK acceptance passed: ${connectionId}\n`);
  }
  await client.ping(options);
  const replacement = await fixture('replace');
  await assert.rejects(client.listTools({}, options), error => error.code === 401);
  await assert.rejects(connect(url, token), error => error.code === 401);
  const fresh = await connect(url, replacement.token);
  assert.deepEqual((await call(fresh, 'execute_query', { connectionId: 'postgres', sql: 'SELECT 42 AS acceptance' })).rows, [[{ t: 'text', v: '42' }]]);
  await verifyStdio(directory);
  await Promise.all(clients.map(client => client.close()));
  await fixture('shutdown');
  process.stderr.write('SDK handshake, discovery, grants, pagination, results, errors, cancellation and token replacement passed\n');
} finally {
  await Promise.all(clients.map(client => client.close()));
  input.close();
  process.stdin.pause();
}
