from __future__ import annotations
import asyncio
from dataclasses import dataclass

@dataclass(frozen=True, slots=True)
class TokenSpan:
    start: int
    end: int
    scope: str

async def highlight_stream(chunks: list[str]) -> list[TokenSpan]:
    """Simulates incremental token emission over an async stream."""
    spans: list[TokenSpan] = []
    offset = 0
    for idx, chunk in enumerate(chunks, start=1):
        await asyncio.sleep(0)
        end = offset + len(chunk)
        spans.append(TokenSpan(offset, end, f"meta.chunk.{idx}"))
        offset = end
    return spans
