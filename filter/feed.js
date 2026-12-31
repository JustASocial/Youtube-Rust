// Feed responses contain nested collections. Keep the hot path off unrelated JSON.
const trimFeed=(() => {
  const adRenderers = [
    'adSlotRenderer','adSlotViewModel','adPlacementRenderer',
    'displayAdRenderer','inFeedAdLayoutRenderer','promotedSparklesWebRenderer',
    'promotedSparklesTextSearchRenderer','promotedVideoRenderer','promotedVideoViewModel',
    'bannerPromoRenderer','companionSlotRenderer','searchPyvRenderer','videoMastheadAdV3Renderer',
    'carouselAdRenderer','reelPlayerAdRenderer','shortsAdRenderer','instreamAdPlayerOverlayRenderer'
  ];
  const ad = x => x && typeof x === 'object' && adRenderers.some(k=>Object.hasOwn(x,k));
  const sponsored = x => ad(x) || ad(x?.richItemRenderer?.content) ||
    ad(x?.richSectionRenderer?.content) ||
    x?.reelWatchEndpoint?.adClientParams?.isAd === true;
  const skip = /^(?:responseContext|trackingParams|loggingDirectives|accessibility|thumbnail|videoRenderer|navigationEndpoint|frameworkUpdates|streamingData|clientVe|videoDetails)$/;
  const children = /(?:Renderer|ViewModel|Command|Action|Results|Contents|Data|Items|Endpoints|Response|Responses|List|Sections|Header|Tabs|Continuation)$/i;
  function trim(obj,depth=0) {
    if (!obj || typeof obj !== 'object' || depth>26) return;
    if (Array.isArray(obj)) {
      let kept=0;
      for(let i=0;i<obj.length;i++){
        const item=obj[i];
        if(sponsored(item))continue;
        if(kept!==i)obj[kept]=item;
        kept++;
        trim(item,depth+1);
      }
      if(kept!==obj.length)obj.length=kept;
      return;
    }
    for(const k of Object.keys(obj)){
      const v=obj[k];
      if (!v || typeof v!=='object' || skip.test(k))continue;
      if(k==='masthead' && ad(v)){ delete obj[k];continue; }
      if(k==='content'||k==='header'||k==='body'||k==='continuationContents'||children.test(k))trim(v,depth+1);
    }
  }
  // Restrict DOM changes to real feed containers. Shorts needs an explicit advance,
  // since hiding the selected reel can leave the scroller on an empty page.
  const cards='ytd-ad-slot-renderer,yt-ad-slot-view-model,ytd-in-feed-ad-layout-renderer,ytd-promoted-video-renderer,ytd-display-ad-renderer,ytd-promoted-sparkles-web-renderer,ytm-promoted-sparkles-web-renderer,ytd-reel-player-ad-renderer,yt-reel-player-ad-view-model,yt-shorts-ad-view-model';
  let lastReel;
  function shorts(){
    if(!location.pathname.startsWith('/shorts/')){lastReel=null;return;}
    const active=document.querySelector('ytd-reel-video-renderer[is-active],ytd-reel-video-renderer[active]');
    if(!active)return;
    const isAd=active.hasAttribute('is-ad')||active.querySelector(cards);
    if(!isAd){lastReel=null;return;}
    if(active===lastReel)return;
    const next=document.querySelector('ytd-shorts #navigation-button-down button, #navigation-button-down button');
    if(next && !next.disabled && next.getAttribute('aria-disabled')!=='true'){
      lastReel=active;next.click();
    }
  }
  let root,queued=false;
  const observer=new MutationObserver(()=>{
    if(queued)return;
    queued=true;
    requestAnimationFrame(()=>{queued=false;shorts()});
  });
  function bind(){
    const next=location.pathname.startsWith('/shorts/')?document.querySelector('ytd-shorts'):null;
    if(next!==root){
      observer.disconnect();root=next;lastReel=null;
      if(root)observer.observe(root,{childList:true,subtree:true,attributes:true,attributeFilter:['is-active','active','is-ad']});
    }
    if(root)shorts();
  }
  for(const name of ['yt-navigate-finish','yt-page-data-updated','DOMContentLoaded'])document.addEventListener(name,bind,true);
  // Both sources are loaded in a single closure at package build time.
  return trim;
})();
