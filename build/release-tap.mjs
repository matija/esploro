import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const { version } = JSON.parse(readFileSync(new URL("../package.json", import.meta.url), "utf8"));
const repo = "matija/esploro";
const tap = fileURLToPath(new URL("../../homebrew-tap/", import.meta.url));
const git = (...args) => execFileSync("git", ["-C", tap, ...args], { encoding: "utf8" }).trim();
const run = (...args) => execFileSync("git", ["-C", tap, ...args], { stdio: "inherit" });

const check = process.argv[2] === "--check";
if (process.argv.length > (check ? 3 : 2)) throw new Error("Usage: node build/release-tap.mjs [--check]");
if ((process.env.GH_REPO || repo) !== repo || (process.env.RELEASE_TAG || version) !== version) {
  throw new Error(`The Homebrew tap requires release ${version} on ${repo}.`);
}
if (git("status", "--porcelain")) throw new Error(`Commit or stash changes in ${tap} first.`);
const tapRemote = /^(?:git@github\.com:|(?:https|ssh):\/\/(?:git@)?github\.com\/)matija\/homebrew-tap(?:\.git)?$/;
for (const args of [[], ["--push"]]) {
  if (!tapRemote.test(git("remote", "get-url", "--all", ...args, "origin"))) {
    throw new Error(`Set origin in ${tap} to matija/homebrew-tap.`);
  }
}
const branch = git("ls-remote", "--symref", "origin", "HEAD").match(/^ref: refs\/heads\/(\S+)\s+HEAD/m)?.[1];
if (!branch || git("branch", "--show-current") !== branch) throw new Error(`Check out the tap's default branch (${branch || "unknown"}) first.`);
git("fetch", "--quiet", "origin", branch);
if (git("rev-parse", "HEAD") !== git("rev-parse", "FETCH_HEAD")) throw new Error(`Sync ${tap} with origin/${branch} first (git pull --ff-only or git push).`);
if (check) {
  console.log(`Homebrew tap ready: ${tap}`);
  process.exit(0);
}

const release = JSON.parse(execFileSync("gh", ["release", "view", "--repo", repo, "--json", "tagName,isDraft,isPrerelease,assets"], { encoding: "utf8" }));
if (release.isDraft || release.isPrerelease || release.tagName !== version) throw new Error(`Release ${version} is not the latest published release on ${repo}.`);
const hashes = ["aarch64", "x64"].map(arch => {
  const name = `Esploro_${version}_${arch}.dmg`;
  const asset = release.assets.find(asset => asset.name === name);
  const hash = asset?.digest?.match(/^sha256:([a-f0-9]{64})$/)?.[1];
  if (!hash) throw new Error(`Release ${version} has no SHA-256 digest for ${name}.`);
  return hash;
});

const cask = "Casks/esploro.rb";
const original = readFileSync(`${tap}${cask}`, "utf8");
const fields = /^  version "[^"\n]+"\n  sha256 arm:   "[a-f0-9]{64}",\n         intel: "[a-f0-9]{64}"$/gm;
if ([...original.matchAll(fields)].length !== 1 || !original.includes(`https://github.com/${repo}/releases/download/#{version}/Esploro_#{version}_#{arch}.dmg`)) {
  throw new Error(`Unexpected version, checksum, or download URL in ${cask}.`);
}
const updated = original.replace(fields, `  version "${version}"\n  sha256 arm:   "${hashes[0]}",\n         intel: "${hashes[1]}"`);
if (updated === original) {
  console.log(`Homebrew tap already matches Esploro ${version}.`);
} else {
  writeFileSync(`${tap}${cask}`, updated);
  run("diff", "--check");
  run("add", "--", cask);
  run("commit", "-m", `Update Esploro cask to ${version}`);
  run("push", "origin", `HEAD:${branch}`);
  console.log(`Homebrew tap pushed for Esploro ${version}.`);
}
