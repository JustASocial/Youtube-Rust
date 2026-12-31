// Use Chromium's HTTP and V8 caches. Never store page HTML, video URLs or account data.
(() => {
  if (self !== top || location.origin !== 'https://www.youtube.com' || location.pathname !== '/') return;
  const key = 'yt-desktop.startup.v1';
  const maxAge = 12 * 60 * 60 * 1000;
  // Only public, immutable, versioned resources. The list is untrusted page storage.
  const allowed = /^\/s\/(?:desktop\/[a-f0-9]{8,32}\/(?:jsbin\/[a-zA-Z0-9._-]+\/(?:scheduler|network|spf|www-i18n-constants|webcomponents-sd|desktop_polymer)\.js|cssbin\/www-main-desktop-home-page-skeleton\.css)|player\/[a-f0-9]{8,32}\/(?:www-player\.css|[a-zA-Z0-9._-]+\/[a-zA-Z0-9_-]+\/base\.js))$/;
  function hint(rel,href,as){
    const link=document.createElement('link');
    link.rel=rel;
    if(as)link.as=as;
    link.href=href;
    document.head.appendChild(link);
  }
  function start(){
    hint('preconnect','https://i.ytimg.com');
    try{
      const data=localStorage.getItem(key);
      if(!data || data.length>4096)return;
      const {time,paths}=JSON.parse(data);
      const age=Date.now()-time;
      if(!(age>=0 && age<maxAge) || !Array.isArray(paths))return;
      for(const path of paths.slice(0,8)){
        // Defer player bundles until a video is requested. They are large and
        // the home page does not always create a player.
        if(typeof path==='string' && path.startsWith('/s/player/'))continue;
        if(typeof path!=='string' || path.length>240 || !allowed.test(path) || path.includes('..'))continue;
        hint('preload',location.origin+path,path.endsWith('.js')?'script':'style');
      }
    }catch{}
  }
  if(document.head) start();
  else{
    const observer=new MutationObserver(()=>{
      if(!document.head)return;
      observer.disconnect();
      start();
    });
    observer.observe(document,{subtree:true,childList:true});
  }
  function learn(){
    const paths=new Set();
    for(const entry of performance.getEntriesByType('resource')){
      if(!entry.name.startsWith(location.origin+'/s/') || entry.responseStatus>=400)continue;
      const path=entry.name.slice(location.origin.length);
      if(!allowed.test(path) || path.length>240 || path.startsWith('/s/player/'))continue;
      // Do not keep old builds alive simply because they were preloaded.
      if(entry.initiatorType==='link' && path.endsWith('.js') &&
        !document.querySelector('script[src="'+entry.name+'"],script[src="'+path+'"]'))continue;
      if(entry.initiatorType==='link' && path.endsWith('.css') &&
        ![...document.styleSheets].some(x=>x.href===entry.name))continue;
      paths.add(path);
    }
    if(paths.size){
      try{localStorage.setItem(key,JSON.stringify({time:Date.now(),paths:[...paths].slice(0,8)}));}catch{}
    }
  }
  window.addEventListener('load',()=>requestIdleCallback(learn,{timeout:1300}),{once:true});
})();
