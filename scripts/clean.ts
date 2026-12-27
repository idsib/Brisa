import { existsSync, lstatSync, readdirSync, rmSync, unlinkSync } from "node:fs";
import { basename, join, resolve } from "node:path";

export const BUILD_OUTPUT_DIRS = ["target", "dist", ".cache", ".bun-cache", "tmp"];
export const TEMP_PATTERNS = [/^\.brisa-/, /\.tmp$/];
export const PROTECTED = [
  ".git",
  ".github",
  "src",
  "packaging",
  "compat",
  "icons",
  "fonts",
  "docs",
  "tests",
  "scripts",
  "Cargo.toml",
  "Cargo.lock",
  "package.json",
  "bunfig.toml",
  "Info.plist",
  "Info.plist.tmp",
  "Brisa.txt",
  "Brisa.svg",
  "README.md",
  "CHANGELOG.md",
  "motores.json",
];

export type CleanOptions = {
  dryRun?: boolean;
  requireManifest?: boolean;
};

export type CleanResult = {
  root: string;
  removed: string[];
  preserved: string[];
};

function linkFree(path: string): void {
  try {
    const stat = lstatSync(path);
    if (stat.isSymbolicLink()) {
      unlinkSync(path);
    } else {
      rmSync(path, { recursive: true, force: true });
    }
  } catch {
    // A path that already vanished is clean.
  }
}

export function cleanProject(rootInput: string, options: CleanOptions = {}): CleanResult {
  const root = resolve(rootInput);
  if (root === "/" || root === resolve(process.env.HOME ?? "/")) {
    throw new Error(`Refusing to clean protected directory: ${root}`);
  }
  if (options.requireManifest !== false && !existsSync(join(root, "Cargo.toml"))) {
    throw new Error(`Not a Brisa project directory: ${root}`);
  }
  const removed: string[] = [];
  const preserved: string[] = [];
  for (const entry of readdirSync(root).sort()) {
    const full = join(root, entry);
    const isBuildOutput = BUILD_OUTPUT_DIRS.includes(entry);
    const isTemp = TEMP_PATTERNS.some((pattern) => pattern.test(entry));
    if (PROTECTED.includes(entry) && !isTemp) {
      preserved.push(entry);
      continue;
    }
    if (!isBuildOutput && !isTemp) {
      preserved.push(entry);
      continue;
    }
    const stat = lstatSync(full);
    if (isBuildOutput && !stat.isDirectory() && !stat.isSymbolicLink()) {
      preserved.push(entry);
      continue;
    }
    if (!options.dryRun) {
      linkFree(full);
    }
    removed.push(entry);
  }
  return { root, removed, preserved };
}

if (import.meta.main) {
  const dryRun = process.argv.includes("--dry-run");
  const quiet = process.argv.includes("--quiet");
  const root = resolve(import.meta.dir, "..");
  const result = cleanProject(root, { dryRun });
  if (!quiet) {
    const verb = dryRun ? "Would remove" : "Removed";
    console.log(
      `${verb} ${result.removed.length} build output(s): ${result.removed.join(", ") || "(none)"}`,
    );
    console.log(`Preserved ${result.preserved.length} source, configuration or data item(s).`);
  }
}

export function cleanBasename(path: string): string {
  return basename(path);
}
