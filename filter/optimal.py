"""Build a static, site-scoped MV3 profile from the pinned uBO Lite package.

Use the upstream scriptlet loader in both JS worlds. Keep only the dispatch
tables for the target sites, with their original function and argument numbers.
The resulting extension needs no long-lived service worker.
"""
import json
import re

SITES = ['youtube.com', 'youtube-nocookie.com', 'www.google.com']
LISTS = ['ublock-filters', 'easylist', 'easyprivacy', 'pgl', 'ublock-badware', 'urlhaus-full']


def belongs(host, site):
    return host == site or host.endswith('.' + site)


def site_rules(archive):
    for name in LISTS:
        for rule in json.loads(archive.read('rulesets/main/' + name + '.json')):
            if rule['action']['type'] not in ('block', 'allow'):
                continue
            c = rule['condition']
            scope = set()
            for h in c.get('initiatorDomains', SITES):
                for site in SITES:
                    if belongs(h, site):
                        scope.add(h)
                    elif belongs(site, h):
                        scope.add(site)
            excluded = c.get('excludedInitiatorDomains', [])
            scope = [s for s in scope if not any(belongs(s, h) for h in excluded)]
            if not scope:
                continue
            c['initiatorDomains'] = sorted(scope)
            yield rule


def site_css(archive, hostname):
    selectors = set()
    for name in LISTS:
        path = f'rulesets/scripting/specific/{name}.json'
        if path not in archive.namelist():
            continue
        data = json.loads(archive.read(path))
        names = {hostname}
        if hostname == 'www.google.com':
            names.add('www.google.*')
        indices = set()
        for i, host in enumerate(data['hostnames']):
            if host in names:
                ref = data['selectorListRefs'][i]
                indices.update(map(int, data['selectorLists'][ref].split(',')))
        for index in indices:
            if index < 0 or ~index in indices:
                continue
            selector = data['selectors'][index]
            if not selector.startswith('{'):
                selectors.add(selector)
    return '\n'.join(f'{s} {{display:none!important}}' for s in sorted(selectors))


def scriptlets(archive, world):
    folder = 'rulesets/scripting/scriptlet/' + world + '/'
    source = archive.read(folder + 'ublock-filters.js').decode()
    def entry(key):
        pattern = r'const ' + key + r' = /\* \d+ \*/ '
        start = re.search(pattern, source).end()
        data, end = json.JSONDecoder().raw_decode(source, start)
        return start, end, data

    names = entry('scriptletHostnames')[2]
    refs = entry('arglistRefs')[2]
    lists = entry('arglists')[2]
    args = entry('args')[2]
    assert len(names) == len(refs)
    keep = [i for i, host in enumerate(names)
            if any(belongs(host, site) for site in SITES) or host == 'www.google.*']
    assert 'www.youtube.com' in [names[i] for i in keep]
    # Positive refs execute a rule. The bitwise complement marks an exception.
    used = {n for i in keep for n in map(int, refs[i].split(',')) if n > 0}
    needed = {int(a) for n in used for a in lists[n].split(',')[1:]}
    replacement = {
        'scriptletHostnames': [names[i] for i in keep],
        'arglistRefs': [refs[i] for i in keep],
        'arglists': [v if i in used else '' for i, v in enumerate(lists[:max(used)+1])],
        'args': [v if i in needed else '' for i, v in enumerate(args[:max(needed)+1])],
        'scriptletFromRegexes': []
    }
    for key, values in replacement.items():
        start, end, _ = entry(key)
        source = source[:start] + json.dumps(values, separators=(',', ':')) + source[end:]
    print(world, len(used), 'site scriptlets')
    return '\n'.join((archive.read(folder + 'scriptlet-begin.js').decode(), source,
                      archive.read(folder + 'scriptlet-end.js').decode()))

