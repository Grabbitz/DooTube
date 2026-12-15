// Runs exclusively in DooTube's named WKContentWorld, not YouTube's page world.
(() => {
  'use strict';
  const modules = new Map(), mounted = new Map(), callbacks = new Set(), dirty = new Set(), pending = new Map();
  const dependencies = {
    feed: ['hideShorts','hideWatched','watchedThreshold','focusHome','focusRecs','focusComments','focusEnd','cleanSearch'],
    folders: ['foldersEnabled','folders','activeFolder'], transcript: ['transcriptEnabled','summaryEnabled','endpoint','model'],
    playlist: ['playlistTools'], playback: ['speedEnabled','speed','scrollVolume'], community: ['dislikes'],
    dearrow: ['dearrow'],
  };
  let settings, route, frame = 0, observing = false, revision = 0;
  const routeKey = () => location.pathname + location.search;
  const safely = fn => { try { fn(); } catch (e) { console.warn('[DooTube tools]',e.message); } };
  function settle(token, result) { pending.get(token)?.(result); }
  function request(message, signal) {
    if (signal?.aborted) return Promise.resolve({ok:false,error:'Page changed.'});
    const token = crypto.randomUUID();
    return new Promise(resolve => {
      const cancel = () => settle(token,{ok:false,error:'Page changed.'});
      pending.set(token, value => { pending.delete(token); signal?.removeEventListener('abort',cancel); resolve(value); });
      signal?.addEventListener('abort',cancel,{once:true});
      try { window.webkit.messageHandlers.dootubeTools.postMessage(JSON.stringify({token,message})); }
      catch { settle(token,{ok:false,error:'DooTube is not available.'}); }
    });
  }
  function flush() {
    frame=0;
    if (route !== routeKey()) { dirty.clear(); reconcile(settings); return; }
    const batch=[...dirty].filter(n=>n.isConnected); dirty.clear();
    if (batch.length) for (const cb of callbacks) safely(()=>cb(batch));
  }
  const observer = new MutationObserver(records => {
    for (const r of records) {
      if (r.type === 'childList' && r.addedNodes.length && !r.removedNodes.length) {
        for (const n of r.addedNodes) dirty.add(n.nodeType===1 ? n : r.target);
      } else dirty.add(r.target.nodeType===1 ? r.target : r.target.parentElement);
      if (dirty.size>160) { dirty.clear();dirty.add(document.documentElement);break; }
    }
    dirty.delete(null);
    if (!frame) frame=requestAnimationFrame(flush);
  });
  function stopWatching() { observer.disconnect(); observing=false; dirty.clear(); cancelAnimationFrame(frame); frame=0; }
  function reconcile(next) {
    if (!next) return;
    const prev=settings, navigated=route!==routeKey();
    settings=next;route=routeKey();
    for (const [name,mount] of modules) {
      if (!navigated && mounted.has(name) && dependencies[name].every(k => prev[k]===next[k] || (k==='folders' && JSON.stringify(prev[k])===JSON.stringify(next[k])))) continue;
      mounted.get(name)?.abort();
      const controller=new AbortController(), signal=controller.signal;
      mounted.set(name,controller);
      safely(()=>mount({settings:next,signal,request:m=>request(m,signal),
        save:async patch=>{const r=await request({type:'save',patch},signal);if (!r.ok && !signal.aborted) throw Error(r.error);},
        onChange(cb) {callbacks.add(cb);signal.addEventListener('abort',()=>callbacks.delete(cb),{once:true});safely(()=>cb([document.documentElement]));},
      }));
    }
    if (callbacks.size && !observing) {
      observer.observe(document.documentElement,{subtree:true, childList:true, attributes:true, attributeFilter:['href','style','class','hidden','visibility','aria-hidden','aria-valuenow','video-id','overlay-style']}); observing=true;
    } else if (!callbacks.size && observing) stopWatching();
  }
  function reload() {
    const version=revision;
    request({type:'getSettings'}).then(r=>{if (r.ok && version===revision) reconcile(r.settings);});
  }
  globalThis.DT=Object.freeze({register(name,mount){if (!Object.hasOwn(dependencies,name)||modules.has(name)) throw Error('Unknown or duplicate module '+name);modules.set(name,mount);},
    resolve:settle, settings(next){revision++;reconcile(next);},
    start(){
      document.addEventListener('yt-navigate-finish',()=>reconcile(settings));
      window.addEventListener('popstate',()=>reconcile(settings));
      window.addEventListener('pagehide',()=>{revision++;for (const c of mounted.values()) c.abort();mounted.clear(); stopWatching();for(const id of pending.keys())settle(id,{ok:false,error:'Page closed.'});route=undefined;});
      window.addEventListener('pageshow',e=>{if(e.persisted) reload();});reload();
    },
  });
})();
