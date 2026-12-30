#!/usr/bin/env node
"use strict";

const { spawnSync } = require("node:child_process");
const crypto = require("node:crypto");
const fs = require("node:fs");
const https = require("node:https");
const os = require("node:os");
const path = require("node:path");

const MAX_SHA256_BYTES = 1024;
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

function downloadText(url, maxBytes, redirects = 0) {
  return new Promise((resolve, reject) => {
    if (redirects > 5) {
      reject(new Error(`Too many redirects fetching ${url}`));
      return;
    }
    https
      .get(url, { headers: { "User-Agent": `beast-search-npm/${pkg.version}` } }, (res) => {
        if (res.statusCode >= 300 && res.statusCode < 400 && res.headers.location) {
          res.resume();
          resolve(downloadText(res.headers.location, maxBytes, redirects + 1));
          return;
        }
        if (res.statusCode !== 200) {
          res.resume();
          reject(new Error(`HTTP ${res.statusCode} downloading ${url}`));
          return;
        }
        let total = 0;
        const chunks = [];
        res.on("data", (chunk) => {
          total += chunk.length;
          if (total > maxBytes) {
            res.destroy(new Error(`Response from ${url} exceeds ${maxBytes} byte limit`));
            return;
          }
          chunks.push(chunk);
        });
        res.on("end", () => resolve(Buffer.concat(chunks).toString("utf8")));
        res.on("error", reject);
      })
      .on("error", reject);
  });
}

function parseExpectedSha256(text, archiveName) {
  const line = text
    .split(/\r?\n/)
    .map((l) => l.trim())
    .find((l) => l.length > 0 && !l.startsWith("#"));
  if (!line) {
    throw new Error(`Empty SHA-256 checksum file for ${archiveName}`);
  }
  const match = line.match(/^([a-fA-F0-9]{64})(?:\s+\*?(.+))?$/);
  if (!match) {
    throw new Error(`Invalid SHA-256 checksum format for ${archiveName}`);
  }
  if (match[2] && path.basename(match[2].trim()) !== archiveName) {
    throw new Error(`SHA-256 checksum filename mismatch for ${archiveName}`);
  }
  return match[1].toLowerCase();
}

function sha256File(filePath) {
  return new Promise((resolve, reject) => {
    const hash = crypto.createHash("sha256");
    const stream = fs.createReadStream(filePath);
    stream.on("data", (chunk) => hash.update(chunk));
    stream.on("end", () => resolve(hash.digest("hex")));
    stream.on("error", reject);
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
  const binPath = path.join(cacheDir, binName);
  const archiveName = `bs-${spec.target}.${spec.archive}`;
  const baseUrl = `https://github.com/priaansh-gupta/beast-search/releases/download/v${pkg.version}/${archiveName}`;
  const tmpDir = fs.mkdtempSync(path.join(cacheDir, ".tmp-"));

  try {
    const archivePath = path.join(tmpDir, archiveName);
    const shaText = await downloadText(`${baseUrl}.sha256`, MAX_SHA256_BYTES);
    const expectedSha = parseExpectedSha256(shaText, archiveName);

    await downloadFile(baseUrl, archivePath);
    const actualSha = await sha256File(archivePath);
    if (actualSha !== expectedSha) {
      throw new Error(
        `SHA-256 mismatch for ${archiveName}: expected ${expectedSha}, got ${actualSha}`
      );
    }

    const extractDir = path.join(tmpDir, "extract");
    fs.mkdirSync(extractDir, { recursive: true });
    if (spec.archive === "tar.gz") {
      const res = spawnSync("tar", ["-xzf", archivePath, "-C", extractDir], { stdio: "inherit" });
      if (res.status !== 0) {
        throw new Error(`Failed to extract ${archiveName}`);
      }
    } else {
      const cmd = `Expand-Archive -LiteralPath '${archivePath.replace(/'/g, "''")}' -DestinationPath '${extractDir.replace(/'/g, "''")}' -Force`;
      const res = spawnSync("powershell", ["-NoProfile", "-Command", cmd], { stdio: "inherit" });
      if (res.status !== 0) {
        throw new Error(`Failed to extract ${archiveName}`);
      }
    }

    const extractedBin = path.join(extractDir, binName);
    if (!fs.existsSync(extractedBin)) {
      throw new Error(`Expected binary ${binName} not found inside ${archiveName}`);
    }
    if (process.platform !== "win32") {
      fs.chmodSync(extractedBin, 0o755);
    }
    fs.renameSync(extractedBin, binPath);
    return binPath;
  } finally {
    fs.rmSync(tmpDir, { recursive: true, force: true });
  }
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
