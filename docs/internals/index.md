# Internals

Reverse-engineering knowledge about the game: the memory offsets Dryverpunk reads and writes, and how to find new ones.

- [Memory layout](memory-layout.md) - Every game memory offset Dryverpunk reads, writes or has found, per struct, with what it means, how sure we are, where it came from and what not to write.
- [Memory scan](memory-scan.md) - How to find game state that scripts can't see (such as the transmission's gear) by recording memory around the player's car and ranking offsets against known values, then testing a candidate with a held write.
