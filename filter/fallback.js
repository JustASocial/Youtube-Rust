// Observe one active player. Never seek the main video, set its volume or alter a live stream.
(() => {
  let player, timer=0, lastButton, accelerated, originalRate;
  const rate=16;
  const ads='.ad-showing,.ad-interrupting';
  const skipSelector=[
    '.ytp-skip-ad-button','.ytp-ad-skip-button-modern','.ytp-ad-skip-button',
    '.ytp-skip-ad-button__button','.ytp-ad-skip-button-slot button',
    'button.ytp-ad-skip-button-modern','.ytp-ad-skip-button-container button',
    '.ytp-ad-skip-button-modern-container button','.videoAdUiSkipButton'
  ].join(',');
  function restore(){
    if(accelerated && accelerated.playbackRate===rate){
      try{accelerated.playbackRate=originalRate}catch{}
    }
    accelerated=null;
  }
  function stop(){
    clearTimeout(timer);timer=0;lastButton=null;restore();
  }
  function check(){
    clearTimeout(timer);timer=0;
    if(!player?.isConnected || !player.matches(ads))return stop();
    for(const button of player.querySelectorAll(skipSelector)){
      if(button.disabled || button.getAttribute('aria-disabled')==='true' ||
         !button.getClientRects().length || getComputedStyle(button).visibility==='hidden')continue;
      if(lastButton!==button || performance.now()-lastClick>1000){
        lastButton=button;lastClick=performance.now();button.click();
      }
      break;
    }
    if(!player.matches(ads))return stop();
    const video=player.querySelector('video.html5-main-video,video');
    if(video!==accelerated)restore();
    if(video && !video.ended && !video.paused && video.readyState>=1 &&
       Number.isFinite(video.duration) && video.duration>0 && video.duration<600 &&
       !accelerated && (player.getVideoData?.()?.isAd===true ||
          player.querySelector('.ytp-ad-player-overlay,.ytp-ad-preview-container,.ytp-ad-duration-remaining,.ytp-ad-simple-ad-badge')?.getClientRects().length)){
      try{originalRate=video.playbackRate;video.playbackRate=rate;accelerated=video;}catch{}
    }
    timer=setTimeout(check,240);
  }
  let lastClick=0;
  const observer=new MutationObserver(()=>{
    if(!player.matches(ads))stop();
    else if(!timer)check();
  });
  function connect(){
    const next=document.querySelector('ytd-reel-video-renderer[is-active] .html5-video-player,#movie_player,.html5-video-player');
    if(next!==player){
      observer.disconnect();stop();player=next;
      if(player)observer.observe(player,{attributes:true,attributeFilter:['class']});
    }
    if(player)check();
  }
  for(const name of ['yt-navigate-finish','yt-player-updated','DOMContentLoaded','yt-page-data-updated'])document.addEventListener(name,connect,true);
  document.addEventListener('playing',event=>{
    if(event.target instanceof HTMLVideoElement){
      if(!player?.contains(event.target)){
        const next=event.target.closest('.html5-video-player');
        if(!next)return;
        observer.disconnect();stop();player=next;
        observer.observe(player,{attributes:true,attributeFilter:['class']});
      }
      check();
    }
  },true);
  document.addEventListener('loadedmetadata',event=>{
    if(event.target===accelerated)restore();
  },true);
  window.addEventListener('pagehide',stop);
})();
