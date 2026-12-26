import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";

const run = (command, ...args) => execFileSync(command, args, { encoding: "utf8" }).trim();
const stable = /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/;
const parts = version => version.split("-")[0].split(".").map(BigInt);
function compare(a, b) {
  const left = parts(a);
  const right = parts(b);
  for (let i = 0; i < 3; i++) {
    if (left[i] !== right[i]) return left[i] > right[i] ? 1 : -1;
  }
  return Number(!a.includes("-")) - Number(!b.includes("-"));
}

const { version } = JSON.parse(readFileSync("package.json", "utf8"));
const before = process.argv[2];
if (!stable.test(version)) process.exit(0);
if (before) {
  if (!/^[a-f0-9]{40}$/.test(before)) throw new Error("Expected the previous commit SHA.");
  if (/^0+$/.test(before)) process.exit(0);
  const previous = JSON.parse(run("git", "show", `${before}:package.json`)).version;
  if (compare(version, previous) <= 0) process.exit(0);
}

const repo = process.env.GH_REPO;
if (!repo) throw new Error("Set GH_REPO to the GitHub repository.");
const current = run("gh", "api", `repos/${repo}/contents/package.json?ref=main`, "--jq", ".content | @base64d | fromjson | .version");
if (current !== version) process.exit(0);
const latest = run("gh", "release", "list", "--repo", repo, "--limit", "1", "--exclude-drafts", "--exclude-pre-releases", "--json", "tagName", "--jq", '.[0].tagName // ""');
if (stable.test(latest) && compare(version, latest) <= 0) process.exit(0);
console.log(version);
