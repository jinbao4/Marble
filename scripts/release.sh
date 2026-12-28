#!/bin/zsh
# Publishes the version in package.json, so every Marble updates itself to it.
#   1. Raise "version" in package.json and say what changed in src/lib/whatsNew.ts. Commit and push.
#      Write a small fix like 0.4.2.1 as 0.4.2+1 in package.json. Everywhere else it is 0.4.2.1.
#   2. bun run release
# Needs the GitHub CLI and the signing key. Without that exact key, installed copies refuse the update.
set -euo pipefail
cd "${0:a:h}/.."

key=${MARBLE_UPDATE_KEY:-$HOME/.tauri/marble-updates.key}
repo=jinbao4/Marble
[[ -f $key ]] || { print -u2 "The signing key is missing: $key"; exit 1 }
[[ $(uname -m) == arm64 ]] || { print -u2 "Release from a Mac with Apple silicon."; exit 1 }

git fetch -q origin macos
[[ $(git rev-parse HEAD) == $(git rev-parse origin/macos) ]] || { print -u2 "Push your commits to macos first."; exit 1 }

# Built from what's on GitHub, so edits you haven't committed never slip in.
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
git archive HEAD | tar -x -C "$work"
cd "$work"
version=$(bun -e 'console.log((await Bun.file("package.json").json()).version)')
shown=${version/+/.}
tag=v$shown
# The same notes people see inside Marble after updating.
notes=$(VERSION=$shown bun -e 'const { releases } = await import(process.cwd() + "/src/lib/whatsNew.ts");
console.log(releases.find(({ version }) => version === process.env.VERSION)?.points.map(({ name, text }) => `${name}. ${text}`).join("\n") ?? "");')
[[ -n $notes ]] || { print -u2 "Say what changed in $shown in src/lib/whatsNew.ts first."; exit 1 }
if gh release view "$tag" -R $repo >/dev/null 2>&1; then print -u2 "$tag is already out. Raise the version in package.json."; exit 1; fi

bun install --frozen-lockfile
bun run check
bun test
export TAURI_SIGNING_PRIVATE_KEY=$(<"$key") TAURI_SIGNING_PRIVATE_KEY_PASSWORD=${MARBLE_UPDATE_KEY_PASSWORD:-}
CI=true bun run tauri build --bundles app --config src-tauri/tauri.release.conf.json
unset TAURI_SIGNING_PRIVATE_KEY TAURI_SIGNING_PRIVATE_KEY_PASSWORD

out=src-tauri/target/release/bundle/macos
[[ -d $out ]] || out=${CARGO_TARGET_DIR:?}/release/bundle/macos
codesign --verify --deep --strict "$out/Marble.app"
file=Marble-mac-arm64.app.tar.gz
cp "$out/Marble.app.tar.gz" "$file"
VERSION=$version NOTES=$notes SIGNATURE=$(<"$out/Marble.app.tar.gz.sig") URL=https://github.com/$repo/releases/download/$tag/$file \
	bun -e 'const { VERSION: version, NOTES: notes, SIGNATURE: signature, URL: url } = process.env;
await Bun.write("latest.json", JSON.stringify({ version, notes, pub_date: new Date().toISOString(), platforms: { "darwin-aarch64": { signature, url } } }, null, 2));'

if [[ -n ${DRY_RUN:-} ]]; then
	mkdir -p "$DRY_RUN" && cp "$file" latest.json "$DRY_RUN/"
	print "Built $tag in $DRY_RUN. Nothing was published."
	exit
fi
gh release create "$tag" "$file" latest.json -R $repo --target macos --title "Marble $shown" --notes "$notes"
