#!/usr/bin/env bash
#MISE description="NISHIKI_SOURCES holds every file the oracle pins, as the mirror's manifest says"
set -euo pipefail

bun run oracle/sources.ts check \
  "${NISHIKI_SOURCES:?set NISHIKI_SOURCES to a checkout of victor-software-house/nishiki-sources}"
