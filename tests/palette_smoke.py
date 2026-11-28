"""GUI起動後: python3 tests/palette_smoke.py。実際のパレット全例をコアへ渡す。"""
from html.parser import HTMLParser
from pathlib import Path
import xml.etree.ElementTree as ET
import json
import urllib.request

class Palette(HTMLParser):
    def __init__(self):
        super().__init__()
        self.buttons = []
    def handle_starttag(self, tag, attrs):
        attrs = dict(attrs)
        if tag == 'button' and 'data-before' in attrs:
            self.buttons.append(attrs)

palette = Palette()
root = Path(__file__).resolve().parents[1]
palette.feed((root / 'ui/index.html').read_text())
assert palette.buttons
for button in palette.buttons:
    before = button['data-before'].replace('\\n', '\n')
    after = button['data-after'].replace('\\n', '\n')
    source = before + '試験本文' + after
    payload = dict(title='', creator='', identifier='urn:test:palette', writing_mode='vertical_rl', source=source, assets=[])
    request = urllib.request.Request('http://127.0.0.1:4317/api/preview', data=json.dumps(payload).encode(), headers={'Content-Type': 'application/json'})
    with urllib.request.urlopen(request) as response:
        result = json.load(response)
    assert not result['diagnostics'], (source, result['diagnostics'])
    body = ET.fromstring(result['xhtml']).find('{http://www.w3.org/1999/xhtml}body')
    assert '試験本文' in ''.join(body.itertext()), source
print(f'注記パレット全{len(palette.buttons)}例: 診断なし・本文保持を確認')
