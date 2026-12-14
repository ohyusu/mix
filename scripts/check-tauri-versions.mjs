import { readFileSync } from "node:fs";

const root = new URL("../", import.meta.url);
const npmLock = JSON.parse(readFileSync(new URL("apps/macos/package-lock.json", root), "utf8"));
const cargoLock = readFileSync(new URL("Cargo.lock", root), "utf8");
const cargoPackages = cargoLock.split(/^\[\[package\]\]\s*$/m).slice(1).map((entry) => ({
  name: entry.match(/^name = "([^"]+)"$/m)?.[1],
  version: entry.match(/^version = "([^"]+)"$/m)?.[1],
}));
const dependencies = Object.keys(npmLock.packages?.[""]?.dependencies ?? {});
const tauriPackages = dependencies.filter(
  (name) => name === "@tauri-apps/api" || name.startsWith("@tauri-apps/plugin-"),
);
const errors = [];

if (!tauriPackages.includes("@tauri-apps/api")) {
  errors.push("The npm lockfile must declare @tauri-apps/api.");
}

for (const npmName of tauriPackages) {
  const crateName = npmName === "@tauri-apps/api"
    ? "tauri"
    : npmName.replace("@tauri-apps/", "tauri-");
  const npmVersion = npmLock.packages?.[`node_modules/${npmName}`]?.version;
  const crates = cargoPackages.filter((entry) => entry.name === crateName);
  const cargoVersion = crates.length === 1 ? crates[0].version : undefined;

  if (!npmVersion || !cargoVersion) {
    errors.push(`${npmName} and ${crateName} must each have one resolved lockfile version.`);
    continue;
  }

  const compatible = npmName === "@tauri-apps/api"
    ? /^\d+\.\d+\./.test(npmVersion)
      && npmVersion.split(".").slice(0, 2).join(".") === cargoVersion.split(".").slice(0, 2).join(".")
    : npmVersion === cargoVersion;
  if (!compatible) {
    errors.push(`${npmName} ${npmVersion} does not match ${crateName} ${cargoVersion}.`);
  }
}

if (errors.length > 0) {
  console.error(errors.join("\n"));
  console.error("Update the npm and Cargo lockfiles together; Tauri core requires the same minor version and plugins require exact versions.");
  process.exitCode = 1;
} else {
  console.log(`Verified ${tauriPackages.length} matching Tauri npm/Cargo package pairs.`);
}
