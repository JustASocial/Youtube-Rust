"""Build a narrow MV3 filter from a pinned, unmodified uBOL Chrome package."""
import json, zipfile, hashlib
from pathlib import Path
src = Path(__file__).parent
packages = src.parent/'desktop'/'packages'
crx = packages/'ddkjiahejlhfcafbddmgiahcphecmpfh.crx'
assert hashlib.sha256(crx.read_bytes()).hexdigest() == '20dfbe5ed712c41d0894a559b67fd03bd19afb004100f2f596c5d2e7a37b2ee0'
archive = zipfile.ZipFile(crx)
sites = ['youtube.com','youtube-nocookie.com','google.com']
ads = ['doubleclick.net','doubleclick.com','googlesyndication.com','googleadservices.com',
       'adservice.google.com','googleads.com','googletagservices.com','admob.com','ads.youtube.com']
rules = []
def add(condition):
    condition['initiatorDomains'] = sites
    if not any(r['condition']==condition for r in rules):
        rules.append(dict(id=len(rules)+1, priority=10, action=dict(type='block'), condition=condition))
for name in ['easylist','ublock-filters']:
    for rule in json.loads(archive.read('rulesets/main/'+name+'.json')):
        c = rule['condition']
        if rule['action']['type']!='block' or 'excludedInitiatorDomains' in c: continue
        if not set(c.get('initiatorDomains',sites)).intersection(sites): continue
        u = c.get('urlFilter','')
        if u.startswith(('||youtube.com/pagead/', '||youtube.com/youtubei/v1/player/ad_break',
                         '||youtube.com/get_video_info?*adunit','||google.com/pagead/')):
            add(c)
        if 'requestDomains' in c and not u:
            domains = sorted(set(c['requestDomains']).intersection(ads))
            if domains: add(dict(requestDomains=domains))
covered = set(d for r in rules for d in r['condition'].get('requestDomains',[]))
if set(ads)-covered: add(dict(requestDomains=sorted(set(ads)-covered)))
for u in ['||youtube.com/api/stats/ads','||youtube.com/ptracking?*ad_type=','||google.com/aclk?',
          '||google.com/pagead/','||youtube.com/get_midroll_info','||youtube.com/ad_data']:
    add(dict(urlFilter=u))
with zipfile.ZipFile(packages/'youtube-filter.zip','w',zipfile.ZIP_DEFLATED) as out:
    for name in ['manifest.json','shield.png','youtube.css','player.js','google.css','SOURCE.txt','build.py']:
        out.write(src/name,name)
    out.writestr('rules.json',json.dumps(rules,indent=2))
    out.writestr('LICENSE.txt',archive.read('LICENSE.txt'))
print(len(rules), 'network rules')

