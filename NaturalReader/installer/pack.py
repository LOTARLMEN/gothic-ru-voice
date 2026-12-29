import json,sys,os,zipfile,subprocess,shutil
from pathlib import Path
os.chdir(Path(__file__).resolve().parent)
if '--bundle' in sys.argv:
    runtime=Path('work/runtime')
    notices=runtime/'notices'
    notices.mkdir(exist_ok=True)
    metadata=json.loads(subprocess.check_output(['cargo','metadata','--locked','--format-version','1','--filter-platform','x86_64-pc-windows-msvc']))
    with (notices/'components.txt').open('w',encoding='utf8') as out:
        for lib in metadata['packages']:
            if lib['name']=='natural-reader-setup':continue
            base=Path(lib['manifest_path']).parent
            name=lib['name']+'-'+lib['version']
            print(name, lib['license'],lib.get('repository'),file=out)
            if lib['name'].startswith('rune'):continue
            for pattern in ['LICENSE*','NOTICE*','COPYING*']:
                for p in base.glob(pattern):
                    if p.is_file():shutil.copy2(p,notices/(name+'-'+p.name))
        rune=next(x for x in metadata['packages'] if x['name']=='rune')
        shutil.copy2(Path(rune['manifest_path']).parents[2]/'LICENSE',notices/'Rune-LICENSE')
    with zipfile.ZipFile('work/data.zip','w',zipfile.ZIP_DEFLATED,compresslevel=3,strict_timestamps=False) as z:
        for p in runtime.rglob('*'):
            if p.is_file() and p.suffix not in ('.log','.pyc') and 'temp' not in p.relative_to(runtime).parts:
                z.write(p,p.relative_to('work'))
        z.write('../silero/NaturalReader_Dictionary.ini','NaturalReader_Dictionary.ini')
        for name in ('NaturalReader.dll','NATURALREADER.D'):
            z.write(Path('../Plugin/System/Autorun')/name,name)
if '--setup' in sys.argv or '--patch' in sys.argv:
    target=Path('../releases/NaturalReader_Setup.exe')
    target.parent.mkdir(exist_ok=True)
    with zipfile.ZipFile(target.with_name('NaturalReader-Update.zip'),'w',zipfile.ZIP_DEFLATED) as patch:
        for name in ('NaturalReader.dll','NATURALREADER.D'):
            patch.write(Path('../Plugin/System/Autorun')/name,name)
if '--setup' in sys.argv:
    shutil.copyfile('target/release/natural-reader-setup.exe',target.with_name('NaturalReader.exe'))
    with target.open('wb') as out:
        for p in ['target/release/natural-reader-setup.exe','work/data.zip']:
            with open(p,'rb') as f:shutil.copyfileobj(f,out)
    print(target,target.stat().st_size)
