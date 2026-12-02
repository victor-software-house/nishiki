#!/usr/bin/env bash
#MISE description="Format the TypeScript files in place"
set -euo pipefail
oxfmt --write '**/*.ts'
