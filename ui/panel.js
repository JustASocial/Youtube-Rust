'use strict';
const $=s=>document.querySelector(s), root=$('#root');
const invoke=(op,value='')=>window.__TAURI_INTERNALS__.invoke('action',{op,value:String(value)});
const manage=(op,key='')=>window.__TAURI_INTERNALS__.invoke('manage',{op,key});
const icon=s=>'<i aria-hidden="true">'+s+'</i>';
const esc=s=>String(s??'').replace(/[&<>"']/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));
const button=(id,img,label,cls='icon clear',key='')=>'<button class="'+cls+'" data-op="'+id+'" data-key="'+esc(key)+'" title="'+esc(label)+'" aria-label="'+esc(label)+'">'+icon(img)+'</button>';
const row=(id,img,label,end='')=>'<button class="row" data-op="'+id+'">'+icon(img)+'<span>'+label+'</span>'+end+'</button>';
const heading=(name,back=true)=>'<div class="header">'+(back?button('menu','arrow_back','Назад'):'')+'<h1 class="grow">'+name+'</h1>'+button('close','close','Закрыть')+'</div>';
let mode,tab='list',busy=false,timer,seq=0,state={};
const packages={'youtube-filter':'Фильтр рекламы YouTube и Google',mnjggcdmjocbbbhaepdhchncahnbgone:'SponsorBlock',gebbhagfogifgggkldgodflihgfeippi:'Return YouTube Dislike',hkgfoiooedgoejojocmhlaklaeopbecg:'Picture-in-Picture от Google',ponfpcnoihfmfllpaingbgckeeldkhle:'Enhancer for YouTube'};
const setTheme=light=>document.documentElement.classList.toggle('light',light);
setTheme(window.light);
function note(s,ms=3800){
  clearTimeout(timer);const box=$('#notice');box.textContent=s;box.hidden=!s;
  if(ms)timer=setTimeout(()=>box.hidden=true,ms);
}
function menu(){
 return row('about','tune','О приложении','<span class="key site">youtube.com</span>')+
 '<div class="group">'+row('copy','link','Копировать ссылку')+row('chrome','open_in_new','Открыть в Chrome')+'</div>'+
 '<div class="group zoom">'+icon('zoom_in')+'<span class="grow">Размер текста</span>'+button('minus','remove','Уменьшить','icon')+
 '<button class="reset" data-op="reset" title="Сбросить масштаб">'+state.zoom+' %</button>'+button('plus','add','Увеличить','icon')+'<b></b>'+button('fullscreen','fullscreen','На весь экран · F11','icon')+'</div>'+
 '<div class="group">'+row('print','print','Печать','<span class="key">Ctrl+P</span>')+row('find','search','Найти и изменить',icon('chevron_right'))+
 row('cast','cast','Трансляция','<span class="key">Win+K</span>')+'</div>'+
 (state.installed?row('remove','delete','Удалить приложение «YouTube»'):row('folder','folder_open','Открыть папку YouTube'));
}
function page(){
 switch(mode){
 case 'menu':return menu();
 case 'about':return heading('О приложении')+
 '<div class="group pad stack"><h2>YouTube · '+state.version+'</h2><p>Оболочка для youtube.com на Rust, Tauri и Microsoft Edge WebView2.</p><p>Профиль и настройки находятся в папке Data рядом с программой.</p></div>'+
 '<div class="group">'+row('theme','contrast',state.light?'Тёмная тема':'Светлая тема')+row('extensions','extension','Расширения')+row('pip','picture_in_picture_alt','Картинка в картинке')+row('folder','folder_open','Папка приложения')+'</div>';
 case 'find':return heading('Найти и изменить')+'<div class="flex"><input type="text" aria-label="Найти на странице" placeholder="Найти на странице" id="query">'+button('previous','arrow_back','Предыдущее','icon')+button('next','arrow_forward','Следующее','icon')+'</div><div class="group">'+row('selectAll','content_copy','Выделить всё')+row('copyText','content_copy','Копировать выделенное')+row('pip','picture_in_picture_alt','Картинка в картинке')+'</div>';
 case 'remove':return heading('Удалить YouTube?')+'<p>Откроется программа удаления. Профиль, история и настройки останутся в папке Data.</p><div class="actions pad"><button data-op="menu">Отмена</button><button class="danger" data-op="uninstall">Продолжить</button></div>';
 case 'extensions':return heading('Расширения',false)+'<div class="tabs">'+['Установлены','Chrome и Edge','Магазин'].map((s,i)=>'<button data-op="tab" data-key="'+['list','profiles','store'][i]+'">'+s+'</button>').join('')+'</div><div id="contents"></div><div id="review"></div>';
 }
}
async function change(name){
 if(busy)return;
 mode=name;note('');++seq;
 await invoke('size',mode);
 state=await invoke('state');setTheme(state.light);
 root.innerHTML='<section class="'+mode+'">'+page()+'</section>';
 root.scrollTop=0;
 if(mode==='extensions')await loadTab(tab);
 if(mode==='find')$('#query').focus();
}
window.change=change;
const picture=m=>m.icon?'<img class="exticon" alt="" src="'+esc(m.icon)+'">':icon('extension');
function listing(m){
 const name=esc(m.name),id=m.id,on=m.enabled;
 const toggle='<button role="switch" class="toggle" aria-checked="'+on+'" data-op="'+(on?'disable':'enable')+'" data-key="'+id+'" aria-label="'+name+'"></button>';
 const pinText=m.pinned?'Открепить от шапки':'Закрепить в шапке';
 const pin=m.icon&&on?'<button class="pin icon clear" aria-label="'+pinText+'" title="'+pinText+'" aria-pressed="'+!!m.pinned+'" data-op="'+(m.pinned?'unpin':'pin')+'" data-key="'+id+'"></button>':'';
 return '<div class="group flex ext">'+picture(m)+'<div class="grow"><h2>'+name+'</h2><small>'+(m.version?esc(m.version)+' · ':'')+(on?'Включено':'Выключено')+'</small></div>'+pin+
 (m.options&&on?button('options','settings','Настройки','icon clear',id):'')+
 (id.startsWith('hkgfoioo')&&on?button('pip','picture_in_picture_alt','Картинка в картинке','icon clear'):'')+
 toggle+button('delete','delete','Удалить','icon clear',id)+'</div>';
}
async function loadTab(t){
 tab=t;const id=++seq,c=$('#contents');$('#review').replaceChildren();
 for(const b of document.querySelectorAll('.tabs button'))b.setAttribute('aria-pressed',String(b.dataset.key===t));
 if(t==='store'){
  c.innerHTML='<div class="group pad stack"><h2>Chrome Web Store</h2><p>Откройте магазин в браузере и скопируйте ссылку на расширение. Перед установкой проверьте его разрешения.</p><button class="text" data-op="store">'+icon('open_in_new')+'Открыть магазин</button><label for="url">Ссылка или ID расширения</label><input id="url" type="text" spellcheck="false" placeholder="https://chromewebstore.google.com/detail/…"><button class="primary" data-op="review">Проверить пакет</button></div><p>Поддерживаются совместимые расширения WebView2. Обновление выполняется повторной установкой.</p>';return;
 }
 c.textContent='Читаем список расширений…';
 const data=await manage(t);if(id!==seq)return;
 if(t==='list'){
  c.innerHTML=data.rows.map(listing).join('')+(data.rows.length?'':'<p>Нет установленных расширений.</p>')+
    data.missing.map(k=>'<button class="row text" data-op="restore" data-key="'+k+'">'+icon('download')+'Восстановить · '+packages[k]+'</button>').join('')+
    '<div class="flex"><p class="grow">После изменений обновите страницу YouTube.</p><button data-op="reload">'+icon('refresh')+'Обновить</button></div>';
 }else{
  c.innerHTML='<p>Импорт копирует файлы расширения в YouTube. Экспорт сохраняет их в «Загрузки / YouTube Extensions». Личные данные не переносятся.</p>'+
    (data.length?data.map(m=>'<div class="group flex ext">'+picture(m)+'<div class="grow"><h2>'+esc(m.name)+'</h2><small>'+esc(m.source)+' · '+esc(m.version)+'</small></div><button data-op="import" data-key="'+esc(m.key)+'">Импорт</button>'+button('export','download','Экспорт в папку загрузок','icon clear',m.key)+'</div>').join(''):'<p>В локальных профилях Chrome и Edge расширений не найдено.</p>');
 }
}
async function extension(op,k){
 const box=$('#review');
 if(op==='tab')return loadTab(k);
 if(op==='cancel'){box.replaceChildren();return;}
 if(op==='delete'){
  const name=[...document.querySelectorAll('.ext button[data-op=delete]')].find(b=>b.dataset.key===k).closest('.ext').querySelector('h2').textContent;
  box.innerHTML='<div class="group pad stack"><h2>Удалить «'+esc(name)+'» из YouTube?</h2><div class="actions"><button data-op="cancel">Отмена</button><button class="danger" data-op="removeExt" data-key="'+esc(k)+'">Удалить</button></div></div>';
 }else if(['review','import'].includes(op)){
  note('Проверка пакета…',0);
  const m=await manage(op,op==='review'?$('#url').value:k);note('');
  box.innerHTML='<div class="group pad stack"><h2>'+esc(m.name)+' · '+esc(m.version)+'</h2><p class="wrap">ID '+esc(m.key)+' · Manifest V'+esc(m.mv)+'</p><div>Запрашиваемые разрешения<div class="status">'+esc(m.permissions.join(', ')||'Нет')+'</div></div><p>Устанавливайте только доверенные расширения. Существующая версия будет заменена.</p><div class="actions"><button data-op="cancel">Отмена</button><button class="primary" data-op="install" data-key="'+esc(m.key)+'">Установить</button></div></div>';
 }else{
  const result=await manage(op==='removeExt'?'remove':op,k);
  if(op==='export'){note('Файлы сохранены в '+result);return}
  if(op==='options')return;
  await loadTab('list');
  note(op==='pin'?'Закреплено в шапке':op==='unpin'?'Значок откреплён':'Изменения сохранены. Обновите страницу для применения.');
  return;
 }
 box.scrollIntoView({block:'end'});box.querySelector('button').focus({preventScroll:true});
}
async function handle(op,k){
 if(busy)return;
 if(['menu','find','extensions','about','remove'].includes(op))return change(op);
 if(op==='theme'){await invoke('theme',state.light?'dark':'light');return change('about')}
 if(op==='close')return invoke('close');
 if(['minus','plus','reset'].includes(op)){
  state.zoom=await invoke('zoom',op==='minus'?-1:op==='plus'?1:0);$('.reset').textContent=state.zoom+' %';return;
 }
 if(op==='copy'){await invoke('copy');note('Ссылка скопирована',1600);return}
 if(op==='previous'||op==='next'){if($('#query').value)await invoke(op==='next'?'find':'previous',$('#query').value);return;}
 if(['selectAll','copyText'].includes(op))await invoke('edit',op==='selectAll'?op:'copy');
 else if(['fullscreen','chrome','print','cast','uninstall','folder','store','pip','reload'].includes(op)){
   await invoke(op==='uninstall'?'remove':op);if(op==='store')return;
 }else{
   busy=true;root.inert=true;
   try{await extension(op,k)}finally{busy=false;root.inert=false}
   return;
 }
 await invoke('close');
}
root.onclick=e=>{const b=e.target.closest('button');if(b)handle(b.dataset.op,b.dataset.key).catch(err=>note(String(err),7000))};
window.addEventListener('keydown',e=>{
 if(e.key==='Escape')handle(['find','remove','about'].includes(mode)?'menu':'close');
 if(e.key==='Enter'&&e.target.id==='query')handle(e.shiftKey?'previous':'next');
 if(e.key==='Enter'&&e.target.id==='url')handle('review').catch(note);
 if(e.key==='ArrowDown'||e.key==='ArrowUp'){
  const items=[...root.querySelectorAll('button:not(:disabled)')];e.preventDefault();
  items[(items.indexOf(document.activeElement)+(e.key==='ArrowUp'?-1:1)+items.length)%items.length]?.focus();
 }
});
window.addEventListener('blur',()=>{if(mode!=='extensions'&&!busy)setTimeout(()=>{if(!document.hasFocus())invoke('close').catch(()=>{})},120)});
change(window.initial||'menu').catch(e=>note(String(e),0));
