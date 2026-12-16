import { execFileSync } from "node:child_process";
import { basename } from "node:path";

export function checkReleaseCheckout(directory) {
  const git = (...args) => execFileSync("git", ["-C", directory, ...args], { encoding: "utf8" }).trim();
  const changes = git("status", "--porcelain", "-z", "--untracked-files=all")
    .split("\0")
    .filter(entry => entry && !(entry.startsWith("?? ") && basename(entry.slice(3)) === ".DS_Store"));
  if (changes.length) throw new Error(`Commit or stash changes in ${directory} first:\n${changes.join("\n")}`);
  const branch = git("ls-remote", "--symref", "origin", "HEAD").match(/^ref: refs\/heads\/(\S+)\s+HEAD/m)?.[1];
  if (!branch || git("branch", "--show-current") !== branch) throw new Error(`Check out the default branch (${branch || "unknown"}) in ${directory} first.`);
  git("fetch", "--quiet", "origin", branch);
  if (git("rev-parse", "HEAD") !== git("rev-parse", "FETCH_HEAD")) throw new Error(`Sync ${directory} with origin/${branch} first (git pull --ff-only or git push).`);
  return branch;
}
