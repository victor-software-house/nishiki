#!/usr/bin/env bash
#MISE description="Launch the live Effect UI Ghostty streaming lab"
set -euo pipefail
bun web/serve.ts "$@"
