"""Razer-Chroma-Studio-Effekte (.ChromaEffects, XML) -> Magic-Keys-Animation (LAYERS + Engine).
Nur die Zellen EINER Tastatur werden genommen (Huntsman V2 Analog = Standard-Chroma-Raster 6x22), damit Formen stimmen.
Jede Region einer Chroma-Ebene wird eine eigene Ebene (eigene Tasten, Richtung, Tempo)."""
import xml.etree.ElementTree as ET, re, sys, json, os

# Aufruf: python tools/chroma_import.py <Ordner mit entpackten .ChromaEffects (je Effekt ein Unterordner)> [-v] [-n] [Filter]
SC = (sys.argv[1].replace(os.sep, '/').rstrip('/') + '/') if len(sys.argv) > 1 and os.path.isdir(sys.argv[1]) else './ce/'
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__))).replace(os.sep, '/') + '/'
src = open(ROOT + "src/layout.rs", encoding='utf-8').read()
body = re.search(r'const RAZER_DEF: &str = "(.*?)";', src, re.S).group(1).replace('\\\n', ' ').replace('\\\\', '\\')
rc2id = {}
for t in [x for x in body.split() if '=' in x]:
    i, v = t.rsplit('=', 1); r, c = v.split(','); rc2id[(int(r), int(c))] = i
ALL = set(rc2id.values())
VERBOSE = '-v' in sys.argv

