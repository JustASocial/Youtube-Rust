"""Build a narrow MV3 filter from a pinned, unmodified uBOL Chrome package."""
import json, zipfile, hashlib
from pathlib import Path
from optimal import SITES, scriptlets, site_rules, site_css
src = Path(__file__).parent
packages = src.parent/'desktop'/'packages'
crx = packages/'ddkjiahejlhfcafbddmgiahcphecmpfh.crx'
assert hashlib.sha256(crx.read_bytes()).hexdigest() == '20dfbe5ed712c41d0894a559b67fd03bd19afb004100f2f596c5d2e7a37b2ee0'
archive = zipfile.ZipFile(crx)
sites = SITES
ads = ['doubleclick.net','doubleclick.com','googlesyndication.com','googleadservices.com',
       'adservice.google.com','googleads.com','googletagservices.com','admob.com','ads.youtube.com',
       'googleadapis.com','googleadsserving.cn','adtrafficquality.google','adservice.google.co.uk',
       'adservice.google.de','adservice.google.fr','adservice.google.ru','adservice.google.com.ua']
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
          '||google.com/pagead/','||youtube.com/get_midroll_info','||youtube.com/ad_data',
          '||youtube.com/api/stats/qoe?*adformat=', '||youtube.com/api/stats/atr?*ad_type=',
          '||youtube.com/youtubei/v1/player/ad_','||youtube.com/youtubei/v1/ad_',
          '||youtube.com/youtubei/v1/get_ad_','||youtube.com/youtubei/v1/log_interaction?*ad_id=',
          '||youtube.com/ptracking?*adformat=','||youtube.com/get_video_info?*adformat=',
          '||youtube.com/ads/','||youtube.com/ad_break','||youtube.com/get_ad_info',
          '||youtube.com/youtubei/v1/reel/ad_','||youtube.com/youtubei/v1/ads/',
          '||youtube-nocookie.com/pagead/','||youtube-nocookie.com/youtubei/v1/player/ad_',
          '||google.com/ads/measurement/','||google.com/ads/ga-audiences',
          '||google.com/ads/conversion/','||google.com/ads/remarketing/',
          '||imasdk.googleapis.com/js/sdkloader/ima3','||pagead2.google.com/']:
    add(dict(urlFilter=u))
seen = {json.dumps([r['condition'], r['action']],sort_keys=True) for r in rules}
for rule in site_rules(archive):
    fingerprint = json.dumps([rule['condition'],rule['action']],sort_keys=True)
    if fingerprint in seen:
        continue
    seen.add(fingerprint)
    rule['id'] = len(rules)+1
    rules.append(rule)
with zipfile.ZipFile(packages/'youtube-filter.zip','w',zipfile.ZIP_DEFLATED) as out:
    for name in ['manifest.json','shield.png','youtube.css','fallback.js','google.css','SOURCE.txt','build.py','optimal.py']:
        out.write(src/name,name)
    for world in ['main','isolated']:
        out.writestr('optimal-'+world+'.js',scriptlets(archive,world))
    for site in ('youtube.com','www.youtube.com','m.youtube.com','www.google.com'):
        out.writestr(site+'.css',site_css(archive,site))
    for name in ['feed.js','player.js']:
        out.write(src/name,'source/'+name)
    out.writestr('player.js','(() => {\n'+(src/'feed.js').read_text('utf8')+'\n'+(src/'player.js').read_text('utf8')+'\n})();')
    out.writestr('rules.json',json.dumps(rules,separators=(',',':')))
    out.writestr('LICENSE.txt',archive.read('LICENSE.txt'))
print(len(rules), 'network rules')

