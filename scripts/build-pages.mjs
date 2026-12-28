import { copyFile, mkdir, writeFile, readdir } from "node:fs/promises";
import { dirname, resolve, relative } from "node:path";

// Refuse existing output so stale files can never be published accidentally.
const output = resolve(process.argv[2] || "target/pages-site");
await mkdir(output);
const files = [
  "web/render/index.html", "web/render/main.js", "web/render/backends.js",
  "web/render/shaders.js", "web/render/pbr.wgsl",
  "target/browser-smoke/pkg/browser_bridge.js",
  "target/browser-smoke/pkg/browser_bridge_bg.wasm",
];
for (const file of files) {
  const destination = resolve(output, file);
  await mkdir(dirname(destination), { recursive: true });
  await copyFile(file, destination);
}
await writeFile(resolve(output, "index.html"), `<!doctype html>
<meta charset="utf-8"><title>ProceduralWorldEngine</title>
<script>location.replace(new URL("./web/render/index.html" + location.search + location.hash, location.href));</script>
<a href="./web/render/index.html">Open rendering demo</a>
`);
async function list(dir) {
  const result = [];
  for (const entry of await readdir(dir, { withFileTypes: true })) {
    const path = resolve(dir, entry.name);
    if (entry.isDirectory()) result.push(...await list(path));
    else result.push(relative(output, path).replaceAll("\\", "/"));
  }
  return result;
}
const actual = (await list(output)).sort();
const expected = [...files, "index.html"].sort();
if (JSON.stringify(actual) !== JSON.stringify(expected)) throw Error("Unexpected publication files");
console.log("Publicatiepakket:\n" + actual.join("\n"));
