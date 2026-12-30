// Scope interception to the initial player object and the two player response endpoints.
// Never consume a stream twice, modify playback timing or suppress the native skip button.
(() => {
  const clean = data => {
    if (data && typeof data === 'object' && data.videoDetails) {
      for (const key of ['adPlacements','playerAds','adSlots','adBreakHeartbeatParams']) {
        if (Object.hasOwn(data,key)) delete data[key];
      }
    }
    return data;
  };
  let initial = clean(window.ytInitialPlayerResponse);
  if (!Object.getOwnPropertyDescriptor(window,'ytInitialPlayerResponse')?.configurable &&
      Object.hasOwn(window,'ytInitialPlayerResponse')) return;
  Object.defineProperty(window,'ytInitialPlayerResponse',{
    configurable:true,enumerable:true,get:()=>initial,set:v=>{ initial=clean(v); }
  });
  const player = /\/youtubei\/v1\/(?:player|reel\/reel_item_watch)(?:\?|$)/;
  const adjust = obj => { clean(obj); clean(obj?.playerResponse); return obj; };
  const decode = Response.prototype.json;
  Response.prototype.json = function(...args) {
    const promise = decode.apply(this,args);
    return player.test(this.url) ? promise.then(adjust) : promise;
  };
  const text = Response.prototype.text;
  Response.prototype.text = function(...args) {
    const promise = text.apply(this,args);
    if (!player.test(this.url)) return promise;
    return promise.then(raw => {
      if (!/"(?:adPlacements|playerAds|adSlots)"/.test(raw)) return raw;
      try {
        const offset = raw.startsWith(")]}'") ? raw.indexOf('\n')+1 : 0;
        return raw.slice(0,offset)+JSON.stringify(adjust(JSON.parse(raw.slice(offset))));
      } catch { return raw; }
    });
  };
})();
