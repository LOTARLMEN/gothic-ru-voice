"""Build the portable runtime from a clean local Silero environment."""
import hashlib, os, shutil, sys, urllib.request, zipfile
from pathlib import Path
here = Path(__file__).resolve().parent
os.chdir(here)
source = Path(sys.argv[1] if len(sys.argv)>1 else 'D:/SileroTTS')
out = Path('work/runtime')
out.mkdir(parents=True,exist_ok=True)
def fetch(url, path):
    if not Path(path).exists(): urllib.request.urlretrieve(url,path)
fetch('https://www.python.org/ftp/python/3.12.10/python-3.12.10-embed-amd64.zip','work/py.zip')
if hashlib.md5(Path('work/py.zip').read_bytes()).hexdigest()!='fe8ef205f2e9c3ba44d0cf9954e1abd3':
    raise ValueError('Unexpected CPython archive')
with zipfile.ZipFile('work/py.zip') as z: z.extractall(out)
(out/'python312._pth').write_text('python312.zip\n.\npackages\n',encoding='ascii')
fetch('https://raw.githubusercontent.com/snakers4/silero-models/master/LICENSE','work/SILERO-LICENSE.txt')
shutil.copy2('work/SILERO-LICENSE.txt',out)
(out/'SILERO.txt').write_text('Silero Models / Silero Team, v5_ru.pt (unmodified). CC BY-NC-SA 4.0\nhttps://github.com/snakers4/silero-models\nhttps://models.silero.ai/models/tts/ru/v5_ru.pt\nhttps://creativecommons.org/licenses/by-nc-sa/4.0/\n',encoding='utf8')
crt=sorted(Path('C:/Program Files (x86)/Microsoft Visual Studio/2022/BuildTools/VC/Redist/MSVC').glob('*/x64/Microsoft.VC*.CRT'))[-1]
for dll in crt.glob('*.dll'): shutil.copy2(dll,out)
shutil.copy2(source/'v5_ru.pt',out)
pkg=source/'.venv/Lib/site-packages'
for p in pkg.iterdir():
    if p.name.startswith('_') or p.suffix in ('.whl','.pth') or p.name=='isympy.py': continue
    dest=out/'packages'/p.name
    if p.is_dir():
        shutil.copytree(p,dest,dirs_exist_ok=True,ignore=shutil.ignore_patterns('__pycache__','*.pyc','*.lib','*.pdb','*.exe','*.pyi','include','*.h','*.hpp','*.a'))
    else: shutil.copy2(p,dest)
for name in ['reader_worker.py','pronunciation.py']:
    shutil.copy2(Path('../silero')/name,out)
shutil.copy2('check.py',out)
shutil.copy2('../silero/NaturalReader_Dictionary.ini','work')
