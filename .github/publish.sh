#!/bin/bash
set -euo pipefail
[[ "$TAG" =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]]
version=$(python3 -c 'import tomllib;print(tomllib.load(open("Cargo.toml","rb"))["package"]["version"])')
test "v$version" = "$TAG"
repo=repos/T1WiLLi/ROSPlus
test "$(gh api "$repo/commits/main" --jq .sha)" = "$GITHUB_SHA"
draft=$(gh api "$repo/releases" --jq '.[] | select(.draft and .author.id==48188781) | [.id,.tag_name,.target_commitish] | @tsv' | awk -v tag="$TAG" -v sha="$GITHUB_SHA" '$2==tag&&$3==sha{print $1}')
[[ "$draft" =~ ^[0-9]+$ ]]
if git ls-remote --exit-code --tags origin "refs/tags/$TAG"; then echo "Tag already exists"; exit 1; fi
out=$(mktemp -d)
cp .github/release-signers "$out/signers"
export GH_REPO=T1WiLLi/ROSPlus
cd "$out"
assets=(ROSPlus.img.xz ROSPlus.rsp rsos.example.toml COMMIT SHA256SUMS SHA256SUMS.sig)
gh api "$repo/releases/$draft/assets" > inventory.json
test "$(jq length inventory.json)" = "${#assets[@]}"
for f in "${assets[@]}"; do
  id=$(jq -r --arg f "$f" '.[]|select(.name==$f)|.id' inventory.json)
  [[ "$id" =~ ^[0-9]+$ ]]
  gh api -H 'Accept: application/octet-stream' "$repo/releases/assets/$id" > "$f"
done
ssh-keygen -Y verify -I rosplus -f signers -n rosplus-public-v1 -s SHA256SUMS.sig < SHA256SUMS
sha256sum ROSPlus.img.xz ROSPlus.rsp rsos.example.toml COMMIT | cmp - SHA256SUMS
test "$(cat COMMIT)" = "$GITHUB_SHA"
xz -t ROSPlus.img.xz
head -c 4096 ROSPlus.rsp | tr -d '\000' > packet.sig
tail -c +4097 ROSPlus.rsp | ssh-keygen -Y verify -I rosplus -f signers -n rosplus-system-v1 -s packet.sig
python3 - "$version" <<'PY'
import json, sys
with open('ROSPlus.rsp','rb') as f:
    f.seek(4096)
    manifest=json.loads(f.readline())
    assert manifest['version']==sys.argv[1]
    assert manifest['files'][0]['name']=='rsp'
    assert f.read(4)==b'\x7fELF'
PY
gh api "$repo/releases/$draft/assets" --jq 'map([.id,.name,.size,.updated_at])' | jq -c . > after
jq -c 'map([.id,.name,.size,.updated_at])' inventory.json | cmp - after
test "$(gh api "$repo/commits/main" --jq .sha)" = "$GITHUB_SHA"
gh api -X PATCH "$repo/releases/$draft" -F draft=false -F prerelease=false -f make_latest=true --jq .html_url
