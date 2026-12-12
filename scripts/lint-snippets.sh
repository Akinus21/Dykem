#!/bin/sh
# Lint a snippets.toml with the AF plugin's af-helper, if a checkout
# of noctalia-af is available (sibling directory or $AF_HELPER).
# Skips cleanly when it isn't — the lint is advisory in this repo;
# af-helper's own repo is where the format is enforced.
set -eu
FILE="${1:-snippets.toml}"
[ -f "$FILE" ] || { echo "no $FILE, nothing to lint"; exit 0; }
HELPER="${AF_HELPER:-$HOME/workspace/noctalia-af/helper/target/debug/af-helper}"
if [ -x "$HELPER" ]; then
  "$HELPER" lint --file "$FILE"
else
  echo "af-helper not found ($HELPER); skipping snippets lint"
fi
