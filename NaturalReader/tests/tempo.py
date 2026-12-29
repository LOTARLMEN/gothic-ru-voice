from pathlib import Path
import numpy as np
import sys
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'silero'))
from reader_worker import adjust_tempo, RATE
for freq in (110,210):
    tone=np.sin(np.arange(RATE*2)*2*np.pi*freq/RATE).astype('float32')
    for r in range(-10,11):
        y=adjust_tempo(tone,r)
        speed = 1 + r * (0.10 if r > 0 else 0.04)
        assert len(y) == round(len(tone) / speed)
        peak=np.abs(np.fft.rfft(y)).argmax()*RATE/len(y)
        assert abs(peak-freq)<2,(freq,r,peak)
