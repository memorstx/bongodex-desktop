// Writes latest.json, the file that installed copies read to find a new version.
// Usage: node update-manifest.mjs <installer.exe> <download URL> <config with the public key> <version>
import { readFileSync, writeFileSync } from "node:fs";

const [installer, url, config, version] = process.argv.slice(2);
const signature = readFileSync(`${installer}.sig`, "utf8").trim();
const { pubkey } = JSON.parse(readFileSync(config, "utf8")).plugins.updater;

/** Minisign files hold the ID of the key after two bytes that name the algorithm. */
const keyId = (encoded) => {
  const [, line] = Buffer.from(encoded, "base64").toString().split("\n");
  return Buffer.from(line, "base64").subarray(2, 10).toString("hex");
};
if (keyId(signature) !== keyId(pubkey)) {
  throw new Error("The installer was signed with a different key, so installed copies would reject it.");
}

const manifest = {
  version,
  pub_date: new Date().toISOString(),
  platforms: { "windows-x86_64": { signature, url } },
};
writeFileSync("latest.json", JSON.stringify(manifest, null, 2));
