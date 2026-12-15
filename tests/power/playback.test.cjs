'use strict';
const {test} = require('node:test');
const assert = require('node:assert/strict');
const vm = require('node:vm');
const fs = require('node:fs');
const path = require('node:path');
function load(name, globals) {
  let mount;
  vm.runInNewContext(fs.readFileSync(path.join(__dirname, '../../src/power', name + '.js'), 'utf8'), {
    ...globals, DT: {register(_name, fn) { mount = fn; }}, URL, Intl, Number, Math,
  });
  return mount;
}
class Element {
  constructor() { this.listeners = {}; this.classList = {contains: () => false}; }
  addEventListener(type, fn) { (this.listeners[type] ||= []).push(fn); }
  removeEventListener(type, fn) { this.listeners[type] = (this.listeners[type] || []).filter(f => f !== fn); }
  emit(type, event = {}) { for (const fn of this.listeners[type] || []) fn(event); }
  closest() { return null; }
}
test('speed shortcuts persist 0.1 steps and avoid typing and live streams', () => {
  const video = new Element(); Object.assign(video, {duration:100, playbackRate:1, volume:0.5});
  const player = new Element(); player.querySelector = () => video;
  const document = new Element(); document.querySelector = () => player;
  const saved = [];
  const mount = load('playback', {document, Element, location:{pathname:'/watch'}});
  mount({settings:{speedEnabled:true,speed:1.2}, signal:new AbortController().signal, onChange(fn){fn();}, save(p){saved.push(p.speed); return Promise.resolve();}});
  assert.equal(video.playbackRate, 1.2);
  let prevented = 0;
  const target = new Element(), event = {target, isTrusted:true, key:'>', shiftKey:true, preventDefault(){prevented++;}, stopPropagation(){}};
  document.emit('keydown', {...event,isTrusted:false});
  assert.deepEqual(saved, []);
  target.closest = () => true; document.emit('keydown',event);
  target.closest = () => null; video.duration = Infinity; document.emit('keydown',event);
  assert.equal(video.playbackRate, 1.2);
  video.duration = 100; document.emit('keydown',event);
  assert.equal(video.playbackRate, 1.3); assert.equal(prevented,1); assert.deepEqual(saved,[1.3]);
});
test('scroll volume is limited to the player and only installed when enabled', () => {
  const video = new Element(); Object.assign(video,{duration:100,playbackRate:1,volume:0.5,muted:true});
  const player = new Element(); player.querySelector = () => video;
  const document = new Element(); document.querySelector = () => player;
  const mount = load('playback',{document,Element,location:{pathname:'/watch'}});
  const context = {signal:new AbortController().signal,onChange(fn){fn();},save(){return Promise.resolve();}};
  mount({...context,settings:{}}); assert.equal(document.listeners.wheel,undefined);
  mount({...context,settings:{scrollVolume:true}});
  const target = new Element(); target.closest = selector => selector === '#movie_player' ? player : null;
  let prevented = 0; document.emit('wheel',{target,deltaY:-1,preventDefault(){prevented++;}});
  assert.equal(video.volume,0.55); assert.equal(video.muted,false); assert.equal(prevented,1);
  target.closest = () => null; document.emit('wheel',{target,deltaY:1,preventDefault(){prevented++;}});
  assert.equal(video.volume,0.55);
});
test('playback controls do not mount away from Watch', () => {
  const document = new Element();
  load('playback',{document,Element,location:{pathname:'/feed/subscriptions'}})({settings:{speedEnabled:true,scrollVolume:true}});
  assert.equal(document.listeners.keydown,undefined); assert.equal(document.listeners.wheel,undefined);
});
test('stale dislike replies cannot appear on the next video', async () => {
  const location = {href:'https://www.youtube.com/watch?v=abcdefghijk'};
  const pending = [], player = new Element(), anchor = {appendChild(node){node.parentElement=this;}};
  let notice;
  const document = {querySelector(selector) {
    if (selector === '#movie_player') return player;
    if (selector === 'ytd-watch-flexy') return {getAttribute:() => new URL(location.href).searchParams.get('v')};
    return anchor;
  }, createElement(){ return notice = {style:{},setAttribute(){},remove(){this.parentElement=null;}}; }};
  let sync;
  load('community',{document,location})({settings:{dislikes:true},signal:new AbortController().signal,onChange(fn){sync=fn;fn();},request(message){return new Promise(resolve=>pending.push({message,resolve}));}});
  location.href = 'https://www.youtube.com/watch?v=lmnopqrstuv'; sync();
  pending[0].resolve({ok:true,count:111}); await new Promise(setImmediate); assert.equal(notice,undefined);
  pending[1].resolve({ok:true,count:222}); await new Promise(setImmediate); assert.match(notice.textContent,/222/);
});
