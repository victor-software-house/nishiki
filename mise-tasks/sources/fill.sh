#!/usr/bin/env bash
#MISE description="Fetch pinned oracle files into NISHIKI_SOURCES"
set -euo pipefail

bun run oracle/sources.ts fill \
  "${NISHIKI_SOURCES:?set NISHIKI_SOURCES to a checkout of victor-software-house/nishiki-sources}"
