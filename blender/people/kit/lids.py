"""Eyelids for the bones: where each eyeball turns, about which axis a lid turns, how far until shut, and how much of it each point follows.
The makers' own closing movement says who follows; the way is a turn about the middle of the eyeball, so a lid slides over the eye and not through it.
   lids(P, N, F, D, eyes) -> {"middle", "axis", "shut" (degrees), "upper": weights, "lower": weights} for left (x < 0) and right"""
import numpy as np
def ball(E):
    """Middle and radius of the eyeball: a sphere through the white, the cornea left out."""
    keep = np.ones(len(E), bool)
    for _ in range(8):
        A = np.c_[2 * E[keep], np.ones(keep.sum())]; s = np.linalg.lstsq(A, (E[keep] ** 2).sum(1), rcond=None)[0]; c = s[:3]; r = np.sqrt(s[3] + c @ c); off = np.linalg.norm(E - c, axis=1) - r; keep = np.abs(off) < max(.0002, 1.5 * np.abs(off[keep]).mean())
    return c, r
def turned(X, c, axis, deg):
    """X turned about an axis through c, each point by its own angle (deg one number, or one per point)."""
    Y = X - c; a = np.radians(deg) * np.ones(len(X)); co, si = np.cos(a)[:, None], np.sin(a)[:, None]; return c + Y * co + np.cross(axis, Y) * si + axis * (Y @ axis)[:, None] * (1 - co)
def bent(X, c, axis, deg, w):
    """As the game does it: the bone turns by deg, each point goes that share of the straight way."""
    return X + (turned(X, c, axis, deg) - X) * w[:, None]
def lids(X, D, eyes):
    out = {}
    for s, E in eyes.items():
        side = -1 if s == "l" else 1; c, r = ball(E); k = (np.linalg.norm(D, axis=1) > 5e-5) & (X[:, 0] * side > 0) & (np.linalg.norm(X - c, axis=1) < .05);   # the makers' movement shifts hips and hands by a hair as well
        Y = X[k] - c; Z = Y + D[k]
        flat = np.array((1., 0, 0)); ang = lambda v: np.degrees(np.arctan2(v[:, 1], -v[:, 2])); by = ang(Y) - ang(Z); shut = np.percentile(by, 99.5)   # about x: looking down is plus
        full = turned(X[k], c, flat, -shut) - X[k]; w = np.clip((D[k] * full).sum(1) / np.maximum((full ** 2).sum(1), 1e-12), 0, 1); W = np.zeros(len(X)); W[k] = w
        out[s] = dict(middle=c, radius=r, axis=flat, shut=-shut, upper=W, moves=k)
    return out
