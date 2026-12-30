(async () => {
  const video = document.querySelector('video.html5-main-video') || document.querySelector('video');
  if (document.pictureInPictureElement) return document.exitPictureInPicture();
  if (!video || !video.videoWidth) return alert('Сначала запустите видео на YouTube.');
  try { await video.requestPictureInPicture(); }
  catch (e) { alert('Не удалось открыть видео в отдельном окне. ' + e.message); }
})();
