#!/usr/bin/env bash
# Stage a self-contained Hugging Face Docker Space repository under dist/hf-space/
# Ready to `cd dist/hf-space && git init && git remote add hf https://huggingface.co/spaces/<user>/aos-verifier && git push hf main`
set -euo pipefail

OUT="${1:-dist/hf-space}"
rm -rf "$OUT"
mkdir -p "$OUT"

cp hf_space/README.md "$OUT/README.md"
cp hf_space/Dockerfile "$OUT/Dockerfile"
cp hf_space/app.py "$OUT/app.py"
cp -R hf_space/static "$OUT/static"
cp Cargo.toml Cargo.lock "$OUT/"
cp -R crates "$OUT/crates"

echo "Staged self-contained Hugging Face Space at: $OUT"
ls -la "$OUT"
echo ""
echo "Deploy to Hugging Face Spaces:"
echo "  1. Create a Docker Space at https://huggingface.co/new-space (SDK: Docker)"
echo "  2. cd $OUT && git init -b main && git add . && git commit -m 'Deploy AOS Live Verifier'"
echo "  3. git remote add space https://huggingface.co/spaces/<your-handle>/aos-verifier"
echo "  4. git push space main --force"
