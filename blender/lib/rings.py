"""How many rings of the base mesh lie between a point and the edge of the mouth or of an eye: whatever the face,
the red of the lips ends at the same ring, and lashes grow from the same one."""

from collections import Counter, defaultdict

import numpy as np


def island(faces, maps, start):
    """The faces that hang together in the picture map with the one at `start`."""
    at = defaultdict(list)
    for k, m in enumerate(maps):
        for i in m:
            at[i].append(k)
    seen, todo = {start}, [start]
    while todo:
        for i in maps[todo.pop()]:
            for k in at[i]:
                if k not in seen:
                    seen.add(k)
                    todo.append(k)
    return sorted(seen)


def loops(faces, maps):
    """The holes in it and its rim, as lists of points in order."""
    edges, ends = Counter(), {}
    for f, m in zip(faces, maps):
        for i in range(len(f)):
            j = (i + 1) % len(f)
            key = frozenset((m[i], m[j]))
            edges[key] += 1
            ends[key] = (m[i], m[j])
    turn = {}
    for key, n in edges.items():
        if n == 1:
            a, b = ends[key]
            turn[a] = b
    point = {i: p for f, m in zip(faces, maps) for p, i in zip(f, m)}
    out = []
    while turn:
        a, b = turn.popitem()
        ring = [a]
        while b in turn:
            ring.append(b)
            b = turn.pop(b)
        out.append([point[i] for i in ring])
    return sorted(out, key=len, reverse=True)


def rings(faces, start, count):
    """{point: how many edges from `start`}, over all points as an array; far ones get 99."""
    near = defaultdict(set)
    for f in faces:
        for i in range(len(f)):
            j = (i + 1) % len(f)
            near[f[i]].add(f[j])
            near[f[j]].add(f[i])
    far = np.full(count, 99.0)
    far[list(start)] = 0
    todo = list(start)
    while todo:
        later = []
        for p in todo:
            for q in near[p]:
                if far[q] > far[p] + 1:
                    far[q] = far[p] + 1
                    later.append(q)
        todo = later
    return far
