"""Renders re/rtti_inventory.tsv (from RttiInventory.java) as docs/class-inventory.md, grouped by engine area.
usage: python -I tools/re/make_class_inventory.py <re dir> <docs dir>"""
import csv
import os
import sys

re_dir, docs_dir = sys.argv[1], sys.argv[2]
rows = list(csv.DictReader(open(os.path.join(re_dir, 'rtti_inventory.tsv'), encoding='utf-8'), delimiter='\t'))

GROUPS = [
    ('Script commands (`ADV::*`)', lambda c: c.startswith('shin::ADV::')),
    ('Layers and layer loaders', lambda c: 'Layer' in c and 'MessageLayer' not in c),
    ('Transitions (wipers)', lambda c: 'Wiper' in c),
    ('Message window and text', lambda c: 'Message' in c or 'TextLayouter' in c or 'TextParser' in c),
    ('Menus and modes', lambda c: any(k in c for k in ('Mode', 'Menu', 'Title', 'Save', 'Load', 'Select', 'Viewer',
                                                      'FirstBoot', 'Browser'))),
    ('Audio and video', lambda c: any(k in c for k in ('Audio', 'Sound', 'BGM', 'Voice', 'Movie'))),
    ('Data, files and assets', lambda c: any(k in c for k in ('Data', 'File', 'Media', 'Asset', 'TXA', 'Font',
                                                              'Texture', 'DepthStencil'))),
    ('Everything else', lambda c: True),
]

placed, sections = set(), []
for title, match in GROUPS:
    members = [r for r in rows if r['class'] not in placed and match(r['class'])]
    placed.update(r['class'] for r in members)
    sections.append((title, sorted(members, key=lambda r: r['class'])))

classes = len({r['class'] for r in rows})
lines = [
    '# Class inventory (generated)',
    '',
    "Every C++ class that has run-time type information (RTTI) in the original game's executable (Switch, version",
    "1.0.3). Use it to find a class's type information and virtual method table (vtable) in Ghidra; the workflow is in",
    '[reverse-engineering-guide.md](reverse-engineering-guide.md).',
    '',
    'This page is generated: the Ghidra script `research/tools/ghidra_scripts/RttiInventory.java` writes',
    '`research/re/rtti_inventory.tsv`, and `research/tools/re/make_class_inventory.py` turns that file into this page. Do',
    'not edit the tables by hand; re-run both instead.',
    '',
    'How to read the tables:',
    '',
    "- Addresses are in the executable as Ghidra's Switch loader maps it (base `0x7100000000`).",
    "- **typeinfo**: the address of the class's type information.",
    '- **vtable(s)**: every place the executable holds a pointer to that typeinfo, plus 8 bytes. For most classes these',
    "  are the class's vtables. For a base class the list also holds addresses inside its subclasses' typeinfos (each",
    '  subclass typeinfo points to its base), which is why `shin::ADV::Command` lists 60 entries.',
    '- **Methods**: the number of code pointers at the first entry of the vtable(s) column. 0 means that first entry is',
    '  not a vtable (often the case for base classes), not that the class has no methods.',
    "- `research/re/symbols.csv` names the methods that appear in only one class's vtable. It is not in the repository:",
    '  build it with `research/tools/re/make_symbols.py`.',
    "- `RttiInventory.java` writes one row per reference to a class's name. When a class has extra rows whose typeinfo",
    '  column holds code addresses and whose vtable(s) column is empty (such as most of the `shin::CharsMode` rows), those',
    f'  rows are references from code, not separate classes. So the {len(rows)} rows below describe {classes} classes.',
    '',
    f'{len(rows)} rows.',
    '',
]
for title, members in sections:
    if not members:
        continue
    lines += [f'## {title} ({len(members)})', '', '| Class | typeinfo | vtable(s) | Methods |', '|---|---|---|---|']
    for r in members:
        vtables = ', '.join(f'`{v}`' for v in filter(None, r['vtables'].split(','))) or '—'
        count = len(list(filter(None, r['virtual_methods'].split(','))))
        lines.append(f"| `{r['class']}` | `{r['typeinfo']}` | {vtables} | {count} |")
    lines.append('')

with open(os.path.join(docs_dir, 'class-inventory.md'), 'w', encoding='utf-8') as f:
    f.write('\n'.join(lines))
print(f'{len(rows)} rows, {classes} classes, in {sum(1 for _, m in sections if m)} sections')
