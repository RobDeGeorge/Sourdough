#!/usr/bin/env python3
"""Splits a record into its parts with Demucs, on this computer: split.py <work folder>. Run it with the Python that has Demucs (README.md here).
Writes parts/<drums|bass|other|vocals|guitar|piano>.wav beside record.wav, as long as it and at the same place."""
import json, pathlib, sys
import numpy as np
import torch
from demucs.apply import apply_model
from demucs.pretrained import get_model
from scipy.io import wavfile
import julius

d = pathlib.Path(sys.argv[1])
(d / 'parts').mkdir(exist_ok=True)
rate, x = wavfile.read(d / 'record.wav')
x = torch.tensor(x.T.astype('f4').copy())
where = 'cuda' if torch.cuda.is_available() else 'cpu'
for name, wanted in (('htdemucs_ft', ('drums', 'bass', 'vocals', 'other')), ('htdemucs_6s', ('guitar', 'piano'))):
    m = get_model(name)
    y = julius.resample_frac(x, rate, m.samplerate)
    mean, std = y.mean(), y.std()
    # Shifted a few times and averaged: slower, and cleaner.
    out = apply_model(m, ((y - mean) / std)[None], device=where, shifts=4, overlap=0.5, split=True)[0] * std + mean
    out = julius.resample_frac(out.cpu(), m.samplerate, rate)
    for i, s in enumerate(m.sources):
        if s in wanted:
            v = out[i, :, :x.shape[1]].numpy()
            wavfile.write(d / 'parts' / f'{s}.wav', rate, v.T.astype('f4'))
            print(f'{s:8s} {20 * np.log10(np.sqrt((v ** 2).mean()) + 1e-9):6.1f} dB', flush=True)
