import { describe, expect, test } from "bun:test";
import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { cleanProject } from "./clean.ts";

function sandbox(): string {
  const root = mkdtempSync(join(tmpdir(), "brisa-clean-"));
  for (const dir of ["src", "packaging", "icons", "fonts", "docs", "target/release", "dist", ".cache", "tmp", "user-data"]) {
    mkdirSync(join(root, dir), { recursive: true });
  }
  writeFileSync(join(root, "Cargo.toml"), "[package]\nname = \"Brisa\"\n");
  writeFileSync(join(root, "src/main.rs"), "fn main() {}\n");
  writeFileSync(join(root, "src/release.pem"), "public key\n");
  writeFileSync(join(root, "packaging/sign.sh"), "#!/bin/sh\n");
  writeFileSync(join(root, "user-data/downloads.json"), "{\"keep\":true}\n");
  writeFileSync(join(root, "target/release/Brisa"), "binary\n");
  writeFileSync(join(root, "dist/Brisa.zip"), "archive\n");
  writeFileSync(join(root, ".cache/state"), "cache\n");
  writeFileSync(join(root, "tmp/build.tmp"), "temp\n");
  writeFileSync(join(root, ".brisa-update-123"), "temp\n");
  return root;
}

describe("Brisa Bun cleanup", () => {
  test("removes build outputs and temporary files while preserving source, config and user data", () => {
    const root = sandbox();
    const outside = mkdtempSync(join(tmpdir(), "brisa-outside-"));
    writeFileSync(join(outside, "important.txt"), "never delete\n");
    symlinkSync(outside, join(root, "dist/link-out"));

    const result = cleanProject(root);
    expect(result.removed).toEqual(["tmp", "target", "dist", ".cache", ".brisa-update-123"].sort());
    for (const kept of ["src", "packaging", "icons", "fonts", "docs", "user-data", "Cargo.toml"]) {
      expect(existsSync(join(root, kept))).toBe(true);
    }
    expect(existsSync(join(root, "src/main.rs"))).toBe(true);
    expect(existsSync(join(root, "src/release.pem"))).toBe(true);
    expect(existsSync(join(root, "target"))).toBe(false);
    expect(existsSync(join(root, "dist"))).toBe(false);
    expect(existsSync(join(root, ".cache"))).toBe(false);
    expect(existsSync(join(root, "tmp"))).toBe(false);
    expect(existsSync(join(outside, "important.txt"))).toBe(true);
  });

  test("a symlink named like a build output is unlinked without touching its target", () => {
    const root = sandbox();
    const outside = mkdtempSync(join(tmpdir(), "brisa-outside-"));
    writeFileSync(join(outside, "keep.txt"), "safe\n");
    const realTarget = join(root, "target");
    cleanProject(root);
    symlinkSync(outside, realTarget);
    const result = cleanProject(root);
    expect(result.removed).toContain("target");
    expect(existsSync(realTarget)).toBe(false);
    expect(existsSync(join(outside, "keep.txt"))).toBe(true);
  });

  test("dry run reports without deleting anything", () => {
    const root = sandbox();
    const result = cleanProject(root, { dryRun: true });
    expect(result.removed).toContain("target");
    expect(result.removed).toContain("dist");
    expect(existsSync(join(root, "target"))).toBe(true);
  });

  test("refuses directories that are not a Brisa project", () => {
    const empty = mkdtempSync(join(tmpdir(), "brisa-empty-"));
    expect(() => cleanProject(empty)).toThrow();
    expect(() => cleanProject("/")).toThrow();
  });
});
