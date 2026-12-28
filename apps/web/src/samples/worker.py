from __future__ import annotations

import asyncio
from dataclasses import dataclass


@dataclass(frozen=True, slots=True)
class Span:
    start: int
    end: int
    scope: str


async def spans(chunks: list[str]) -> list[Span]:
    """Emits one span for each chunk as it arrives."""
    out: list[Span] = []
    offset = 0
    for i, chunk in enumerate(chunks, start=1):
        await asyncio.sleep(0)
        end = offset + len(chunk)
        out.append(Span(offset, end, f"meta.chunk.{i}"))
        offset = end
    return out
