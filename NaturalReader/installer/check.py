import sys
from pathlib import Path
import torch
from pronunciation import mark_stress
from reader_worker import adjust_tempo, ROOT
assert Path(sys.executable).parent == ROOT
assert Path(torch.__file__).is_relative_to(ROOT)
torch.set_num_threads(3)
model = torch.package.PackageImporter((ROOT/'v5_ru.pt').open('rb')).load_pickle('tts_models','model')
with torch.inference_mode():
    for voice in ('aidar','eugene'):
        signal=model.apply_tts(text=mark_stress('В порт пришёл корабль.'),speaker=voice,sample_rate=24000)
        audio=adjust_tempo(signal.numpy(), 2)
        assert len(audio)>2400 and abs(audio).max()>.001
        print(voice,len(audio))
