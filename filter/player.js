// The build puts trimFeed and the response hooks in one private scope.
(() => {
  const clean = data => {
    if (data && typeof data === 'object') {
      for (const key of ['adPlacements','playerAds','adSlots','adBreakHeartbeatParams','adBreakHeartbeat','adPlaybackTracking','adSlotLoggingData']) {
        if (Object.hasOwn(data,key)) delete data[key];
      }
    }
    return data;
  };
  const api=/\/youtubei\/v1\/(?:player|browse|search|next|reel\/(?:reel_item_watch|reel_watch_sequence)|shorts\/[^/?]+)(?:\?|$)|\/(?:get_watch|watch|playlist)\?.*\bpbj=1/;
  const marker=/"(?:adPlacements|playerAds|adSlots|adBreakHeartbeatParams|adSlotRenderer|adSlotViewModel|adPlacementRenderer|displayAdRenderer|inFeedAdLayoutRenderer|promoted\w+Renderer|reelPlayerAdRenderer|shortsAdRenderer|searchPyvRenderer)"/;
  function adjust(obj) {
    if(!obj || typeof obj!=='object')return obj;
    try {
      if(Array.isArray(obj)){
        for(const row of obj){clean(row?.playerResponse);clean(row?.response?.playerResponse)}
      }
      clean(obj);clean(obj.playerResponse);clean(obj.response?.playerResponse);
      clean(obj.reelWatchEndpoint?.playerResponse);clean(obj.args?.raw_player_response);
      if(!obj.streamingData || obj.contents)trimFeed(obj);
    }catch{}
    return obj;
  }
  function watch(name,fn){
    try{
      let state=fn(window[name]);
      const current=Object.getOwnPropertyDescriptor(window,name);
      if(current && (!current.configurable || current.get || current.set))return;
      Object.defineProperty(window,name,{configurable:true,enumerable:true,
        get:()=>state,set:value=>{state=fn(value)}});
    }catch{}
  }
  // The upstream Optimal scriptlets own ytInitialPlayerResponse and JSON.parse.
  watch('ytInitialData',adjust);
  const parse=JSON.parse;
  function scrub(raw){
    if(typeof raw!=='string'||!marker.test(raw))return raw;
    try{
      const n=raw.startsWith(")]}'")?raw.indexOf('\n')+1:0;
      return raw.slice(0,n)+JSON.stringify(adjust(parse(raw.slice(n))));
    }catch{return raw}
  }
  const decode = Response.prototype.json;
  Response.prototype.json = function(...args) {
    const promise = decode.apply(this,args);
    return api.test(this.url) ? promise.then(adjust) : promise;
  };
  const text = Response.prototype.text;
  Response.prototype.text = function(...args) {
    const promise = text.apply(this,args);
    return api.test(this.url)?promise.then(scrub):promise;
  };
  const xhr=XMLHttpRequest.prototype;
  const cache=new WeakMap();
  for(const name of ['response','responseText']){
    const desc=Object.getOwnPropertyDescriptor(xhr,name);
    if(!desc?.get||!desc.configurable)continue;
    Object.defineProperty(xhr,name,{...desc,get(){
      const value=desc.get.call(this);
      if(this.readyState!==4 || !api.test(this.responseURL))return value;
      if(this.responseType==='json')return adjust(value);
      if(typeof value!=='string')return value;
      const last=cache.get(this);
      if(last?.url===this.responseURL && last.raw===value)return last.clean;
      const result=scrub(value);
      // Avoid retaining two copies of a multi-megabyte feed on a long-lived XHR.
      if(value.length<=131072 && result!==value)cache.set(this,{url:this.responseURL,raw:value,clean:result});
      else cache.delete(this);
      return result;
    }});
  }
  const refresh=()=>{
    clean(window.ytInitialPlayerResponse);
    clean(window.ytplayer?.config?.args?.raw_player_response);
    clean(window.ytplayer?.bootstrapPlayerResponse);
    clean(window.ytInitialData?.playerResponse);
  };
  document.addEventListener('yt-navigate-start',refresh,true);
  document.addEventListener('DOMContentLoaded',refresh,{once:true});
})();
