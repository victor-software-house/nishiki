#!/usr/bin/env bash
#MISE description="TypeScript formatting check"
# oxfmt reads .oxfmtrc.json, which skips data files such as bench/corpus/ and oracle/inputs/.
set -euo pipefail
oxfmt --check '**/*.ts'
