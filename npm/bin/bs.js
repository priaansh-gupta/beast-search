#!/usr/bin/env node
"use strict";

const { spawnSync } = require("node:child_process");
const fs = require("node:fs");
const https = require("node:https");
const os = require("node:os");
const path = require("node:path");

const pkg = require("../package.json");

const TARGETS = {
  "linux:x64": { target: "x86_64-unknown-linux-musl", ext: "", archive: "tar.gz" },
  "linux:arm64": { target: "aarch64-unknown-linux-musl", ext: "", archive: "tar.gz" },
  "win32:x64": { target: "x86_64-pc-windows-msvc", ext: ".exe", archive: "zip" },
  "darwin:arm64": { target: "aarch64-apple-darwin", ext: "", archive: "tar.gz" },
  "darwin:x64": { target: "x86_64-apple-darwin", ext: "", archive: "tar.gz" },
};

function resolveLocalBinary(binName) {
  const envPath = process.env.BS_BINARY_PATH;
  if (envPath && fs.existsSync(envPath)) {
    return envPath;
  }
  const cacheDir = path.join(os.homedir(), ".cache", "beast-search", `v${pkg.version}`);
  const cached = path.join(cacheDir, binName);
  if (fs.existsSync(cached)) {
    return cached;
  }
  return null;
}

function downloadFile(url, dest, redirects = 0) {
  return new Promise((resolve, reject) => {
    if (redirects > 5) {
      reject(new Error(`Too many redirects fetching ${url}`));
      return;
    }
    https
      .get(url, { headers: { "User-Agent": `beast-search-npm/${pkg.version}` } }, (res) => {
        if (res.statusCode >= 300 && res.statusCode < 400 && res.headers.location) {
          res.resume();
          resolve(downloadFile(res.headers.location, dest, redirects + 1));
          return;
        }
        if (res.statusCode !== 200) {
          res.resume();
          reject(new Error(`HTTP ${res.statusCode} downloading ${url}`));
          return;
        }
        const out = fs.createWriteStream(dest);
        res.pipe(out);
        out.on("finish", () => out.close(resolve));
        out.on("error", reject);
      })
      .on("error", reject);
  });
}

async function ensureBinary() {
  const key = `${process.platform}:${process.arch}`;
  const spec = TARGETS[key];
  if (!spec) {
    throw new Error(`Unsupported platform/architecture: ${key}`);
  }
  const binName = `bs${spec.ext}`;
  const existing = resolveLocalBinary(binName);
  if (existing) {
    return existing;
  }

  const cacheDir = path.join(os.homedir(), ".cache", "beast-search", `v${pkg.version}`);
  fs.mkdirSync(cacheDir, { recursive: true });
  const archiveName = `bs-${spec.target}.${spec.archive}`;
  const archivePath = path.join(cacheDir, archiveName);
  const url = `https://github.com/priaansh-gupta/beast-search/releases/download/v${pkg.version}/${archiveName}`;

  await downloadFile(url, archivePath);

  if (spec.archive === "tar.gz") {
    const res = spawnSync("tar", ["-xzf", archivePath, "-C", cacheDir], { stdio: "inherit" });
    if (res.status !== 0) {
      throw new Error(`Failed to extract ${archiveName}`);
    }
  } else {
    const cmd = `Expand-Archive -LiteralPath '${archivePath.replace(/'/g, "''")}' -DestinationPath '${cacheDir.replace(/'/g, "''")}' -Force`;
    const res = spawnSync("powershell", ["-NoProfile", "-Command", cmd], { stdio: "inherit" });
    if (res.status !== 0) {
      throw new Error(`Failed to extract ${archiveName}`);
    }
  }
  fs.rmSync(archivePath, { force: true });

  const binPath = path.join(cacheDir, binName);
  if (process.platform !== "win32") {
    fs.chmodSync(binPath, 0o755);
  }
  return binPath;
}

(async () => {
  try {
    const binPath = await ensureBinary();
    const userArgs = process.argv.slice(2);
    const finalArgs =
      userArgs.length === 0 && process.stdin.isTTY && process.stdout.isTTY
        ? ["install"]
        : userArgs;
    const res = spawnSync(binPath, finalArgs, { stdio: "inherit" });
    if (res.error) {
      throw res.error;
    }
    process.exit(res.status ?? 1);
  } catch (err) {
    process.stderr.write(`bs: ${err.message}\n`);
    process.exit(1);
  }
})();
