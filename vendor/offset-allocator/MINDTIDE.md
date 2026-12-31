offset-allocator 0.2.0 as published on crates.io (MIT), without its tests, and with one change in `src/lib.rs`:
the nodes are made when they are first wanted, and no longer all 131072 of them at the start.

The engine makes such a table for every block of shapes on the graphics card, 4.2 MB each. Our blocks are small, 16 MB
(`src/world/blocks.rs`), so there are some 200 of them, and the empty tables took 800 MB of main memory (30 December 2026).
Which node is handed out when is the same as before. Compared with the original on 30 December 2026, side by side: 9.3 million
random steps (taking, giving back, starting afresh; six table and block sizes with six seeds each, small tables until they were
full). After every step the place, the node's number, the free space and the largest gap were equal, and both refused the same.
