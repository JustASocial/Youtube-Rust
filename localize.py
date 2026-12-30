from pathlib import Path
import re
root=Path(__file__).parent
terms=dict(line.split('|',1) for line in (root/'ui.tsv').read_text('utf-8').splitlines() if line)
pattern=re.compile('|'.join(re.escape(s) for s in sorted(terms,key=len,reverse=True)))
for file in ['panel.js','setup.js','index.html','setup.html']:
    src=root/'ui'/file
    text=pattern.sub(lambda m:terms[m[0]],src.read_text('utf-8'))
    text=text.replace('lang="ru"','lang="en"').replace('src="panel.js"','src="panel.en.js"').replace('src="setup.js"','src="setup.en.js"')
    missing=re.findall('[А-Яа-яЁё]+',text)
    if missing: raise ValueError((file,missing))
    dest=src.with_name(src.stem+'.en'+src.suffix)
    if not dest.exists() or dest.read_text('utf-8')!=text:
        dest.write_text(text,'utf-8')

