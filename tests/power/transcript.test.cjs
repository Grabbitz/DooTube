const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const path = require('node:path');

const source = fs.readFileSync(path.join(__dirname, '../../src/power/transcript.js'), 'utf8');

class Element {
  constructor(tag = 'div') {
    this.tag = tag;
    this.children = [];
    this.listeners = {};
    this.dataset = {};
    this.textContent = '';
    this.value = '';
  }
  append(...children) { this.children.push(...children); }
  replaceChildren(...children) { this.children = children; }
  setAttribute() {}
  attachShadow() { return this.shadowRoot = new Element(); }
  addEventListener(type, callback) { this.listeners[type] = callback; }
  click() { this.listeners.click?.({ isTrusted: true, target: this }); }
  closest(selector) { return selector === '.row' && this.className === 'row' ? this : null; }
  contains(element) { return !!find(this, node => node === element); }
  getAttribute(name) { return this.attributes?.[name] ?? null; }
  querySelector() { return null; }
  remove() { this.removed = true; }
}
function find(root, predicate) {
  if (predicate(root)) return root;
  for (const child of root.children) {
    const result = find(child, predicate);
    if (result) return result;
  }
  return null;
}
function fixture(initial = [], options = {}) {
  let mount;
  let changed;
  let rows = initial;
  const player = { currentTime: 0 };
  const panel = options.verified ? new Element('panel') : null;
  if (panel) panel.attributes = { 'video-id': 'first' };
  const nativeButton = options.nativeButton ? new Element('button') : null;
  if (nativeButton) nativeButton.textContent = 'Show transcript';
  const document = {
    documentElement: new Element('html'),
    createElement: tag => new Element(tag),
    querySelectorAll: selector => selector.startsWith('button') ? (nativeButton ? [nativeButton] : []) : rows.map(([time, text]) => ({
      closest: selector => options.hidden && selector.includes('ENGAGEMENT_PANEL_VISIBILITY_HIDDEN') ? {} : null,
      querySelector: childSelector => {
        if (options.modern) {
          if (!selector.split(', ').includes('transcript-segment-view-model')) return null;
          if (childSelector.split(', ').includes('.ytwTranscriptSegmentViewModelTimestamp')) return { textContent: time };
          if (childSelector.split(', ').includes('.ytAttributedStringHost[role="text"]')) return { textContent: text };
          return null;
        }
        return { textContent: childSelector.includes('timestamp') ? time : text };
      }
    })),
    querySelector: selector => selector === 'video.html5-main-video' ? player : panel
  };
  const location = { href: 'https://www.youtube.com/watch?v=first' };
  const controller = new AbortController();
  vm.runInNewContext(source, {
    DT: { register: (_name, callback) => { mount = callback; } },
    document, location, URL, AbortController
  });
  mount({ settings: { transcriptEnabled: true, ...options.settings }, signal: controller.signal, request: options.request, onChange: callback => { changed = callback; callback([document.documentElement]); } });
  const host = document.documentElement.children[0];
  return {
    host, player, location, controller, nativeButton,
    update(next) { rows = next; changed([document.documentElement]); },
    unrelated() { changed([new Element()]); },
    results: () => find(host.shadowRoot, node => node.className === 'results'),
    status: () => find(host.shadowRoot, node => node.className === 'status').textContent
  };
}

test('parses transcript times, searches, and seeks only the current video', () => {
  const f = fixture();
  f.update([['1:02', 'First line'], ['1:02:03', 'Needle'], ['1:60', 'Invalid'], ['not a time', 'Invalid']]);
  assert.equal(f.results().children.length, 2);
  f.results().listeners.click({ target: f.results().children[0] });
  assert.equal(f.player.currentTime, 62);
  const input = find(f.host.shadowRoot, node => node.tag === 'input');
  input.value = 'needle';
  input.listeners.input();
  assert.equal(f.results().children.length, 1);
  f.results().listeners.click({ target: f.results().children[0] });
  assert.equal(f.player.currentTime, 3723);
  f.location.href = 'https://www.youtube.com/watch?v=second';
  f.results().listeners.click({ target: f.results().children[0] });
  assert.equal(f.player.currentTime, 3723);
  f.controller.abort();
  assert.equal(f.host.removed, true);
});

test('does not use a transcript already present when mounting on a route', () => {
  const f = fixture([['0:01', 'Previous video']]);
  assert.equal(f.results().children.length, 0);
  assert.match(f.status(), /reopen/i);
  f.update([]);
  f.update([['0:02', 'Current video']]);
  assert.equal(f.results().children.length, 1);
  f.results().listeners.click({ target: f.results().children[0] });
  assert.equal(f.player.currentTime, 2);
});

test('accepts identity-verified panels, excludes hidden panels, and opens native transcript', () => {
  const f = fixture([['0:05', 'Verified']], { verified: true, nativeButton: true });
  assert.equal(f.results().children.length, 1);
  let opened = false;
  f.nativeButton.addEventListener('click', () => { opened = true; });
  find(f.host.shadowRoot, node => node.textContent === 'Open YouTube transcript').click();
  assert.equal(opened, true);
  const hidden = fixture([['0:05', 'Hidden']], { verified: true, hidden: true });
  assert.equal(hidden.results().children.length, 0);
});

test('reads modern transcript segments and copies only on a trusted gesture', async () => {
  const requests = [];
  const f = fixture([], { modern: true, request: async message => { requests.push(message); return { ok: true }; } });
  f.update([['1:02', 'Modern line']]);
  assert.equal(f.results().children[0].children[1].textContent, 'Modern line');
  const copy = find(f.host.shadowRoot, node => node.textContent === 'Copy transcript with times');
  await copy.listeners.click({ isTrusted: false });
  assert.equal(requests.length, 0);
  await copy.listeners.click({ isTrusted: true });
  assert.equal(requests[0].type, 'copy');
  assert.equal(requests[0].id, 'first');
  assert.equal(requests[0].text, '1:02 Modern line');
});

test('summary requires a trusted gesture and sends the pinned destination for native confirmation', async () => {
  const requests = [];
  const f = fixture([], {
    settings: { summaryEnabled: true, endpoint: 'https://summary.example/api', model: 'example' },
    request: async message => { requests.push(message); return { ok: true, text: 'Summary' }; }
  });
  f.update([['0:01', 'Spoken words']]);
  const summary = find(f.host.shadowRoot, node => node.textContent === 'Summarize…');
  await summary.listeners.click({ isTrusted: false });
  assert.equal(requests.length, 0);
  await summary.listeners.click({ isTrusted: true });
  assert.equal(requests.length, 1);
  assert.equal(requests[0].endpoint, 'https://summary.example/api');
  assert.equal(requests[0].id, 'first');
  assert.equal(requests[0].transcript, '0:01 Spoken words');
  f.location.href = 'https://www.youtube.com/watch?v=other';
  await summary.listeners.click({ isTrusted: true });
  assert.equal(requests.length, 1);
});

test('limits rendered rows and ignores unrelated mutations', () => {
  const f = fixture();
  f.update(Array.from({ length: 205 }, (_, i) => ['0:01', `Line ${i}`]));
  assert.equal(f.results().children.length, 100);
  const first = f.results().children[0];
  f.unrelated();
  assert.equal(f.results().children[0], first);
  find(f.host.shadowRoot, node => node.textContent === 'Next lines').click();
  assert.equal(f.results().children.length, 100);
  assert.equal(f.results().children[0].children[1].textContent, 'Line 100');
  find(f.host.shadowRoot, node => node.textContent === 'Next lines').click();
  assert.equal(f.results().children.length, 5);
});
