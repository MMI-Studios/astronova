import { readFile, writeFile } from "node:fs/promises";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = dirname(dirname(fileURLToPath(import.meta.url)));
const packageJsonPath = join(root, "package.json");
const packageJson = JSON.parse(await readFile(packageJsonPath, "utf8"));
const currentVersion = packageJson.version;
const requestedVersion = process.argv[2];
const version = resolveVersion(currentVersion, requestedVersion);

await updatePackageJson(packageJsonPath, packageJson, version);
await updatePackageLock(version);

const updates = [
  {
    file: "Cargo.toml",
    pattern:
      /(^\[workspace\.package\][\s\S]*?^version\s*=\s*")([^"]+)(")/m,
    label: "workspace.package.version"
  },
  {
    file: "README.md",
    pattern:
      /(https:\/\/img\.shields\.io\/badge\/Version-)([^-/\s)]+)(-orange)/,
    label: "README version badge"
  }
];

for (const update of updates) {
  const path = join(root, update.file);
  const original = await readFile(path, "utf8");
  const match = original.match(update.pattern);

  if (!match) {
    throw new Error(`Could not find ${update.label} in ${update.file}`);
  }

  const updated = original.replace(update.pattern, `$1${version}$3`);

  await writeFile(path, updated);
  const previous = match[2];
  const message =
    previous === version
      ? `${update.file}: ${update.label} already ${version}`
      : `${update.file}: ${update.label} ${previous} -> ${version}`;
  console.log(message);
}

function resolveVersion(current, requested) {
  if (requested === "--sync") {
    return current;
  }

  if (requested === undefined) {
    return bumpPatch(current);
  }

  if (["major", "minor", "patch"].includes(requested)) {
    return bumpVersion(current, requested);
  }

  assertVersion(requested, "requested version");
  return requested;
}

function bumpPatch(version) {
  return bumpVersion(version, "patch");
}

function bumpVersion(version, part) {
  const parsed = parseVersion(version, "current package.json version");

  if (part === "major") {
    return `${parsed.major + 1}.0.0`;
  }

  if (part === "minor") {
    return `${parsed.major}.${parsed.minor + 1}.0`;
  }

  return `${parsed.major}.${parsed.minor}.${parsed.patch + 1}`;
}

function parseVersion(version, label) {
  assertVersion(version, label);
  const [major, minor, patch] = version.split(".").map(Number);
  return { major, minor, patch };
}

function assertVersion(version, label) {
  if (!/^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/.test(version)) {
    throw new Error(
      `Invalid ${label}: ${version}. Expected a stable semver version like 0.2.0.`
    );
  }
}

async function updatePackageJson(path, data, version) {
  const previous = data.version;
  data.version = version;
  await writeJson(path, data);
  logVersionChange("package.json", "version", previous, version);
}

async function updatePackageLock(version) {
  const path = join(root, "package-lock.json");
  const data = JSON.parse(await readFile(path, "utf8"));
  const previous = data.version;

  data.version = version;
  if (data.packages?.[""]) {
    data.packages[""].version = version;
  }

  await writeJson(path, data);
  logVersionChange("package-lock.json", "version", previous, version);
}

async function writeJson(path, data) {
  await writeFile(path, `${JSON.stringify(data, null, 2)}\n`);
}

function logVersionChange(file, label, previous, next) {
  const message =
    previous === next
      ? `${file}: ${label} already ${next}`
      : `${file}: ${label} ${previous} -> ${next}`;
  console.log(message);
}
