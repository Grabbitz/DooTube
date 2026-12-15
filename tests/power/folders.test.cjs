const test = require('node:test');
const assert = require('node:assert/strict');
const vm = require('node:vm');
const fs = require('node:fs');
const path = require('node:path');

const source = fs.readFileSync(path.join(__dirname, '../../src/power/folders.js'), 'utf8');

class Element {
  constructor(tag) { this.tag = tag; this.children = []; this.attributes = new Map(); this.dataset = {}; this.style = {}; this.parentElement = null; this.className = ''; }
  get isConnected() { return this.tag === 'html' || !!this.parentElement?.isConnected; }
  append(child) { child.parentElement = this; this.children.push(child); }
  prepend(child) { child.parentElement = this; this.children.unshift(child); }
  remove() { if (this.parentElement) this.parentElement.children = this.parentElement.children.filter((item) => item !== this); this.parentElement = null; }
  setAttribute(name, value) { this.attributes.set(name, value); }
  getAttribute(name) { return this.attributes.get(name) ?? null; }
  hasAttribute(name) { return this.attributes.has(name); }
  removeAttribute(name) { this.attributes.delete(name); }
  matches(selector) { return selector.split(',').some((part) => part.trim() === this.tag || part.trim() === '.' + this.className); }
  closest(selector) { return this.matches(selector) ? this : this.parentElement?.closest(selector); }
  querySelectorAll(selector) {
    if (selector.includes('ytd-channel-name a')) return this.channel ? [{ getAttribute: () => this.channel }] : [];
    return this.children.flatMap((child) => [...(child.matches(selector) ? [child] : []), ...child.querySelectorAll(selector)]);
  }
  querySelector(selector) { return this.querySelectorAll(selector)[0] || null; }
  get classList() { return { contains: (name) => this.className.split(' ').includes(name) }; }
}
class Select extends Element {
  constructor() { super('select'); this.options = []; this.value = ''; }
  add(option) { this.options.push(option); }
}
class Button extends Element {}

function fixture(settings) {
  const root = new Element('html');
  const listeners = {};
  const document = {
    documentElement: root,
    createElement: (tag) => tag === 'select' ? new Select() : new Element(tag),
    querySelector: () => null,
    addEventListener: (type, fn) => { listeners[type] = fn; },
  };
  const controller = new AbortController();
  const saved = [];
  let mount, changed;
  vm.runInNewContext(source, {
    DT: { register(_name, fn) { mount = fn; } }, document,
    location: { pathname: '/feed/subscriptions', origin: 'https://www.youtube.com' },
    Element, HTMLSelectElement: Select, HTMLButtonElement: Button,
    URL, Option: class { constructor(text, value) { this.text = text; this.value = value; } },
  });
  const cleanup = mount({ settings, signal: controller.signal, save: (value) => { saved.push(value); }, onChange(fn) { changed = fn; fn([root]); } });
  return { root, saved, changed: (node) => changed([node]), change: (target, isTrusted = true) => listeners.change({ target, isTrusted }), cleanup };
}

test('folder filtering updates a recycled row and restores it on cleanup', () => {
  const f = fixture({ foldersEnabled: true, folders: [{ name: 'Music', channels: ['/channel/CaseID'] }], activeFolder: 'Music' });
  const card = new Element('ytd-rich-item-renderer');
  card.channel = '/channel/CaseID'; f.root.append(card); f.changed(card);
  assert.equal(card.hasAttribute('data-dt-folder-hidden'), false);
  card.channel = '/channel/Other'; f.changed(card);
  assert.equal(card.hasAttribute('data-dt-folder-hidden'), true);
  assert.equal(card.querySelector('.dt-folder-membership').dataset.channel, '/channel/Other');
  f.cleanup();
  assert.equal(card.hasAttribute('data-dt-folder-hidden'), false);
  assert.equal(card.querySelector('.dt-folder-membership'), null);
});

test('empty active folder keeps channel menus usable and ignores synthetic changes', async () => {
  const f = fixture({ foldersEnabled: true, folders: [{ name: 'New', channels: [] }], activeFolder: 'New' });
  const card = new Element('ytd-video-renderer');
  card.channel = '/@creator';
  f.root.append(card); f.changed(card);
  assert.equal(card.hasAttribute('data-dt-folder-hidden'), false);
  const select = card.querySelector('.dt-folder-membership');
  select.value = 'New'; f.change(select, false);
  await Promise.resolve();
  assert.equal(f.saved.length, 0);
  f.change(select);
  await Promise.resolve();
  assert.equal(f.saved[0].folders[0].channels[0], '/@creator');
  f.cleanup();
});

test('membership toggles canonical handle without changing subscription state', async () => {
  const f = fixture({ foldersEnabled: true, folders: [{ name: 'Music', channels: [] }], activeFolder: '' });
  const card = new Element('ytd-video-renderer');
  card.channel = 'https://www.youtube.com/@MixedCase/videos?x=1';
  // Channel subpages are not canonical channel links.
  f.root.append(card); f.changed(card);
  assert.equal(card.querySelector('.dt-folder-membership'), null);
  card.channel = 'https://www.youtube.com/@MixedCase?x=1'; f.changed(card);
  const select = card.querySelector('.dt-folder-membership');
  select.value = 'Music'; f.change(select);
  await Promise.resolve();
  assert.equal(f.saved.length, 1);
  assert.equal(f.saved[0].folders[0].channels[0], '/@mixedcase');
  assert.equal(f.saved[0].activeFolder, '');
  f.cleanup();
});
