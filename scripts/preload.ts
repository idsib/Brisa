import { cleanProject } from "./clean.ts";

const args = process.argv.slice(2).map((value) => value.toLowerCase());
const requested =
  process.env.BRISA_FORCE_CLEAN === "1" ||
  args.some(
    (arg) =>
      arg === "build" ||
      arg === "release" ||
      arg === "scripts/build.ts" ||
      arg === "scripts/release.ts" ||
      arg.endsWith("/build.ts") ||
      arg.endsWith("/release.ts"),
  );

if (requested) {
  const result = cleanProject(process.env.BRISA_CLEAN_ROOT ?? `${import.meta.dir}/..`, {
    dryRun: process.env.BRISA_CLEAN_DRY_RUN === "1",
  });
  console.log(
    `Brisa pre-build clean: removed ${result.removed.length} build output(s) [${result.removed.join(", ") || "none"}].`,
  );
}
