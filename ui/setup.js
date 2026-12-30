'use strict';
const $=s=>document.getElementById(s);
let remove=false,done=false,busy=false;
const call=mode=>window.__TAURI_INTERNALS__.invoke('setup_action',{mode,path:$('path').value.trim(),desktop:$('desktop').checked});
const theme=()=>document.documentElement.classList.toggle('light',localStorage.theme==='light');
theme();
$('theme').onclick=()=>{localStorage.theme=localStorage.theme==='light'?'dark':'light';theme()};
$('min').onclick=()=>call('min');
$('close').onclick=$('cancel').onclick=()=>!busy&&call('close');
$('drag').onmousedown=e=>{if(e.button===0&&!e.target.closest('button'))call('drag')};
function lock(b){
 busy=b;for(const id of ['go','cancel','close','browse','path','desktop'])$(id).disabled=b;
}
function status(s){$('status').hidden=!s;$('status').textContent=s;$('status').scrollIntoView({block:'nearest'})}
function error(e){status(String(e));lock(false)}
$('browse').onclick=async()=>{
 lock(true);
 try{const p=await call('choose');if(p)$('path').value=p;lock(false)}catch(e){error(e)}
};
$('go').onclick=async()=>{
 if(busy)return;
 if(done){try{await call(remove?'close':'launch')}catch(e){error(e)}return}
 lock(true);
 status(remove?'Удаление файлов программы…':'Копирование и проверка файлов…');
 try{
  await call(remove?'uninstall':'install');
  status('');done=true;
  $('settings').hidden=true;$('glyph').textContent='check';
  $('title').textContent=remove?'YouTube удалён':'YouTube установлен';
  $('subtitle').textContent=remove?'Профиль сохранён':'Всё готово к первому запуску';
  $('info').textContent=remove?'Оставшиеся служебные файлы будут удалены после закрытия окна. Данные профиля останутся в папке Data.':$('path').value;
  $('info').classList.add('wrap');$('go').textContent=remove?'Готово':'Открыть YouTube';$('cancel').textContent='Закрыть';$('cancel').hidden=remove;
  lock(false);$('go').focus();
 }catch(e){error(e)}
};
call('init').then(s=>{
 remove=s.remove;
 $('path').value=s.path;$('path').readOnly=remove;$('browse').hidden=$('shortcut').hidden=remove;
 $('subtitle').textContent='Версия '+s.version+'  ·  Windows x64  ·  '+s.size+' МБ без профиля';
 $('info').textContent=remove?'Закройте YouTube. Приложение и ярлыки будут удалены. Расширения, настройки и данные входа останутся в папке Data.':'При первом запуске установятся фильтр рекламы YouTube и Google, SponsorBlock, Return YouTube Dislike, Picture-in-Picture от Google и Enhancer for YouTube.';
 if(remove){$('glyph').textContent='delete';$('title').textContent='Удалить YouTube?';$('go').textContent='Удалить';$('go').className='danger';$('cancel').focus()}
 else if(s.installed){$('title').textContent='Обновление YouTube';$('go').textContent='Обновить'}
 lock(false);
}).catch(e=>status(String(e)));