def col(rz):
    if rz.findtext('IsBlank') == 'true': return [0, 0, 0, 0]
    g = lambda n, d=0: int(rz.findtext(n) or d)
    return [g('Red'), g('Green'), g('Blue'), g('Alpha', 255) * 100 // 255]

def lua(v):
    if isinstance(v, bool): return 'true' if v else 'false'
    if isinstance(v, (int, float)): return repr(round(v, 3)) if isinstance(v, float) else repr(v)
    if isinstance(v, str): return json.dumps(v, ensure_ascii=False)
    if isinstance(v, list): return '{' + ','.join(lua(x) for x in v) + '}'
    if isinstance(v, dict): return '{' + ', '.join(f'{k}={lua(x)}' for k, x in v.items()) + '}'

def cells_of(rg):
    """Zellen der Referenz-Tastatur (V2 Analog bevorzugt; sonst Huntsman Pro; sonst Elite eine Zeile hoeher)."""
    by = {}
    for it in rg.find('Cells'):
        if it.find('Key/Device/Type').text != '2': continue
        n = it.findtext('Key/Device/Name').upper()
        s = by.setdefault(n, set())
        for c in it.find('Value')[0]: s.add((int(c.findtext('Row')), int(c.findtext('Col'))))
    # Chroma-Studio-Raster je Geraet -> Standard-Raster 6x22: V2 Analog/Pro eine Spalte versetzt, Elite zusaetzlich eine Zeile
    for name, dr, dc in (('RAZER HUNTSMAN V2 ANALOG', 0, -1), ('RAZER HUNTSMAN PRO', 0, -1), ('RAZER HUNTSMAN ELITE', -1, -1)):
        if name in by: return {(r + dr, c + dc) for r, c in by[name]}, name
    return set(), None

def grid(ids):
    inv = {v: k for k, v in rc2id.items()}
    pts = {inv[i] for i in ids}
    return '\n'.join('      ' + ''.join('#' if (r, c) in pts else ('.' if (r, c) in rc2id else ' ') for c in range(22)) for r in range(6))

def convert(f):
    r = ET.parse(SC + f).getroot(); layers = []; seen = set(); notes = []
    for L in r.find('EffectLayers'):
        if L.findtext('Visible') == 'false': continue
        fx = L.findtext('Effect'); lname = L.findtext('Name') or fx
        regs = [(rg, *cells_of(rg)) for rg in L.find('Regions')]
        # neuere Dateien haben je Geraet eigene Regionen: gibt es welche fuer die V2 Analog, nur diese nehmen (sonst doppelt)
        if any(dv == 'RAZER HUNTSMAN V2 ANALOG' for _, _, dv in regs): regs = [x for x in regs if x[2] == 'RAZER HUNTSMAN V2 ANALOG']
        for rg, cells, dev in regs:
            d = {c.tag: (c.text or '').strip() for c in rg if len(c) == 0}
            ids = sorted({rc2id[x] for x in cells if x in rc2id})
            if not ids: continue
            if fx == 'ambient': notes.append(f'{lname}: Bildschirmfarben (Ambient) - nicht uebernommen'); continue
            if fx not in ('static', 'breathing', 'spectrum', 'wave', 'colorwheel', 'reactive', 'ripple', 'starlight', 'audiometer'):
                notes.append(f'{lname}: Effekt {fx} unbekannt'); continue
            cols = [col(c) for c in rg.find('Colors')]
            stops = [int(c.text) for c in rg.find('Stops')] if rg.find('Stops') is not None else []
            start = d.get('Start', 'auto').lower(); end = d.get('End', 'never').lower()
            o = {'fx': fx, 'alpha': int(L.findtext('Alpha') or 100) / 100}
            if end == 'onselectedkeypress' and start == 'onselectedkeypress':
                # an/aus per Taste (z. B. Feststell-Anzeige) -> Ereignis-Ebene "Taste schaltet an/aus"
                c = next((x for x in cols if x[3] > 0 and max(x[:3]) > 0), [255, 255, 255, 100])
                o = {'fx': 'event', 'alpha': o['alpha'], 'start': 'onselectedkeypress', 'trigger': 'toggle', 'target': 'self', 'mode': 'solid', 'cols': [c], 'keys': ids}
                layers.append((lname, o))
                if VERBOSE: print(f'   {lname!r} -> Ereignis an/aus {ids}')
                continue
            o['start'] = start
            o['angle'] = int(d.get('Angle', 90)); o['speed'] = int(d.get('Speed', 5)); o['width'] = int(d.get('Width', 100))
            o['split'] = d.get('Split') == 'true'
            if 'Duration' in d and d['Duration']: o['dur'] = d['Duration']
            if 'Density' in d and d['Density']: o['density'] = int(d['Density'])
            if 'BoostLevel' in d and d['BoostLevel']: o['boost'] = float(d['BoostLevel'])
            if start != 'auto' and end.startswith('after') and fx not in ('reactive', 'ripple'): o['once'] = True
            if fx == 'wave' and start == 'auto' and int(d.get('Pause') or 0) > 0: o['pause'] = int(d['Pause'])
            o['cols'] = cols
            if stops and len(stops) == len(cols): o['stops'] = [s / 100 for s in stops]
            ce = rg.find('Center')
            if fx == 'colorwheel' and ce is not None and ce.findtext('px'):
                o['cx'] = int(ce.findtext('px')) / 100; o['cy'] = int(ce.findtext('py')) / 100
            if len(ids) >= 0.9 * len(ALL): o['bg'] = True
            else: o['keys'] = ids; o['fit'] = True
            key = lua(o)
            if key in seen: continue
            seen.add(key); layers.append((lname, o))
            if VERBOSE: print(f'   {lname!r} {fx} start={start} end={end} n={len(ids)} cols={cols[:4]}\n' + (grid(ids) if len(ids) < len(ALL) * 0.9 else '      (alle)'))
    return r.findtext('Name'), layers, notes

ENGINE = open(ROOT + "scripts/engine.lua.txt", encoding='utf-8').read().replace('\r\n', '\n')
JOBS = [
 ('06_clix_mini.lua', 'clix/6fac9a23-53c8-47f4-b8c7-4f8628cd7cb3.xml', 'Clix Mini', 'Clix Mini V2 (UnrealHero) – Razer-Chroma-Effekt, umgesetzt für Magic Keys.'),
 ('07_aurora_borealis.lua', 'aurora/61a54143-cca8-46dd-a9d7-808e5d73cbdb.xml', 'Aurora Borealis', 'Aurora Borealis (UnrealHero) – Nordlicht-Wellen, Razer-Chroma-Effekt umgesetzt.'),
 ('08_ambient_dream.lua', 'ambient/9254d23f-42f6-4805-be67-c8da37b70251.xml', 'Ambient Dream', 'Ambient Dream (UnrealHero) – Razer-Chroma-Effekt umgesetzt (ohne Bildschirmfarben).'),
 ('09_butterfly_nebula.lua', 'butterfly/7c407916-5353-4c91-a31f-0c341380db13.xml', 'Butterfly Nebula', 'Butterfly Nebula (UnrealHero) – Razer-Chroma-Effekt umgesetzt.'),
 ('10_heart_on_press.lua', 'heart/fed51c87-a12b-428e-a8c8-5109e91872f0.xml', 'Heart on Press', 'Heart on Press (UnrealHero) – Farbverlauf im Hintergrund, bei Tastendruck erscheint ein Herz.'),
 ('11_electricity.lua', 'electricity/de7c3392-8181-4814-a833-0794ae4ca569.xml', 'Electricity', 'Electricity (UnrealHero) – Blitze und Ringe beim Tippen, Hintergrund reagiert auf Musik.'),
 ('12_diamond_thing.lua', 'diamond/ad9689b6-6f8e-4846-8601-8b9948396470.xml', 'Diamond Thing', 'Diamond Thing (UnrealHero) – gespiegelte Farbwellen in Rautenform.'),
 ('13_cherry_blossom.lua', 'cherry/8a3fbcc3-1987-4701-a007-648060005680.xml', 'Cherry Blossom', 'Cherry Blossom (UnrealHero) – Kirschblüten am Ast, fallende Blüten, Musik-Pegel.'),
 ('14_batman.lua', 'batman/37e0a90f-8acc-4c4a-a4de-4538d45bb0b9.xml', 'Batman', 'Batman (UnrealHero) – Fledermaus-Logo, kreisender Suchscheinwerfer, Musik-Pegel.'),
 ('15_matrix.lua', 'matrix/605307c3-96a3-4979-87f4-8925488c8d5f.xml', 'Matrix', 'Matrix 2.0 (UnrealHero) – fallender grüner Code, orange Wellen beim Tippen, Musik-Pegel.'),
 ('16_lightning_strike.lua', 'lightning/fa7be211-db79-4dc2-8698-168bbba1b224.xml', 'Lightning Strike', 'Lightning Strike (UnrealHero) – Blitze zucken über die Tastatur, dazu funkelnde Sterne.'),
]
only = [a for a in sys.argv[1:] if not a.startswith('-') and not os.path.isdir(a)]
for fn, f, title, desc in JOBS:
    if only and not any(o in fn for o in only): continue
    nm, layers, notes = convert(f)
    print(fn, nm, len(layers), 'Ebenen', notes)
    head = f"-- {title}: {desc}\n-- Aus Razer Chroma Studio übernommen. Formen sind für eine Volltastatur entworfen und werden auf kleinere Tastaturen übertragen.\n"
    if any(o['fx'] == 'audiometer' for _, o in layers): head += "-- Audio-Pegel: echter Pegel dessen, was Windows gerade abspielt (Stille = aus).\n"
    for n in notes: head += f"-- Nicht übernommen: {n}\n"
    head += "local LAYERS = {\n" + ',\n'.join(f'  -- {n}\n  ' + lua(o) for n, o in layers) + '\n}\n\n'
    if '-n' not in sys.argv: open(ROOT + 'scripts/' + fn, 'w', encoding='utf-8', newline='\n').write(head + ENGINE)
