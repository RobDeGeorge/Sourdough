# Where our sounds have their ideas from

Papers' ideas and formulas may be used, with credit here and beside the code. Other people's code only under a licence that fits ours; no
recordings, no trained models. Look a paper up before leaning on it.

## Used
- Kees van den Doel, "Physically based models for liquid sounds", 2005: how a bubble rings and dies (`vendor/nature-sound/src/maker.rs`).
- Bill Gardner, Keith Martin, "HRTF Measurements of a KEMAR Dummy-Head Microphone", MIT Media Lab, 1994: what a head does to sound (`vendor/nature-sound/src/ears.rs`).

The way we make these was described by others first:
- Jean-Marc Jot, Antoine Chaigne, "Digital delay networks for designing artificial reverberators", AES 1991: the tail of a room (`route.rs`).
- H. S. Ribner, D. Roy, "Acoustics of thunder: A quasilinear model for tortuous lightning", JASA 72, 1982: thunder from every piece of the bolt (`src/ui/thunder.rs`).

## Meant to be used next
- Kees van den Doel, Paul Kry, Dinesh Pai, "FoleyAutomatic", 2001; James O'Brien, Chen Shen, Christine Gatchalian, "Synthesizing sounds from rigid-body simulations", 2002: things that ring, scrape and roll.
- Changxi Zheng, Doug James, "Rigid-body fracture sound with precomputed soundbanks", 2010: shards by their size.
- Perry Cook, "Modeling Bill's Gait", 2002: heel, toe and gait.

## Hands off
Patents were seen near these on 31 December 2026. Nobody searched for others, and nobody here can judge how far they reach. Do not build them:
- Parametric wave field coding (Nikunj Raghuvanshi, John Snyder, 2014): US9510125.
- Sound propagation for many sources with rays from the listener and bundled sources (Carl Schissler, Dinesh Manocha): US9977644.

Ringing things (`src/rings.rs`, `src/ui/rings.rs`): the way of van den Doel, Kry and Pai, "FoleyAutomatic" (SIGGRAPH 2001), and O'Brien, Shen and Gatchalian, "Synthesizing sounds from rigid-body simulations" (SCA 2002). Ideas only; the code and the tones are our own.
