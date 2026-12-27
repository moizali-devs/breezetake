// The window. What a video goes through is decided in crates/pipeline; this only shows it and passes clicks on.
const { invoke, convertFileSrc } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const $ = (id) => document.getElementById(id);
const mac = navigator.userAgent.includes('Mac');
document.documentElement.classList.toggle('mac', mac);
const calm = matchMedia('(prefers-reduced-motion: reduce)');
const make = (tag, set = {}, ...inside) => {
  const element = Object.assign(document.createElement(tag), set);
  element.append(...inside);
  return element;
};
const icon = (name) => {
  const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
  const use = document.createElementNS('http://www.w3.org/2000/svg', 'use');
  use.setAttribute('href', `#i-${name}`);
  svg.append(use);
  return svg;
};
const button = (text, onclick, className = '') => make('button', { className: `button ${className}`, textContent: text, onclick });
const spring = getComputedStyle(document.documentElement).getPropertyValue('--spring');
const settle = { duration: 500, easing: spring.slice(spring.indexOf('linear(')) };

const time = (us) => {
  const seconds = Math.max(0, Math.round(us / 1e6));
  return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, '0')}`;
};
const size = ({ width, height, fps }) => {
  const short = Math.min(width, height);
  return `${short >= 2160 ? '4K' : `${short}p`}, ${fps} fps`;
};
const several = (n, one, many) => `${n} ${n === 1 ? one : many}`;
const making = (card) => ['waiting', 'working'].includes(card.status);
// Once the words are checked and the video is being drawn, its photos stay as they are.
const locked = (card) => card.drawing;

let view = { setup: { status: 'ready' }, cards: [] };
let settings = null;
let chosen = null;
const current = () => view.cards.find((card) => card.id === chosen);

// ---- The video on the stage -------------------------------------------------------------------------------------
// It plays the original with the title, captions and photos drawn over it, and leaves out what was cut as soon as that
// is known. A finished video plays as it is. Times are microseconds; `at` is a time of what is being played.
const film = { id: null, mode: '', made: 0, at: 0, long: 1, fresh: true, kept: [], plan: null, sources: {}, playing: false, asked: '' };
const video = $('film');
const phone = $('phone');

const inCut = (mode) => mode === 'cut' || mode === 'after';
const sourceOf = (at) => {
  if (!film.kept.length) return at;
  let before = 0;
  for (const [from, long] of film.kept) {
    if (at < before + long) return from + at - before;
    before += long;
  }
  const last = film.kept.at(-1);
  return last[0] + last[1];
};
const toSource = (at) => (film.mode === 'cut' ? sourceOf(at) : at);
// Where a time of the original is in the cut video, and whether it was cut out.
const toCut = (source) => {
  let before = 0;
  for (const [from, long] of film.kept) {
    if (source < from) return { at: before, next: from };
    if (source < from + long) return { at: before + source - from };
    before += long;
  }
  return { at: before, over: true };
};

function modeOf(card) {
  // While its photo is held or chosen, a finished video is shown as it would be, or the photo would be there twice.
  if (card.status === 'done' && grip.on === card.id) return 'cut';
  // A finished video that would be different now is shown as it will be.
  if (card.status === 'done') return document.querySelector('[name=versus]:checked').value === 'before' ? 'before' : card.changed ? 'cut' : 'after';
  return card.kept.length ? 'cut' : 'whole';
}

async function showFilm(card) {
  const mode = modeOf(card);
  const key = [card.id, mode, card.made, card.kept.length, card.cut_us].join();
  if (key === film.key) return;
  const same = film.id === card.id;
  const was = film.mode;
  const source = same && inCut(was) ? sourceOf(film.at) : film.at;
  const finishedNow = mode === 'after' && film.made !== card.made;
  film.key = key;
  pause();
  Object.assign(film, { id: card.id, mode, made: card.made, kept: card.kept });
  film.long = inCut(mode) ? card.cut_us : card.clip.duration_us;
  if (!same) {
    letGo(true);
    film.at = Math.min(card.clip.duration_us / 4, 2e6);
    film.fresh = true;
    film.plan = null;
    phone.classList.remove('finished', 'dead');
    $('poster').removeAttribute('src');
    $('glow').removeAttribute('src');
    picture(card.id).then((url) => {
      if (film.id !== card.id || !url) return;
      $('poster').src = url;
      $('glow').src = url;
      for (const look of document.querySelectorAll('.look')) look.style.backgroundImage = `url(${url})`;
    });
  } else if (finishedNow) {
    // A video that was just finished starts at its beginning.
    film.at = Math.min(film.long / 4, 2e6);
    film.fresh = true;
  } else {
    if (inCut(was) !== inCut(mode)) film.at = inCut(mode) ? toCut(source).at : source;
    film.at = Math.min(film.at, film.long - 1);
  }
  draw();
  const [original, finished] = await invoke('films', { id: card.id });
  if (film.key !== key) return;
  const file = mode === 'after' ? finished : original;
  if (!file) { phone.classList.add('dead'); video.removeAttribute('src'); video.classList.remove('ready'); return; }
  const url = convertFileSrc(file);
  if (film.url === url && video.src) { seek(film.at); return; }
  film.url = url;
  phone.classList.remove('dead');
  // The last picture stays until the new one is there.
  if (!same) video.classList.remove('ready');
  video.src = url;
  video.load();
}
video.onloadedmetadata = () => { video.currentTime = toSource(film.at) / 1e6; };
video.onseeked = () => video.classList.add('ready');
video.onloadeddata = () => { if (Math.abs(video.currentTime - toSource(film.at) / 1e6) < 0.2) video.classList.add('ready'); };
// A film this window cannot play still has its picture, and everything else goes on working.
video.onerror = () => { if (video.hasAttribute('src')) { video.classList.remove('ready'); phone.classList.add('dead'); pause(); } };
video.onended = () => stopAtEnd();

function seek(at) {
  film.at = Math.max(0, Math.min(at, film.long - 1));
  if (video.readyState) video.currentTime = toSource(film.at) / 1e6;
  tune.fresh = true;
  draw();
}
function stopAtEnd() {
  pause();
  film.fresh = true;
  seek(0);
  letGo();
}
async function play() {
  if (phone.classList.contains('dead') || !video.readyState) return;
  if (film.fresh) { film.fresh = false; seek(0); }
  film.playing = true;
  phone.classList.add('playing');
  $('play').setAttribute('aria-label', 'Pause');
  try { await video.play(); } catch { pause(); }
  requestAnimationFrame(follow);
}
function pause() {
  film.playing = false;
  phone.classList.remove('playing');
  $('play').setAttribute('aria-label', 'Play');
  video.pause();
  sing();
}
function follow() {
  if (!film.playing) return;
  if (!video.seeking) {
    const source = video.currentTime * 1e6;
    if (film.mode === 'cut') {
      const place = toCut(source);
      if (place.over) { stopAtEnd(); return; }
      if (place.next !== undefined && place.next - source > 40000) video.currentTime = place.next / 1e6 + 0.001;
      film.at = place.at;
    } else film.at = source;
    draw();
    sing();
  }
  requestAnimationFrame(follow);
}
// While it plays, the button shows only for a moment after the pointer moved.
let sleeps;
phone.onpointermove = () => { phone.classList.add('awake'); clearTimeout(sleeps); sleeps = setTimeout(() => phone.classList.remove('awake'), 1200); };
phone.onpointerleave = () => phone.classList.remove('awake');
const playOrPause = () => { if (film.playing) { pause(); letGo(); } else play(); };
$('play').onclick = playOrPause;
phone.onclick = (event) => { if (!event.target.closest('#play, #grab, #back')) playOrPause(); };
for (const input of document.querySelectorAll('[name=versus]')) input.onchange = () => { const card = current(); if (card) { showFilm(card); showStrip(card); } };

// Words, photo and position for the present moment.
const scaled = (element, text, wide) => {
  element.style.transform = '';
  if (text && element.offsetWidth > wide * film.unit) element.style.transform = `translate(-50%, -50%) scale(${wide * film.unit / element.offsetWidth})`;
};
function letters(element, text, look) {
  const key = text ? JSON.stringify([text, look]) : '';
  if (element.shown === key) return;
  element.shown = key;
  element.textContent = text ? text.text : '';
  if (!text) return;
  element.classList.toggle('box', look === 'box');
  element.classList.toggle('quiet', look === 'quiet');
  for (const [name, value] of Object.entries({ size: text.size, weight: text.weight, outline: text.outline })) element.style.setProperty(`--${name}`, value);
  element.style.top = `${text.y * 100}%`;
  scaled(element, text, element.id === 'title-words' ? 900 : 763);
}
function draw() {
  const { plan, at } = film;
  const over = plan && film.mode !== 'after' && film.mode !== 'before';
  letters($('title-words'), over ? plan.title : null, plan?.look);
  $('title-words').style.opacity = over && plan.title_until_us && at >= plan.title_until_us && !film.fresh ? 0 : 1;
  let line = null;
  if (over && film.mode === 'whole') line = plan.caption;
  if (over && film.mode === 'cut') {
    const said = plan.lines.find((one) => at < one.end_us && at >= one.start_us - (film.playing ? 0 : 300000));
    if (said) line = { ...plan.caption, text: said.text };
  }
  letters($('caption-words'), line, plan?.look);
  const now = plan && film.mode !== 'before' ? plan.photos.find((one) => at >= one.start_us && at < one.end_us) : null;
  const moved = now && grip.moved?.id === now.id ? grip.moved.spot : null;
  const here = moved ? { ...now, ...moved, height: now.height * moved.width / now.width, own: true } : now;
  const photo = over ? here : null;
  const pop = $('pop');
  if (photo) {
    if (pop.photo !== photo.id) { pop.photo = photo.id; photoFile(film.id, photo.id, pop); }
    Object.assign(pop.style, { left: `${photo.x * 100}%`, top: `${photo.y * 100}%`, width: `${photo.width * 100}%`, height: `${photo.height * 100}%` });
    pop.style.setProperty('--round', Math.min(photo.width * phone.clientWidth, photo.height * phone.clientHeight) / film.unit * 0.025);
  }
  pop.classList.toggle('on', !!photo);
  const shown = over && film.mode === 'cut' ? rollAt(at) : null;
  if (shown && $('roll').src !== shown) $('roll').src = shown;
  $('roll').classList.toggle('on', !!shown);
  showGrip(here);
  const share = film.mode === 'before' || film.mode === 'whole' ? at / film.long : at / film.long * strip.closedShare;
  $('head').style.transform = `translateX(${Math.min(1, share) * strip.wide}px)`;
  $('now').textContent = time(at);
  $('track').setAttribute('aria-valuemax', Math.round(film.long / 1e6));
  $('track').setAttribute('aria-valuenow', Math.round(at / 1e6));
  $('track').setAttribute('aria-valuetext', time(at));
  follow.word?.(at);
}

// What to draw: asked again whenever the title, an option, a word or a photo changes. The newest answer counts.
let planAsked = 0;
async function plan() {
  const id = chosen;
  const turn = ++planAsked;
  // A photo that was just moved stays where it was let go until the answer that knows about it is there.
  const known = grip.moved?.saved ? grip.moved : null;
  const found = id === null ? null : await invoke('preview', { id });
  if (turn !== planAsked || film.id !== id) return;
  film.plan = found;
  if (known && grip.moved === known) grip.moved = null;
  draw();
}

// ---- The song under the video -----------------------------------------------------------------------------------
// The original has no music in it, so its song plays beside it, as loud as in the finished video. That has the song in
// its sound already. `file` is what is loaded for the video `of`, `round` how often the song has begun again, `fresh`
// says that it has to find its place, and `play` that the video starts when a song other than that has come.
const song = new Audio();
song.preload = 'auto';
const tune = { key: '', of: null, file: null, round: 0, fresh: true, play: null };
function sing() {
  const music = film.plan?.music;
  if (!music?.rounds.length || !tune.file || tune.of !== film.id || !film.playing || !['cut', 'whole'].includes(film.mode)) {
    if (!song.paused) song.pause();
    tune.fresh = true;
    return;
  }
  const { rounds } = music;
  const now = rounds.findLastIndex(([start]) => film.at >= start);
  // Where a pause was cut the picture needs a moment to jump, and the song goes on. It is not pulled back for that.
  if (tune.fresh || now > tune.round) {
    tune.fresh = false;
    tune.round = Math.max(0, now);
    song.currentTime = Math.max(0, film.at - rounds[tune.round][0]) / 1e6;
  }
  const left = rounds.at(-1)[0] + rounds.at(-1)[1] - film.at;
  song.volume = within(music.volume * (music.fade_us ? Math.min(1, left / music.fade_us) : 1), 0, 1);
  if (song.paused && !song.ended) song.play().catch(() => {});
}
song.onended = () => {
  if (!film.playing || !film.plan?.music?.rounds[tune.round + 1]) return;
  tune.round += 1;
  song.currentTime = 0;
  song.play().catch(() => {});
};
async function loadSong(card) {
  const key = JSON.stringify([card.id, card.song?.id, card.song?.seconds, card.song_coming?.[0], card.song_error]);
  if (key === tune.key) return;
  tune.key = key;
  if (tune.of !== card.id) { tune.file = null; sing(); }
  const file = card.song ? await invoke('song_file', { id: card.id }) : null;
  if (key !== tune.key) return;
  if (tune.of !== card.id || tune.file !== file) {
    Object.assign(tune, { of: card.id, file, fresh: true });
    if (file) song.src = convertFileSrc(file); else { song.pause(); song.removeAttribute('src'); }
  }
  await plan();
  await film.loading;
  if (key !== tune.key) return;
  sing();
  const { play: wish } = tune;
  if (!wish || wish.id !== card.id || !file || card.song_coming || card.song.id === wish.not) return;
  tune.play = null;
  if (film.playing) return;
  if (video.readyState) play(); else video.addEventListener('loadeddata', play, { once: true });
}

// ---- The photo on the video: dragged, pulled at its corners, or moved with the keys -----------------------------
// `on` is the video whose photo is held or chosen, `now` the photo that can be held at this moment, `moved` where one
// was put that the plan does not know yet, and `drag` what is happening under the pointer. Places are shares of the
// picture, as in the pipeline, which has the last word on them.
const grip = { on: null, now: null, moved: null, drag: null };
const grab = $('grab');
const within = (n, least, most) => (least < most ? Math.max(least, Math.min(most, n)) : (least + most) / 2);
const spotOf = ({ x, y, width }) => ({ x, y, width });

function showGrip(photo) {
  const card = current();
  const can = photo && card?.id === film.id && !locked(card) ? photo : null;
  grip.now = can;
  if (!can && document.activeElement === grab) grab.blur();
  grab.hidden = !can;
  const back = $('back');
  if (!can) { back.hidden = true; $('play').style.top = ''; return; }
  const [wide, high] = [phone.clientWidth, phone.clientHeight];
  const box = { left: (can.x - can.width / 2) * wide, top: (can.y - can.height / 2) * high, width: can.width * wide, height: can.height * high };
  Object.assign(grab.style, { left: `${(can.x - can.width / 2) * 100}%`, top: `${(can.y - can.height / 2) * 100}%`, width: `${can.width * 100}%`, height: `${can.height * 100}%` });
  grab.style.setProperty('--side', `${Math.min(box.width, box.height)}px`);
  if (grab.of !== can.id) {
    grab.of = can.id;
    const name = card.photos.find((one) => one.id === can.id)?.name ?? 'Photo';
    grab.setAttribute('aria-label', `${name}. Arrow keys move it, plus and minus change its size, 0 puts it back.`);
  }
  // The buttons go where the photo is not.
  const free = (at, half) => at + half < box.top || at - half > box.top + box.height || Math.abs(box.left + box.width / 2 - wide / 2) > box.width / 2 + half;
  $('play').style.top = `${[0.5, 0.88, 0.12].map((at) => at * high).find((at) => free(at, 38)) ?? 0.88 * high}px`;
  back.hidden = !can.own || film.mode === 'after' && grip.on !== card.id;
  if (back.hidden) return;
  const under = box.top + box.height + 22;
  const above = box.top - 22;
  back.style.top = `${under < high - 14 ? under : above > 14 ? above : box.top + box.height - 24}px`;
  back.style.left = `${within(box.left + box.width / 2, back.offsetWidth / 2 + 6, wide - back.offsetWidth / 2 - 6)}px`;
}
// Chooses the photo. A finished video then shows how it would be.
function hold() {
  const card = current();
  if (!card || grip.on === card.id) return;
  grip.on = card.id;
  showFilm(card);
}
// Nothing is held or chosen any more, unless the photo or its button still has the focus.
function letGo(atOnce = false) {
  if (atOnce) { dropGrip(); grip.moved = null; }
  const busy = grip.drag || film.playing || [grab, $('back')].includes(document.activeElement);
  if (grip.on === null || (busy && !atOnce)) return;
  grip.on = null;
  const card = current();
  if (!atOnce && card?.clip) showFilm(card);
}
// Puts it there on the screen, and with `save` for good. `spot` null gives the place back to the app, which has to say
// where that is before it shows.
function put(photo, spot, save) {
  const moved = { id: photo.id, spot, saved: false };
  if (spot) grip.moved = moved;
  film.fresh = false;
  draw();
  if (!save) return null;
  return invoke('move_photo', { id: film.id, photo: photo.id, spot }).then(async () => {
    moved.saved = true;
    if (!spot && !grip.drag) grip.moved = null;
    await plan();
    refresh();
  });
}
function kept(photo, spot) {
  const width = within(spot.width, photo.least, photo.most);
  const height = width * photo.height / photo.width;
  return { x: within(spot.x, width / 2, 1 - width / 2), y: within(spot.y, height / 2, 1 - height / 2), width };
}

grab.onpointerdown = (event) => {
  event.stopPropagation();
  if (event.button !== 0 || !grip.now || grip.drag) return;
  event.preventDefault();
  pause();
  const photo = grip.now;
  const corner = event.target.className;
  grip.drag = { photo, corner, from: [event.clientX, event.clientY], pointer: event.pointerId, before: grip.moved, going: false };
  grab.setPointerCapture(event.pointerId);
  grab.focus({ preventScroll: true });
  hold();
};
grab.onpointermove = (event) => {
  const { drag } = grip;
  if (!drag || event.pointerId !== drag.pointer) return;
  const { photo, corner } = drag;
  const [x, y] = [event.clientX - drag.from[0], event.clientY - drag.from[1]];
  // A click with an unsteady hand moves nothing.
  if (!drag.going && Math.hypot(x, y) < 3) return;
  drag.going = true;
  phone.classList.add('held');
  const [wide, high] = [phone.clientWidth, phone.clientHeight];
  let spot;
  if (corner) {
    // The corner across stays where it is.
    const [right, down] = [corner.includes('e') ? 1 : -1, corner.includes('s') ? 1 : -1];
    const [w, h] = [photo.width * wide, photo.height * high];
    const pull = (x * right * w + y * down * h) / (w * w + h * h);
    const [left, top] = [photo.x - right * photo.width / 2, photo.y - down * photo.height / 2];
    const room = Math.min((right > 0 ? 1 - left : left) / photo.width, (down > 0 ? 1 - top : top) / photo.height);
    const grown = within(1 + pull, photo.least / photo.width, Math.max(photo.least / photo.width, Math.min(photo.most / photo.width, room)));
    spot = kept(photo, { x: left + right * photo.width * grown / 2, y: top + down * photo.height * grown / 2, width: photo.width * grown });
  } else {
    spot = kept(photo, { x: photo.x + x / wide, y: photo.y + y / high, width: photo.width });
    // The middle holds it a little.
    const near = [Math.abs(spot.x - 0.5) * wide < 6, Math.abs(spot.y - 0.5) * high < 6];
    if (near[0]) spot.x = 0.5;
    if (near[1]) spot.y = 0.5;
    $('mid-x').classList.toggle('on', near[0]);
    $('mid-y').classList.toggle('on', near[1]);
  }
  drag.spot = spot;
  put(photo, spot, false);
};
function dropGrip() {
  const { drag } = grip;
  grip.drag = null;
  phone.classList.remove('held');
  for (const line of document.querySelectorAll('.mid')) line.classList.remove('on');
  if (drag && grab.hasPointerCapture(drag.pointer)) grab.releasePointerCapture(drag.pointer);
  return drag;
}
grab.onpointerup = (event) => {
  if (event.pointerId !== grip.drag?.pointer) return;
  const drag = dropGrip();
  if (drag.going) put(drag.photo, drag.spot, true);
};
// The system took the pointer, or Esc was pressed: back to where it was.
function undoDrag() {
  const drag = dropGrip();
  if (!drag) return;
  grip.moved = drag.before;
  draw();
}
grab.onpointercancel = grab.onlostpointercapture = undoDrag;
grab.onclick = (event) => event.stopPropagation();
grab.onfocus = hold;
grab.onblur = $('back').onblur = () => setTimeout(letGo);
grab.onkeydown = (event) => {
  const photo = grip.now;
  if (!photo || event.metaKey || event.ctrlKey || event.altKey) return;
  if (event.key === 'Escape') { if (grip.drag) undoDrag(); else grab.blur(); return; }
  if (grip.drag) return;
  const step = (event.shiftKey ? 50 : 10) * film.unit;
  const [right, down] = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[event.key] ?? [];
  const grows = { '+': 1.05, '=': 1.05, '-': 1 / 1.05, _: 1 / 1.05 }[event.key];
  if (event.key === '0') { event.preventDefault(); reset(); return; }
  if (right === undefined && !grows) return;
  event.preventDefault();
  pause();
  const spot = grows ? { ...spotOf(photo), width: photo.width * grows }
    : { ...spotOf(photo), x: photo.x + right * step / phone.clientWidth, y: photo.y + down * step / phone.clientHeight };
  put(photo, kept(photo, spot), true);
};
function reset() {
  if (!grip.now?.own) return;
  pause();
  grab.focus({ preventScroll: true });
  put(grip.now, null, true);
}
// Pressing it does not let go of the photo.
$('back').onpointerdown = $('back').onmousedown = (event) => event.preventDefault();
$('back').onclick = reset;
// Goes to where a photo is on the video.
function showPhoto(id) {
  const shown = film.plan?.photos.find((one) => one.id === id);
  if (!shown || film.mode === 'before') return;
  pause();
  film.fresh = false;
  seek(shown.start_us + 1000);
}

// The video is as large as fits. When the room for it changes, it glides there.
function fit(glide) {
  const card = current();
  const room = $('room').getBoundingClientRect();
  if (!card?.clip || !room.width) return;
  const shape = card.clip.width / card.clip.height;
  const high = Math.min(room.height - 24, (room.width - 48) / shape);
  const old = phone.getBoundingClientRect();
  phone.style.height = `${high}px`;
  phone.style.width = `${high * shape}px`;
  film.unit = high * shape / (1080 * card.clip.width / Math.min(card.clip.width, card.clip.height));
  phone.style.setProperty('--u', `${film.unit}px`);
  for (const id of ['title-words', 'caption-words']) $(id).shown = null;
  if (glide && old.width && !calm.matches) {
    const now = phone.getBoundingClientRect();
    const x = old.left + old.width / 2 - now.left - now.width / 2;
    const y = old.top + old.height / 2 - now.top - now.height / 2;
    if (Math.abs(x) + Math.abs(y) > 2) {
      phone.animate([{ transform: `translate(calc(-50% + ${x}px), calc(-50% + ${y}px)) scale(${old.width / now.width})` }, { transform: 'translate(-50%, -50%)' }], settle);
    }
  }
  draw();
}

// ---- The strip: the sound of the video, with its cuts -----------------------------------------------------------
const strip = { wide: 0, closedShare: 1, key: '', sounds: new Map(), closed: new Map() };
async function showStrip(card) {
  const wide = $('track').clientWidth;
  if (card.studied && !strip.sounds.has(card.id)) {
    strip.sounds.set(card.id, []);
    strip.sounds.set(card.id, await invoke('sound', { id: card.id }));
    if (chosen !== card.id) return;
  }
  const sound = strip.sounds.get(card.id) ?? [];
  const long = card.clip.duration_us;
  const cut = card.kept.reduce((sum, [, some]) => sum + some, 0);
  strip.wide = wide;
  strip.closedShare = card.kept.length ? cut / long : 1;
  const before = modeOf(card) === 'before';
  $('total').textContent = time(card.kept.length && !before ? card.cut_us : long);
  const gone = card.kept.length ? long - cut : 0;
  const cuts = pausesOf(card);
  $('gone').textContent = gone > 5e5 ? `${Math.round(gone / 1e6)} s gone` : '';
  $('gone').classList.toggle('on', !before && gone / long * wide > 60);
  const key = [card.id, wide, sound.length, card.kept.length, cut, matchMedia('(prefers-color-scheme: dark)').matches].join();
  if (key !== strip.key) {
    strip.key = key;
    let at = 0;
    let shift = 0;
    const parts = [];
    for (const [from, some] of card.kept.length ? card.kept : [[0, long]]) {
      if (from > at) { parts.push([at, from - at, 0, true]); shift += from - at; }
      parts.push([from, some, shift, false]);
      at = from + some;
    }
    if (at < long && card.kept.length) parts.push([at, long - at, 0, true]);
    $('pieces').replaceChildren(...parts.map(([from, some, moved, gap]) => piece(from, some, moved, gap, long, wide, sound)));
  }
  // The cuts are shown for a moment before they close, the first time.
  const close = (yes) => {
    $('strip').classList.toggle('closed', yes);
    for (const one of $('pieces').children) one.style.transform = `translateX(${yes ? one.closed : one.open}px)`;
    draw();
  };
  if (!card.kept.length || before) close(false);
  else if (strip.closed.get(card.id) || !cuts) close(true);
  else if (strip.closed.has(card.id)) close(false);
  else {
    strip.closed.set(card.id, false);
    close(false);
    setTimeout(() => { if (strip.closed.has(card.id)) strip.closed.set(card.id, true); if (chosen === card.id && current()?.kept.length) close(modeOf(current()) !== 'before'); }, calm.matches ? 0 : 1100);
  }
  pins(card);
}
const pausesOf = (card) => {
  let at = 0;
  let count = 0;
  for (const [from, some] of card.kept) { if (from - at > 50000) count += 1; at = from + some; }
  return count + (card.kept.length && card.clip.duration_us - at > 50000 ? 1 : 0);
};
function piece(from, some, moved, gap, long, wide, sound) {
  const width = some / long * wide;
  const element = make('div', { className: `piece ${gap ? 'gap' : ''}`, open: from / long * wide, closed: (from - moved) / long * wide });
  // A hair of space shows where two stretches meet.
  element.style.width = `${Math.max(1, width - (width > 4 && !gap ? 1.5 : 0))}px`;
  element.style.transform = `translateX(${element.open}px)`;
  if (!sound.length || width < 2) return element;
  const canvas = make('canvas');
  const dots = devicePixelRatio;
  canvas.width = width * dots;
  canvas.height = 32 * dots;
  const pen = canvas.getContext('2d');
  pen.scale(dots, dots);
  pen.fillStyle = getComputedStyle(document.documentElement).getPropertyValue(gap ? '--cut' : '--accent-ink');
  const step = 4;
  // Bars stand on one grid through the whole strip.
  for (let x = Math.ceil(from / long * wide / step) * step - from / long * wide; x < width - 1; x += step) {
    const a = Math.floor((from + x / wide * long) / long * sound.length);
    const b = Math.max(a + 1, Math.floor((from + (x + step) / wide * long) / long * sound.length));
    const loud = Math.max(...sound.slice(a, b), 0);
    const high = Math.max(2, loud ** 1.6 * 26);
    pen.beginPath();
    pen.roundRect(x, 16 - high / 2, 2.2, high, 1.1);
    pen.fill();
  }
  element.append(canvas);
  return element;
}
function pins(card) {
  const list = film.plan?.photos ?? [];
  const show = card.kept.length && card.status === 'checking' ? list : [];
  $('pins').replaceChildren(...show.map((photo) => {
    const pin = make('i');
    paint(pin, card.id, photo.id);
    pin.style.transform = `translateX(${photo.start_us / card.clip.duration_us * strip.wide}px)`;
    return pin;
  }));
}
const track = $('track');
let scrubbing = false;
let resume = false;
function scrub(event) {
  const box = track.getBoundingClientRect();
  const share = (event.clientX - box.left) / box.width / (['before', 'whole'].includes(film.mode) ? 1 : strip.closedShare);
  film.fresh = false;
  seek(Math.max(0, Math.min(1, share)) * film.long);
}
track.onpointerdown = (event) => { track.setPointerCapture(event.pointerId); scrubbing = true; resume = film.playing; pause(); scrub(event); };
track.onpointermove = (event) => { if (scrubbing) scrub(event); };
track.onpointerup = track.onpointercancel = () => { if (scrubbing && resume) play(); scrubbing = false; };
track.onkeydown = (event) => {
  const step = { ArrowRight: 1e6, ArrowUp: 1e6, ArrowLeft: -1e6, ArrowDown: -1e6 }[event.key];
  if (!step) return;
  event.preventDefault();
  film.fresh = false;
  seek(film.at + step);
};

// ---- Pictures ---------------------------------------------------------------------------------------------------
// The engine writes a line of its own, 24 high, under every picture it gives.
async function trimmed(asked) {
  const url = await asked;
  if (!url) return url;
  const image = make('img', { src: url });
  await image.decode();
  const canvas = make('canvas', { width: image.naturalWidth, height: image.naturalHeight - 24 });
  canvas.getContext('2d').drawImage(image, 0, 0);
  return canvas.toDataURL('image/jpeg', 0.92);
}
const pictures = new Map();
const picture = (id) => {
  if (!pictures.has(id)) pictures.set(id, trimmed(invoke('picture', { id })));
  return pictures.get(id);
};
const photoPictures = new Map();
const photoPicture = (id, photo) => {
  if (!photoPictures.has(photo)) photoPictures.set(photo, trimmed(invoke('photo_picture', { id, photo })));
  return photoPictures.get(photo);
};
const paint = (element, id, photo) => photoPicture(id, photo).then((url) => { if (url) element.style.backgroundImage = `url(${url})`; });
// The photo itself, with its transparent parts. Where the window cannot read its kind, the engine's picture of it.
async function photoFile(id, photo, element) {
  const file = await invoke('photo_file', { id, photo });
  if (element.photo !== photo) return;
  element.onerror = async () => { element.onerror = null; const url = await photoPicture(id, photo); if (element.photo === photo && url) element.src = url; };
  if (file) element.src = convertFileSrc(file); else element.onerror();
}
function photoTile(id, photo) {
  const tile = make('span', { className: `photo ${photo.status}`, title: photo.name });
  if (photo.status === 'unusable') tile.append(icon('warn'));
  if (photo.status === 'ready') paint(tile, id, photo.id);
  return tile;
}
function takeAway(id, photo) {
  const off = make('button', { className: 'off', onclick: () => invoke('remove_photo', { id, photo: photo.id }) }, icon('close'));
  off.setAttribute('aria-label', `Remove ${photo.name}`);
  return off;
}

// ---- The list of videos -----------------------------------------------------------------------------------------
const rows = new Map();
function newRow(card) {
  const ring = () => { const circle = document.createElementNS('http://www.w3.org/2000/svg', 'circle'); for (const [k, v] of Object.entries({ cx: 8, cy: 8, r: 6.5, pathLength: 100 })) circle.setAttribute(k, v); return circle; };
  const row = { badge: make('span', { className: 'badge' }), thumb: make('span', { className: 'thumb' }), name: make('b'), state: make('small') };
  row.ring = icon('check');
  row.ring.replaceChildren(ring(), ring());
  row.thumb.append(row.badge);
  row.main = make('button', { className: 'card', onclick: () => choose(card.id) }, row.thumb, make('span', { className: 'lines' }, row.name, row.state));
  const off = make('button', { className: 'row-off', onclick: () => remove(card.id) }, icon('close'));
  off.setAttribute('aria-label', `Remove ${card.name}`);
  row.name.dir = 'auto';
  off.title = 'Remove from the list';
  row.root = make('li', {}, row.main, off);
  row.root.dataset.id = card.id;
  $('cards').append(row.root);
  return row;
}
const said = (card) => ({
  opening: () => ['Opening'],
  ready: () => [`${time(card.clip.duration_us)}, ready`],
  waiting: () => ['Waiting'],
  working: () => [card.stage === 'Stopping' ? 'Stopping' : `Working, ${Math.round(card.progress * 100)}%`],
  checking: () => [card.photos.length ? 'Place the photos' : 'Check the words', 'you'],
  done: () => [`Done, ${time(card.cut_us ?? card.clip.duration_us)}`],
  failed: () => ['Did not work', 'bad'],
  unusable: () => ['Cannot be opened', 'bad'],
}[card.status]());
function showRows(cards) {
  for (const [id, row] of rows) if (!cards.some((card) => card.id === id)) { row.root.remove(); rows.delete(id); }
  cards.forEach((card, i) => {
    if (!rows.has(card.id)) rows.set(card.id, newRow(card));
    const row = rows.get(card.id);
    // One that was put back has its old place.
    if ($('cards').children[i] !== row.root) $('cards').insertBefore(row.root, $('cards').children[i]);
    row.root.setAttribute('aria-current', card.id === chosen);
    const name = card.title.trim().replace(/\s+/g, ' ') || card.name;
    if (row.name.textContent !== name) { row.name.textContent = name; row.main.title = card.name; }
    const [text, kind = ''] = said(card);
    row.state.textContent = text;
    row.state.className = kind;
    const badge = card.status === 'done' ? 'check' : making(card) ? 'ring' : ['failed', 'unusable'].includes(card.status) ? 'warn' : '';
    if (row.shown !== badge) {
      row.shown = badge;
      row.badge.classList.toggle('on', !!badge);
      if (badge) row.badge.replaceChildren(badge === 'ring' ? row.ring : icon(badge));
    }
    if (badge === 'ring') row.ring.lastChild.style.strokeDashoffset = 100 - card.progress * 100;
    if (card.has_picture && !row.asked) { row.asked = true; picture(card.id).then((url) => { if (url) row.thumb.style.backgroundImage = `url(${url})`; }); }
  });
}
$('cards').onkeydown = (event) => {
  const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
  if (!step) return;
  event.preventDefault();
  const at = view.cards.findIndex((card) => card.id === chosen) + step;
  if (view.cards[at]) { choose(view.cards[at].id); rows.get(chosen).main.focus(); }
};
function choose(id) {
  if (chosen === id) return;
  closeWord();
  closeSongs();
  chosen = id;
  phone.classList.remove('finished');
  document.querySelector('[name=versus][value=after]').checked = true;
  show(view);
}
function remove(id) {
  const at = view.cards.findIndex((card) => card.id === id);
  if (at < 0) return;
  const name = view.cards[at].title.trim().replace(/\s+/g, ' ') || view.cards[at].name;
  const stopped = making(view.cards[at]);
  const next = view.cards[at + 1] ?? view.cards[at - 1];
  if (id === chosen) { closeWord(); chosen = next?.id ?? null; }
  invoke('remove', { id });
  toast(`\u201c${name.length > 40 ? `${name.slice(0, 38)}\u2026` : name}\u201d was ${stopped ? 'stopped and ' : ''}removed.`, 'Undo', async () => {
    if (!await invoke('restore', { id })) return;
    await refresh();
    choose(id);
  });
}
// Starts one video, or all that are ready. When they could not be saved, the folder is asked for first.
async function start(id, noSong = false) {
  try { await invoke('start', { id, noSong }); folderBad(''); } catch (error) { folderBad(error); }
}
function folderBad(text) {
  $('folder-bad').textContent = text;
  $('folder-bad').hidden = !text;
  $('folder').classList.toggle('wrong', !!text);
  if (!text) return;
  if ($('compose').hidden) { toast(text); return; }
  if ($('more-part').hidden) $('more').click();
  $('folder').scrollIntoView({ behavior: calm.matches ? 'auto' : 'smooth', block: 'center' });
  $('folder').focus({ preventScroll: true });
}

// ---- The panel --------------------------------------------------------------------------------------------------
const title = $('title');
const grow = () => { title.style.height = 'auto'; title.style.height = `${title.scrollHeight}px`; };
title.oninput = async () => {
  grow();
  const card = current();
  if (!card) return;
  card.title = title.value;
  showRows(view.cards);
  film.titled = true;
  await invoke('set_title', { id: card.id, title: title.value });
  plan();
  // A finished video may be different now.
  if (card.status === 'done') refresh();
};

function addPhotosButton(id, first) {
  const add = make('button', { className: `photo-add ${first ? 'first' : ''}`, title: 'Add photos', onclick: () => invoke('pick_photos', { id }) }, icon(first ? 'photo' : 'plus'), ...(first ? ['Add photos'] : []));
  add.setAttribute('aria-label', 'Add photos');
  return add;
}
function showPhotos(card) {
  const fresh = card.status === 'done' && card.changed && card.photos.some((photo) => photo.word === null);
  const there = card.status === 'done' && card.photos.some((photo) => photo.word !== null);
  const key = JSON.stringify([card.id, card.photos.map((photo) => [photo.id, photo.status]), card.status, fresh, there]);
  if (key === showPhotos.key) return;
  showPhotos.key = key;
  const bad = card.photos.find((photo) => photo.status === 'unusable');
  const hint = bad ? `${bad.name}: ${bad.error}`
    : fresh ? 'Press Make again, then click the word where it appears.'
    : there ? 'Click a photo to go to it. On the video you can drag it, or pull its corners.'
    : card.photos.length && card.status !== 'done' ? 'After the cut, you click the word where each one appears.' : '';
  // Tiles that stay are not made again, so only new ones pop in.
  const kept = new Map([...$('photos').querySelectorAll('.photo')].map((tile) => [tile.dataset.key, tile]));
  $('photos').replaceChildren(...card.photos.map((photo) => {
    const name = `${photo.id}${photo.status}`;
    if (kept.has(name)) return kept.get(name);
    const tile = photoTile(card.id, photo);
    tile.dataset.key = name;
    tile.append(takeAway(card.id, photo));
    tile.onclick = (event) => { if (event.target.closest('.off')) return; showPhoto(photo.id); if (grip.now?.id === photo.id) grab.focus({ preventScroll: true }); };
    return tile;
  }), addPhotosButton(card.id, !card.photos.length));
  $('photo-hint').textContent = hint;
  $('photo-hint').hidden = !hint;
  $('photo-hint').classList.toggle('bad', !!bad);
}

// The song of the video, or the button for one.
function showSong(card) {
  const [coming, much] = card.song_coming ?? [];
  const key = JSON.stringify([card.id, card.song?.id, card.song?.title, card.song_before, coming, much && Math.round(much * 100), card.song_error]);
  if (key === showSong.key) return;
  showSong.key = key;
  const note = card.song_error ?? (coming ? `Getting \u201c${coming}\u201d${much ? `, ${Math.round(much * 100)}%` : ''}` : card.song && card.song_before ? 'The song of your last video. Keep it, change it or take it away.' : '');
  $('song-note').textContent = note;
  $('song-note').hidden = !note;
  $('song-note').classList.toggle('bad', !!card.song_error);
  const shape = JSON.stringify([card.id, card.song?.id]);
  if (shape === showSong.shape) return;
  showSong.shape = shape;
  if (!card.song) {
    $('song').replaceChildren(make('button', { id: 'song-open', className: 'photo-add first', onclick: openSongs }, icon('song'), 'Add song'));
    return;
  }
  const change = Object.assign(button('Change', openSongs), { id: 'song-open' });
  change.setAttribute('aria-label', `Change the song, now ${card.song.title}`);
  const off = make('button', { className: 'off', title: 'Make this video without music', onclick: async () => { await invoke('remove_song', { id: card.id }); await refresh(); $('song-open').focus(); } }, icon('close'));
  off.setAttribute('aria-label', `Remove ${card.song.title}`);
  $('song').replaceChildren(make('div', { className: 'tune' }, icon('song'), make('b', { textContent: card.song.title, title: card.song.title, dir: 'auto' }), change, off));
}

// The list of songs. `open` is the video it is open for.
const MOODS = { happy: 'Happy', sad: 'Sad', calm: 'Calm', hype: 'Hype', serious: 'Serious', funny: 'Funny', inspiring: 'Inspiring', dark: 'Dark' };
const listing = { open: null, all: null, mood: '', key: '', rows: [], asks: null };
async function openSongs() {
  const card = current();
  if (!card || locked(card)) return;
  Object.assign(listing, { open: card.id, mood: '', key: '' });
  invoke('choosing_song', { open: true });
  show(view);
  await showSongs();
  $('tunes').scrollTop = 0;
  // The one that is chosen comes into sight.
  const on = listing.rows.find((row) => row.root.classList.contains('on'));
  (on?.main ?? $('own-song')).focus({ preventScroll: true });
  on?.root.scrollIntoView({ block: 'nearest' });
  invoke('check_songs');
  // Without internet it is asked for again, so songs come back by themselves.
  clearInterval(listing.asks);
  listing.asks = setInterval(() => { if (listing.all?.online === false) invoke('check_songs'); }, 8000);
}
function closeSongs(back = false) {
  if (listing.open === null) return;
  listing.open = null;
  clearInterval(listing.asks);
  invoke('choosing_song', { open: false });
  if (!back) return;
  show(view);
  $('song-open')?.focus();
}
async function showSongs() {
  const id = listing.open;
  listing.all = await invoke('songs');
  if (id === null || listing.open !== id) return;
  const { songs, own, recent } = listing.all;
  const moods = Object.keys(MOODS).filter((mood) => songs.some((one) => one.moods.includes(mood)));
  if (!moods.includes(listing.mood)) listing.mood = '';
  const every = [...songs, ...own];
  const lately = recent.map((one) => every.find((other) => other.id === one));
  const parts = listing.mood ? [['', songs.filter((one) => one.moods.includes(listing.mood))]]
    : [['Used last', lately], ['My songs', own], [lately.length || own.length ? 'All songs' : '', songs]].filter(([, some]) => some.length);
  const key = JSON.stringify([listing.mood, moods, parts.map(([name, some]) => [name, some.map((one) => one.id)])]);
  if (key !== listing.key) {
    const top = $('tunes').scrollTop;
    const at = listing.rows.find((row) => row.root.contains(document.activeElement))?.of;
    listing.key = key;
    listing.rows = [];
    $('moods').hidden = moods.length < 2;
    const had = document.activeElement?.closest?.('#moods');
    $('moods').replaceChildren(...['', ...moods].map((mood) => {
      const chip = make('button', { textContent: mood ? MOODS[mood] : 'All', onclick: () => { listing.mood = mood; $('tunes').scrollTop = 0; showSongs(); } });
      chip.setAttribute('aria-pressed', mood === listing.mood);
      return chip;
    }));
    if (had) $('moods').querySelector('[aria-pressed=true]').focus();
    $('tunes').replaceChildren(...parts.flatMap(([name, some]) => {
      const list = make('ul', {}, ...some.map((one) => { const row = songRow(one); listing.rows.push(row); return row.root; }));
      list.setAttribute('aria-label', name || (listing.mood ? `${MOODS[listing.mood]} songs` : 'Songs'));
      return name ? [make('h3', { className: 'head', textContent: name }), list] : [list];
    }));
    $('tunes').scrollTop = top;
    if (at) listing.rows.find((row) => row.of === at)?.main.focus({ preventScroll: true });
  }
  const card = current();
  for (const row of listing.rows) updateSong(row, every.find((one) => one.id === row.of), card);
}
function songRow(one) {
  const row = { of: one.id, sign: make('span', { className: 'sign' }), about: make('small'), state: '' };
  row.main = make('button', { className: 'sings', onclick: () => chooseSong(row.of) }, row.sign,
    make('span', { className: 'lines' }, make('b', { textContent: one.title, title: one.title, dir: 'auto' }), row.about), make('time', { textContent: time(one.seconds * 1e6) }));
  row.root = make('li', {}, row.main);
  if (one.own) {
    const off = make('button', { className: 'off', title: 'Take it off the list', onclick: () => invoke('forget_song', { song: one.id }) }, icon('close'));
    off.setAttribute('aria-label', `Take ${one.title} off the list`);
    row.root.append(off);
  }
  return row;
}
function updateSong(row, one, card) {
  const on = card.song?.id === one.id;
  const away = !one.here && one.getting === null && listing.all.online === false;
  row.root.classList.toggle('on', on);
  row.main.setAttribute('aria-pressed', on);
  row.main.setAttribute('aria-disabled', away);
  const state = one.getting !== null ? 'ring' : on ? 'check' : one.here ? 'play' : 'get';
  if (row.state !== state) {
    row.state = state;
    if (state === 'ring') {
      const svg = icon('check');
      svg.classList.add('ring');
      svg.setAttribute('viewBox', '0 0 16 16');
      svg.innerHTML = '<circle cx="8" cy="8" r="6.5" pathLength="100"/><circle cx="8" cy="8" r="6.5" pathLength="100"/>';
      row.sign.replaceChildren(svg);
    } else row.sign.replaceChildren(icon(state));
  }
  if (state === 'ring') row.sign.firstChild.lastChild.style.strokeDashoffset = 100 - one.getting * 100;
  row.about.textContent = one.getting !== null ? `Getting it, ${Math.round(one.getting * 100)}%` : away ? 'Connect to the internet to get this song.' : one.error ?? one.artist;
  row.about.classList.toggle('bad', !away && one.getting === null && !!one.error);
}
// A click on the song that is chosen plays or stops the video.
function chooseSong(id) {
  const card = current();
  const one = [...listing.all.songs, ...listing.all.own].find((other) => other.id === id);
  if (!card || !one) return;
  if (!one.here && listing.all.online === false && one.getting === null) { invoke('check_songs'); return; }
  if (card.song?.id === id && !card.song_coming && one.here) { playOrPause(); return; }
  document.querySelector('[name=versus][value=after]').checked = true;
  tune.play = { id: card.id, not: card.song?.id === id ? null : card.song?.id };
  invoke('choose_song', { id: card.id, song: id });
}
$('own-song').onclick = () => {
  const card = current();
  if (!card) return;
  tune.play = { id: card.id, not: card.song?.id };
  invoke('pick_song', { id: card.id });
};
$('listing').onkeydown = (event) => {
  if (event.key === 'Escape') { event.preventDefault(); closeSongs(true); return; }
  const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
  if (!step) return;
  const at = listing.rows.findIndex((row) => row.root.contains(document.activeElement));
  const next = listing.rows[at < 0 ? (step > 0 ? 0 : -1) : at + step];
  if (next) { event.preventDefault(); next.main.focus(); }
};
function songFoot(card) {
  const [coming, much] = card.song_coming ?? [];
  const key = JSON.stringify(['songs', card.id, card.song?.title, coming, much && Math.round(much * 20), card.song_error]);
  $('foot-meter').hidden = true;
  if (key === showFoot.key) return;
  const had = $('foot-buttons').contains(document.activeElement);
  showFoot.key = key;
  const say = coming ? `Getting \u201c${coming}\u201d` : card.song_error ?? (card.song ? `With \u201c${card.song.title}\u201d` : 'Click a song to hear it with your video.');
  $('foot-say').replaceChildren(make('span', { className: !coming && card.song_error ? 'bad' : '', textContent: say }));
  const done = button('Done', () => closeSongs(true), 'main');
  $('foot-buttons').replaceChildren(done);
  if (had) done.focus();
}

// The steps of a video being made, in the order they come.
const STEPS = {
  hear: ['Listening to what you say', ['Starting', 'Getting your song', 'Opening the video', 'Listening to what you say']],
  cut: ['Cutting the pauses', ['Cutting the quiet parts']],
  room: ['Finding room for the words', ['Finding room for the words']],
  you: ['', []],
  make: ['Making your video', ['Adding captions and title', 'Making your video']],
};
function showSteps(card) {
  const photos = card.photos.length > 0;
  const steps = Object.keys(STEPS).filter((step) => step !== 'you' || photos || settings?.check_words || settings?.broll);
  const names = { ...Object.fromEntries(Object.entries(STEPS).map(([step, [name]]) => [step, name])), you: settings?.broll ? 'You look through the B-roll' : photos ? 'You place the photos' : 'You check the words' };
  let now = steps.findIndex((step) => STEPS[step][1].includes(card.stage));
  // "Starting" comes again after the person was asked.
  if (card.cut_us !== null && now < 2) now = steps.indexOf(card.stage.startsWith('Cutting') ? 'room' : 'make');
  else if (now < 0) now = card.stage === 'Stopping' ? showSteps.now ?? 0 : -1;
  showSteps.now = now;
  $('work-title').textContent = card.title.trim() || card.name;
  const gone = card.clip.duration_us - (card.cut_us ?? 0);
  const facts = ['', card.cut_us !== null && card.kept.length ? (pausesOf(card) ? `${several(pausesOf(card), 'pause', 'pauses')} gone, ${Math.round(gone / 1e6)} s shorter` : 'There were none to cut') : ''];
  const key = JSON.stringify([card.id, now, facts, steps, names.you]);
  if (key === showSteps.key) return;
  const fresh = showSteps.id !== card.id;
  showSteps.key = key;
  showSteps.id = card.id;
  if (fresh || $('steps').children.length !== steps.length) {
    $('steps').replaceChildren(...steps.map((step) => make('li', {}, make('span', { className: 'dot' }, icon('check')), make('span', {}, make('b', { textContent: names[step] }), make('small')))));
  }
  [...$('steps').children].forEach((step, i) => {
    step.className = i < now ? 'past' : i === now ? 'now' : '';
    step.lastChild.lastChild.textContent = facts[i] ?? '';
  });
}

function showFoot(card) {
  const ready = view.cards.filter((one) => one.status === 'ready').length;
  const goAll = (kind) => { const go = button(card.status !== 'ready' && card.status !== 'opening' && card.status !== 'unusable' ? (ready > 1 ? `Make the other ${ready} videos` : 'Make the other video')
    : ready > 1 ? `Make my ${ready} videos` : 'Make my video', () => start(null), kind); go.id = 'go'; return go; };
  const { id, status } = card;
  const photos = card.photos.length > 0;
  const loose = card.photos.filter((photo) => photo.word === null && photo.status !== 'unusable').length;
  const fixed = Object.keys(card.fixes).length;
  const lost = card.lost ? `${several(card.lost, 'earlier fix fits', 'earlier fixes fit')} no word any more` : '';
  const key = JSON.stringify([id, status, card.changed, card.recut, card.output, lost, card.error, card.cut_us, photos, ready, card.stage, view.setup.status, status === 'checking' && [loose, fixed, card.photos.map((photo) => photo.status)]]);
  $('foot-meter').hidden = status !== 'working';
  if (status === 'working') $('foot-meter').firstElementChild.style.transform = `scaleX(${card.progress})`;
  if (key === showFoot.key) return;
  showFoot.key = key;
  const say = (big, small = '', bad = false) => [...(big ? [make('b', { className: bad ? 'bad' : '', textContent: big })] : []), ...(small ? [make('span', { className: bad && !big ? 'bad' : '', textContent: small })] : [])];
  const others = ready ? [goAll('wide')] : [];
  const where = (kind) => button(mac ? 'Show in Finder' : 'Show in folder', () => reveal(id), kind);
  const stop = () => button('Stop', () => { delete showFoot.key; invoke('cancel', { id }); });
  const [words, buttons] = {
    opening: () => { const go = goAll('main'); go.disabled = !ready; return [[], [go]]; },
    ready: () => [[], [goAll('main')]],
    waiting: () => [say('', view.setup.status === 'downloading' ? 'Starts when the speech tools are here.' : card.cut_us !== null ? 'Next in line.' : 'Waiting for its turn.'), [stop()]],
    working: () => [say('', card.stage === 'Stopping' ? 'Stopping' : ''), [stop()]],
    checking: () => {
      const finish = button('Finish the video', async () => { await closeWord(); invoke('words_checked', { id }); }, 'main');
      finish.id = 'finish';
      finish.disabled = card.photos.some((photo) => photo.status === 'opening');
      return [say('', [loose && `${several(loose, 'photo has', 'photos have')} no word yet and will be left out`, fixed && `${several(fixed, 'word', 'words')} changed`, lost].filter(Boolean).join(', ')), [stop(), finish]];
    },
    done: () => {
      const redo = button('Make again', () => start(id), card.changed ? 'main' : '');
      if (card.changed) {
        redo.id = 'again';
        return [say('Make it again to use your changes', card.recut ? 'The pauses are cut again then. The finished video is still the old one.' : 'This is how it will look. The finished video is still the old one.'), [where(''), redo, ...others]];
      }
      return [say('Your video is ready', [card.cut_us && `${time(card.clip.duration_us)} is now ${time(card.cut_us)}.`, lost && `${lost}.`].filter(Boolean).join(' ')), [redo, where('main'), ...others]];
    },
    failed: () => [say('', card.error, true), [...(card.output ? [where('')] : []), button('Try again', () => start(id), 'main'),
      ...(card.bad_song ? [button('Make it without music', () => start(id, true), 'wide')] : []), ...others]],
    unusable: () => [[], [...(ready ? [goAll('main')] : [button('Remove it from the list', () => remove(id), 'main')])]],
  }[status]();
  $('foot-say').replaceChildren(...words);
  $('foot-buttons').replaceChildren(...buttons);
}
async function reveal(id) {
  if (await invoke('reveal', { id })) return;
  $('foot-say').replaceChildren(make('span', { className: 'bad', textContent: 'The finished video is no longer there. Press Make again.' }));
}

// ---- Everything together ----------------------------------------------------------------------------------------
const seen = new Map();
// How often each was finished when it was last shown.
const made = new Map();
function show(next) {
  view = next;
  showUpdate();
  const { setup, cards } = view;
  const fresh = cards.filter((card) => !seen.has(card.id));
  if (!cards.some((card) => card.id === chosen)) chosen = cards[0]?.id ?? null;
  // New videos come to the front, unless one is being worked on by hand.
  if (fresh.length && seen.size && current()?.status !== 'checking') { closeWord(); chosen = fresh[0].id; }
  // So does one that waits for the person, when nothing is being done with the present one.
  const typing = ['INPUT', 'TEXTAREA'].includes(document.activeElement?.tagName) && document.activeElement.type !== 'radio';
  const asks = cards.find((card) => card.status === 'checking' && seen.get(card.id) !== 'checking');
  if (asks && making(current()) && !typing) chosen = asks.id;
  const card = current();
  const was = card && seen.get(card.id);
  for (const id of seen.keys()) if (!cards.some((one) => one.id === id)) { seen.delete(id); strip.sounds.delete(id); strip.closed.delete(id); pictures.delete(id); }
  for (const one of cards) {
    if (!one.kept.length) strip.closed.delete(one.id);
    seen.set(one.id, one.status);
  }

  const failed = setup.status === 'failed';
  $('setup').hidden = setup.status === 'ready';
  $('setup').classList.toggle('failed', failed);
  $('setup-retry').hidden = !failed;
  $('setup-title').hidden = failed;
  $('setup-title').textContent = 'Getting the speech tools, only this once.';
  $('setup-text').textContent = failed ? setup.error : `${(setup.progress * 1.3).toFixed(2)} of 1.3 GB. ${!card ? 'You can already add videos.' : ['waiting', 'working'].includes(card.status) ? 'Your video starts by itself after that.' : 'You can already type titles.'}`;
  $('setup-bar').style.transform = `scaleX(${setup.progress})`;

  const classes = document.body.classList;
  const before = [classes.contains('empty'), classes.contains('many'), classes.contains('checking')].join();
  classes.toggle('empty', !card);
  classes.toggle('many', cards.length > 1);
  classes.toggle('checking', card?.status === 'checking');
  const moved = before !== [!card, cards.length > 1, card?.status === 'checking'].join();
  showRows(cards);
  $('drop').hidden = !!card;
  $('show').hidden = !card;
  $('strip').hidden = !card?.clip;
  if (!card) { pause(); film.id = null; film.key = ''; video.removeAttribute('src'); video.load(); $('versus').hidden = true; checker.id = null; closeSongs(); return; }

  const open = card.status !== 'unusable';
  $('film-name').textContent = card.name;
  $('film-name').title = card.name;
  $('film-facts').textContent = card.clip ? `${time(card.clip.duration_us)}, ${size(card.clip)}` : '';
  $('versus').hidden = card.status !== 'done' || !card.kept.length;
  $('broken').hidden = open;
  $('broken').textContent = card.error ?? '';
  phone.hidden = !open || !card.clip;
  $('glow').hidden = !open;
  phone.classList.toggle('busy', making(card));

  const working = making(card);
  const checking = card.status === 'checking';
  if (listing.open !== null && (listing.open !== card.id || working || checking || !open)) closeSongs();
  const songs = listing.open !== null;
  $('listing').hidden = !songs;
  $('compose').hidden = working || checking || songs;
  $('working').hidden = !working;
  $('checking').hidden = !checking;
  $('panel-title').textContent = working ? 'Making your video' : checking ? (settings?.broll ? 'Look through the B-roll' : card.photos.length ? 'Place your photos' : 'Check the words') : songs ? 'Choose a song' : 'Your video';
  $('title-part').hidden = $('photo-part').hidden = $('song-part').hidden = !open;
  if (title.of !== card.id || (title.value !== card.title && document.activeElement !== title)) { title.of = card.id; title.value = card.title; }
  if (!$('compose').hidden) grow();
  showPhotos(card);
  showSong(card);
  if (songs) showSongs();
  if (working) showSteps(card); else delete showSteps.key;
  if (songs) songFoot(card); else showFoot(card);

  if (card.clip) {
    if (moved || fit.of !== card.id) { fit(moved && fit.of === card.id); fit.of = card.id; }
    film.loading = showFilm(card);
    showStrip(card);
    loadSong(card);
    const key = JSON.stringify([card.id, card.status, card.studied, card.kept.length, card.photos.map((photo) => [photo.id, photo.word, photo.seconds, photo.size, photo.spot]), card.fixes, card.title, settings]);
    if (key !== show.planned) { show.planned = key; plan().then(() => { if (current()) pins(current()); }); }
  }
  if (card.status === 'failed' && card.bad_folder && was && was !== 'failed') folderBad(card.error);
  if (card.status === 'done' && was && made.has(card.id) && made.get(card.id) !== card.made) {
    phone.classList.remove('finished');
    void phone.offsetWidth;
    phone.classList.add('finished');
    $('compose').scrollTop = 0;
  }
  if (card.status !== 'done') phone.classList.remove('finished');
  made.set(card.id, card.made);
  if (checking) openChecker(card); else { checker.id = null; follow.word = null; }
}

// One update at a time, and one more when something changed meanwhile.
let asking = false;
let again = false;
let asked = null;
function refresh() {
  if (asking) { again = true; return asked; }
  asking = true;
  asked = (async () => {
    try { do { again = false; show(await invoke('view')); } while (again); } finally { asking = false; }
  })();
  return asked;
}

// ---- Options ----------------------------------------------------------------------------------------------------
function showSettings() {
  document.querySelector(`[name=cuts][value=${settings.cuts}]`).checked = true;
  document.querySelector(`[name=look][value=${settings.look}]`).checked = true;
  document.querySelector(`[name=title][value=${settings.title_fades ? 'fades' : 'stays'}]`).checked = true;
  $('check').checked = settings.check_words;
  $('broll-on').checked = settings.broll;
  $('cuts-note').textContent = settings.cuts === 'tight' ? 'Almost no pauses. Fast and punchy.' : 'Long pauses go, a short breath stays.';
  $('words').replaceChildren(...settings.words.map((word) => {
    const off = make('button', { onclick: () => save({ words: settings.words.filter((w) => w !== word) }) }, icon('close'));
    off.setAttribute('aria-label', `Remove ${word}`);
    return make('span', {}, word, off);
  }));
  $('folder').children[1].textContent = settings.folder.split(/[\\/]/).filter(Boolean).slice(-2).join(' / ');
  $('folder').title = settings.folder;
  show(view);
}
async function save(change) {
  settings = await invoke('save_settings', { settings: { ...settings, ...change } });
  showSettings();
  // Finished videos may be different now.
  refresh();
}
for (const input of document.querySelectorAll('#compose input[type=radio]')) {
  input.onchange = () => save(input.name === 'title' ? { title_fades: input.value === 'fades' } : { [input.name]: input.value });
}
$('broll-on').onchange = () => save({ broll: $('broll-on').checked });
$('check').onchange = () => save({ check_words: $('check').checked });
$('add-word').onsubmit = (event) => {
  event.preventDefault();
  const word = $('new-word').value.trim();
  $('new-word').value = '';
  if (word) save({ words: [...settings.words, word] });
};
$('folder').onclick = () => invoke('pick_folder');
$('more').onclick = () => {
  const open = $('more-part').hidden;
  $('more-part').hidden = !open;
  $('more').setAttribute('aria-expanded', open);
  if (open) $('more-part').scrollIntoView({ behavior: calm.matches ? 'auto' : 'smooth', block: 'nearest' });
};

// ---- Checking the words and placing photos ----------------------------------------------------------------------
// Every correction goes to the queue at once, which keeps it when the video is stopped or made again.
const checker = { id: null, words: [], fixes: {}, spots: [], photos: [], held: null, trayShown: '' };
async function openChecker(card) {
  if (checker.id === card.id) { showRolls(card); showTray(card); return; }
  const id = card.id;
  checker.id = id;
  const words = await invoke('words', { id });
  if (checker.id !== id) return;
  Object.assign(checker, { words, fixes: { ...current().fixes }, spots: [], photos: [], held: null, trayShown: '' });
  const paragraphs = [make('p')];
  let sentences = 0;
  words.forEach((word, i) => {
    checker.spots.push(make('span', {}, wordButton(i)));
    paragraphs.at(-1).append(checker.spots[i], ' ');
    if (/[.!?\u2026]["\u201d]?$/.test(word.text) && ++sentences % 3 === 0) paragraphs.push(make('p'));
  });
  Object.assign(rolls, { key: '', place: null });
  if (settings.broll) setTab('broll');
  $('text').replaceChildren(...paragraphs);
  $('text').scrollTop = 0;
  // The word being said is marked while the video plays.
  let lit = null;
  follow.word = (at) => {
    const i = film.playing ? words.findIndex((word) => at < word.end_us) : -1;
    const next = i < 0 ? null : checker.spots[i]?.lastElementChild;
    if (next === lit) return;
    lit?.classList.remove('said');
    next?.classList.add('said');
    lit = next;
    if (next && !$('text').matches(':hover')) next.scrollIntoView({ block: 'nearest', behavior: calm.matches ? 'auto' : 'smooth' });
  };
  showRolls(current());
  showTray(current());
}

// The still without the time the engine writes below it.
async function bare(url, card) {
  if (!url) return null;
  const image = new Image();
  image.src = url;
  try { await image.decode(); } catch { return null; }
  const canvas = make('canvas', { width: image.width, height: Math.min(image.height, Math.floor((image.width * card.clip.height) / card.clip.width)) });
  canvas.getContext('2d').drawImage(image, 0, 0);
  return canvas.toDataURL('image/jpeg', 0.9);
}

// The B-roll as a list. `place` is the visual that is getting its words, with the first one once that was clicked, and
// `stills` the pictures by visual, each with its number.
const rolls = { key: '', place: null, stills: new Map(), known: new Set() };
const KINDS = { step: 'Step label', steps: 'Big step', list: 'List', words: 'Big words', quote: 'Quote', number: 'Number', not: 'Crossed out', question: 'Question', drawing: 'Drawing', own: 'Your own' };
const tab = () => document.querySelector('[name=tab]:checked').value;
function setTab(value) {
  document.querySelector(`[name=tab][value=${value}]`).checked = true;
  showTabs();
}
function showTabs() {
  const list = settings.broll && tab() === 'broll';
  $('tabs').hidden = !settings.broll;
  $('rolls').hidden = !list;
  $('tray').hidden = $('help').hidden = $('text').hidden = list;
}
for (const input of document.querySelectorAll('[name=tab]')) {
  input.onchange = async () => { rolls.place = null; await closeWord(); showTabs(); checker.trayShown = ''; showTray(current()); };
}
function rollAt(at) {
  const card = current();
  if (!settings?.broll || card?.id !== film.id || card.status !== 'checking') return null;
  const one = card.broll.find(({ time: when }) => when && at >= when[0] && at < when[1]);
  return one ? rolls.stills.get(one.id)?.url || null : null;
}
async function loadStills(card) {
  for (const one of card.broll) {
    if ((rolls.stills.get(one.id)?.still ?? 0) === one.still) continue;
    rolls.stills.set(one.id, { still: one.still, url: rolls.stills.get(one.id)?.url });
    const url = await bare(await invoke('broll_picture', { id: card.id, shot: one.id }), card);
    const now = rolls.stills.get(one.id);
    if (now.still !== one.still) continue;
    now.url = url;
    const picture = $('rolls').querySelector(`[data-shot="${one.id}"] .still`);
    if (picture) picture.style.backgroundImage = url ? `url(${url})` : '';
    draw();
  }
}
// Gives a visual its words: the text comes up, and the first and the last word are clicked.
function placeRoll(shot) {
  checker.held = null;
  rolls.place = { shot, from: null };
  setTab('words');
  checker.trayShown = '';
  showTray(current());
}
async function clickRoll(word) {
  const { shot, from } = rolls.place;
  if (from === null) {
    rolls.place.from = word;
    checker.trayShown = '';
    showTray(current());
    return;
  }
  rolls.place = null;
  await invoke('place_broll', { id: checker.id, shot, from, to: word });
  await refresh();
  setTab('broll');
  checker.trayShown = '';
  showTray(current());
  goToRoll(shot);
}
function goToRoll(shot) {
  const one = current()?.broll.find(({ id }) => id === shot);
  $('rolls').querySelector(`[data-shot="${shot}"]`)?.scrollIntoView({ block: 'nearest' });
  if (!one?.time) return;
  pause();
  film.fresh = false;
  // Where its still was taken.
  seek(one.time[1] - 200000);
}
function showRolls(card) {
  showTabs();
  if (!settings.broll) return;
  const fresh = card.broll.find((one) => !one.words && !rolls.known.has(one.id));
  card.broll.forEach((one) => rolls.known.add(one.id));
  const key = JSON.stringify([card.broll, card.fixes]);
  loadStills(card);
  if (key !== rolls.key) {
    rolls.key = key;
    const said = ([from, to]) => checker.words.slice(from, to + 1).map((word, i) => checker.fixes[from + i] ?? word.text).filter(Boolean).join(' ');
    const act = (text, label, onclick) => { const it = button(text, onclick, 'small'); it.setAttribute('aria-label', `${text}: ${label}`); return it; };
    const list = card.broll.map((one) => {
      const text = one.words ? said(one.words) : 'No words yet';
      const kind = one.file ?? KINDS[one.design?.kind] ?? 'New card';
      const note = one.error ?? (one.off ? 'Left out' : one.words && !one.time ? 'Left out: something else is on screen then' : '');
      const change = async (name, more = {}) => { await invoke(name, { id: card.id, shot: one.id, ...more }); await refresh(); goToRoll(one.id); };
      const still = make('span', { className: `still ${card.clip.width > card.clip.height ? 'lying' : ''}` });
      const url = rolls.stills.get(one.id)?.url;
      if (url) still.style.backgroundImage = `url(${url})`;
      const go = make('button', { className: 'go', title: one.words ? 'Show it on the video' : '', onclick: () => (one.words ? goToRoll(one.id) : placeRoll(one.id)) }, still,
        make('span', {}, make('b', { textContent: one.time ? `${time(one.time[0])}  ${kind}` : kind }), make('q', { textContent: text }), ...(note ? [make('small', { className: one.error ? 'bad' : '', textContent: note })] : [])));
      const row = make('div', { className: `roll ${one.off ? 'off' : ''} ${one.drawing ? 'drawing' : ''}` }, go, make('div', { className: 'does' },
        ...(one.off ? [act('Put back', text, () => change('turn_broll', { on: true }))] : [
          ...(one.words && one.choices > 1 ? [act('Swap', text, () => change('swap_broll'))] : []),
          act(one.words ? 'Change words' : 'Choose words', text, () => placeRoll(one.id)),
          act('Remove', text, () => change('turn_broll', { on: false }))])));
      row.dataset.shot = one.id;
      return row;
    });
    const focus = document.activeElement?.closest?.('.roll')?.dataset.shot;
    const top = $('rolls').scrollTop;
    $('rolls').replaceChildren(make('div', { className: 'roll-add' },
      button('Add picture or clip', () => invoke('pick_broll', { id: card.id })),
      button('Add a card', () => invoke('add_broll_card', { id: card.id }))),
    ...(list.length ? list : [make('p', { className: 'note', textContent: 'I found nothing in this video that asks for a card. You can add your own.' })]));
    $('rolls').scrollTop = top;
    if (focus) $('rolls').querySelector(`[data-shot="${focus}"] .does button`)?.focus({ preventScroll: true });
    draw();
  }
  // A new one asks for its words at once.
  if (fresh && !rolls.place) placeRoll(fresh.id);
}
// The photos above the words, and a small copy of each in front of its word.
function showTray(card) {
  if (!checker.spots.length) return;
  const isNew = (photo) => !checker.photos.some((old) => old.id === photo.id);
  const next = card.photos.find((photo) => isNew(photo) && photo.status !== 'unusable' && photo.word === null);
  checker.photos = card.photos;
  if (!card.photos.some((photo) => photo.id === checker.held && photo.status !== 'unusable')) checker.held = null;
  checker.held ??= next ? next.id : null;
  const key = JSON.stringify([card.photos, checker.held, checker.fixes, rolls.place]);
  if (key === checker.trayShown) return;
  checker.trayShown = key;
  $('text').classList.toggle('placing', checker.held !== null || !!rolls.place);
  checker.spots.forEach((spot, i) => spot.classList.toggle('from', rolls.place?.from === i));
  $('help').textContent = rolls.place ? (rolls.place.from === null ? 'Click the word where it should come in.' : 'Now click the last word it stays for.')
    : checker.held !== null ? 'Click the word where this photo should appear.'
    : (card.photos.some((photo) => photo.word !== null) ? 'On the video, drag a photo to move it and pull its corners to resize it. ' : '') + 'Click a word to fix it, or empty it to hide it. Dotted words are the ones I was less sure about. The sound never changes.';
  const pickUp = (photo) => { checker.held = checker.held === photo.id ? null : photo.id; showTray(card); if (photo.word !== null) showPhoto(photo.id); };
  const add = make('button', { className: 'tray-add', onclick: () => invoke('pick_photos', { id: card.id }) }, icon('plus'), 'Add photos');
  $('tray').replaceChildren(...card.photos.map((photo) => {
    if (photo.status === 'unusable') {
      return make('div', { className: 'placed' }, photoTile(card.id, photo), make('small', { textContent: photo.error }), takeAway(card.id, photo));
    }
    const held = photo.id === checker.held;
    const where = photo.word === null ? (held ? 'Now click its word' : 'No word yet')
      : held ? 'Click its new word' : `On \u201c${checker.fixes[photo.word] || checker.words[photo.word].text}\u201d`;
    const pick = make('button', { className: 'pick', onclick: () => pickUp(photo) }, photoTile(card.id, photo), make('b', { textContent: where }));
    pick.setAttribute('aria-pressed', held);
    pick.setAttribute('aria-label', `${photo.name}. ${where}`);
    const stay = make('select', { onchange: (event) => invoke('place_photo', { id: card.id, photo: photo.id, word: photo.word, seconds: Number(event.target.value) }) },
      ...[2, 3, 5, 8].map((s) => make('option', { value: s, textContent: `${s} seconds`, selected: s === photo.seconds })));
    stay.setAttribute('aria-label', `How long ${photo.name} stays`);
    return make('div', { className: `placed ${held ? 'held' : ''}` }, pick, stay, takeAway(card.id, photo));
  }), add);
  document.querySelectorAll('#text .pin').forEach((pin) => pin.remove());
  for (const photo of card.photos.filter((photo) => photo.word !== null && photo.status !== 'unusable')) {
    const pin = make('button', { className: 'pin', title: 'Click to move this photo to another word', onclick: () => pickUp(photo) }, photoTile(card.id, photo));
    pin.setAttribute('aria-label', `${photo.name}, click to move it to another word`);
    checker.spots[photo.word].querySelector(':scope > :last-child').before(pin);
  }
}
async function placeHeld(word) {
  const photo = checker.photos.find((one) => one.id === checker.held);
  const next = checker.photos.find((one) => one.id !== photo.id && one.word === null && one.status !== 'unusable');
  checker.held = next ? next.id : null;
  await invoke('place_photo', { id: checker.id, photo: photo.id, word, seconds: photo.seconds });
  await refresh();
  await plan();
  // The video shows the photo where it was just put.
  showPhoto(photo.id);
}
function wordButton(i) {
  const { text, sure } = checker.words[i];
  const fix = checker.fixes[i];
  const kind = fix === undefined ? (sure < 0.65 ? 'unsure' : '') : fix ? 'changed' : 'hidden';
  return make('button', { textContent: fix || text, className: kind,
    onclick: (event) => (rolls.place ? clickRoll(i) : checker.held === null ? editWord(i, event.currentTarget) : placeHeld(i)) });
}
let openWord = null;
const closeWord = () => { openWord?.(true); return closeWord.saved; };
function editWord(i, from) {
  pause();
  film.fresh = false;
  seek(checker.words[i].start_us + 1000);
  const input = make('input', { value: from.classList.contains('hidden') ? '' : from.textContent, maxLength: 60 });
  input.setAttribute('aria-label', `Fix \u201c${checker.words[i].text}\u201d`);
  input.size = Math.max(4, input.value.length + 1);
  input.oninput = () => { input.size = Math.max(4, input.value.length + 1); };
  let open = true;
  const { id, fixes } = checker;
  const close = openWord = (keep) => {
    if (!open) return null;
    open = false;
    openWord = null;
    const text = input.value.trim().replace(/\s+/g, ' ');
    if (keep && text === checker.words[i].text) delete fixes[i];
    else if (keep) fixes[i] = text;
    const word = wordButton(i);
    input.replaceWith(word);
    closeWord.saved = keep ? invoke('fix_word', { id, word: i, text: fixes[i] ?? null }).then(() => { refresh(); plan(); }) : null;
    return word;
  };
  input.onblur = () => close(true);
  input.onkeydown = (event) => {
    if (event.key !== 'Enter' && event.key !== 'Escape') return;
    event.preventDefault();
    event.stopPropagation();
    close(event.key === 'Enter')?.focus();
  };
  from.replaceWith(input);
  input.focus();
  input.select();
}
// Arrow keys go from word to word.
$('text').onkeydown = (event) => {
  const step = { ArrowRight: 1, ArrowLeft: -1 }[event.key];
  if (!step || event.target.tagName === 'INPUT') return;
  const at = checker.spots.indexOf(event.target.closest('#text span')) + step;
  const next = checker.spots[at]?.lastElementChild;
  if (next) { event.preventDefault(); next.focus(); }
};

// ---- Buttons, menus and keys ------------------------------------------------------------------------------------
const acts = {
  add: () => invoke('pick_videos'),
  photos: () => { const card = current(); if (card && card.status !== 'unusable' && !locked(card)) invoke('pick_photos', { id: card.id }); },
  make: () => ($('again') ?? $('go') ?? $('finish'))?.click(),
  reveal: () => { const card = current(); if (card?.output && ['done', 'failed'].includes(card.status)) reveal(card.id); },
  remove: () => { if (chosen !== null) remove(chosen); },
  about: () => { if (!$('about').open) $('about').showModal(); },
  updates: () => openUpdate(),
};
$('drop').onclick = $('add').onclick = $('side-add').onclick = acts.add;
$('remove').onclick = acts.remove;
$('about-open').onclick = acts.about;
$('about-close').onclick = () => $('about').close();
$('leave-stay').onclick = () => $('leave').close();
$('leave-quit').onclick = () => invoke('quit');
listen('quit', ({ payload: words }) => {
  closeWord();
  $('leave-text').textContent = words ? 'You are not done yet. The words you fixed and the photos you placed are lost when you quit.'
    : 'A video is still being made. It stops when you quit.';
  if (!$('leave').open) $('leave').showModal();
});
$('setup-retry').onclick = () => invoke('retry_setup');
listen('menu', ({ payload }) => { if (update.state !== 'installing') acts[payload]?.(); });
addEventListener('keydown', (event) => {
  const typing = ['INPUT', 'TEXTAREA', 'SELECT'].includes(event.target.tagName) && !['radio', 'checkbox'].includes(event.target.type);
  if (event.key === ' ' && !typing && event.target.tagName !== 'BUTTON' && event.target.type !== 'checkbox' && current()) {
    event.preventDefault();
    $('play').click();
  }
  // In a text field these keys delete text, so they are not in the menu.
  if (mac && event.metaKey && event.key === 'Backspace' && !typing && !document.querySelector('dialog[open]')) { event.preventDefault(); acts.remove(); }
  // A Mac has the others in its menus.
  if (mac || !event.ctrlKey) return;
  const act = { o: event.shiftKey ? 'photos' : 'add', O: 'photos', Enter: 'make' }[event.key];
  if (act) { event.preventDefault(); acts[act](); }
});
new ResizeObserver(() => { fit(false); const card = current(); if (card?.clip) showStrip(card); }).observe($('room'));
matchMedia('(prefers-color-scheme: dark)').onchange = () => { const card = current(); if (card?.clip) showStrip(card); hush(); };

// A sentence with its pauses, which close when a video comes near. The first time they close by themselves.
function hush() {
  const parts = [[8, 17, 26, 14, 21, 9], 7, [12, 28, 18, 24, 11], 5, [17, 26, 13, 22, 8], 9, [10, 24, 16]];
  $('hush').replaceChildren(...parts.map((part) => (Array.isArray(part)
    ? make('b', {}, ...part.map((high) => make('i', { style: `height:${high}px` })))
    : make('b', { className: 'quiet' }, ...Array.from({ length: part }, () => make('i'))))));
}
function closeHush(yes) {
  const parts = [...$('hush').children];
  const gaps = parts.map((part) => (part.classList.contains('quiet') ? part.offsetWidth + 3 : 0));
  const all = gaps.reduce((sum, gap) => sum + gap, 0);
  let before = 0;
  parts.forEach((part, i) => {
    part.style.transform = yes ? (gaps[i] ? 'scaleX(0)' : `translateX(${all / 2 - before}px)`) : '';
    part.style.opacity = yes && gaps[i] ? 0 : 1;
    before += gaps[i];
  });
}
hush();
setTimeout(() => closeHush(true), 1400);
$('drop').onpointerenter = () => closeHush(false);
$('drop').onpointerleave = () => closeHush(true);

// ---- Files over the window: videos go anywhere, photos onto the video they belong to ----------------------------
let photosOver = false;
let songOver = false;
const takes = (card) => card && card.status !== 'unusable' && !locked(card);
function cardAt([x, y]) {
  const id = Number(document.elementFromPoint(x, y)?.closest('#cards li')?.dataset.id);
  const card = view.cards.find((one) => one.id === (id || chosen));
  return takes(card) ? card.id : null;
}
function aim(at) {
  const id = (photosOver || songOver) && at ? cardAt(at) : null;
  for (const [one, row] of rows) row.root.classList.toggle('target', one === id);
  document.body.classList.toggle('photo-target', photosOver && id !== null && id === chosen);
  document.body.classList.toggle('song-target', songOver && id !== null && id === chosen);
}
function drag(files) {
  document.body.classList.toggle('dragging', !!files?.videos);
  photosOver = !!files?.photos.length;
  songOver = !!files?.song;
  $('veil').firstElementChild.textContent = 'Drop to add';
  aim(files?.at);
}
let toastEnds;
function toast(text, act = '', onclick = null) {
  const [words, undo] = $('toast').children;
  const end = () => $('toast').classList.remove('on');
  words.textContent = text;
  undo.textContent = act;
  undo.hidden = !act;
  undo.onclick = () => { end(); onclick(); };
  $('toast').classList.add('on');
  clearTimeout(toastEnds);
  toastEnds = setTimeout(end, act ? 10000 : 5000);
}
async function dropPhotos({ photos, at }) {
  await refresh();
  const id = cardAt(at);
  if (id !== null && await invoke('add_photos', { id, paths: photos })) { choose(id); return; }
  toast(view.cards.length ? 'This video is being made. Add photos when it is done.' : 'Add your video first, then drop the photos on it.');
}
async function dropSong({ song: path, at }) {
  await refresh();
  const id = cardAt(at);
  if (id === null) { toast(view.cards.length ? 'This video is being made. Add the song when it is done.' : 'Add your video first, then drop the song on it.'); return; }
  choose(id);
  tune.play = { id, not: current().song?.id };
  invoke('add_song', { id, path });
}
listen('song-dropped', ({ payload }) => dropSong(payload));
listen('dragging', ({ payload }) => drag(payload));
listen('dragged', ({ payload }) => aim(payload));
listen('photos-dropped', ({ payload }) => dropPhotos(payload));
listen('already', async ({ payload: ids }) => {
  await refresh();
  const card = view.cards.find((one) => one.id === ids[0]);
  if (!card) return;
  choose(card.id);
  toast(ids.length > 1 ? `${ids.length} of these videos are already in the list.` : `${card.name} is already in the list.`);
});
listen('settings', ({ payload }) => { settings = payload; folderBad(''); showSettings(); });
listen('changed', refresh);

// ---- A new version of the app -----------------------------------------------------------------------------------
// The page asks GitHub when it opens and otherwise only does what is clicked: look, then download and install.
const update = { state: 'none', version: '', offer: null, place: null, done: 0, total: 0, error: '', key: '' };
const busy = () => view.cards.some(making);
function showUpdate() {
  const { state, version, offer } = update;
  const share = update.total ? update.done / update.total : 0;
  const news = offer ? { downloading: `Updating, ${Math.round(share * 100)}%`, ready: 'Finish the update' }[state] ?? `Update to ${offer.version}` : '';
  $('update-open').textContent = news || 'Check for updates';
  $('update-open').classList.toggle('news', !!news);
  const mb = (bytes) => (bytes / 1e6).toFixed(0);
  if (state === 'downloading') {
    $('update-meter').firstElementChild.style.transform = `scaleX(${share})`;
    $('update-small').textContent = update.total ? `${mb(update.done)} of ${mb(update.total)} MB` : 'Starting';
  }
  const wait = busy() && ['found', 'ready'].includes(state);
  const key = JSON.stringify([state, version, offer, update.place, update.error, wait]);
  if (key === update.key) return;
  update.key = key;
  const close = () => $('update').close();
  const no = (text, onclick = close) => button(text, onclick);
  const yes = (text, onclick, off = false) => Object.assign(button(text, onclick, 'main'), { disabled: off });
  const have = `You have Breezetake ${version}.`;
  const waits = 'A video is being made. You can update when it is done.';
  const [head, text, small, buttons] = {
    none: () => ['', '', '', []],
    checking: () => ['Looking for a new version', have, '', [no('Close')]],
    latest: () => ['You are up to date', `Breezetake ${version} is the newest version.`, '', [yes('Done', close)]],
    found: () => (update.place ? [`Breezetake ${offer.version} is here`, update.place, '', [yes('Close', close)]]
      : [`Breezetake ${offer.version} is here`, wait ? waits : have,
        'It is downloaded from GitHub, put in place of this one and opened. Your settings and finished videos stay.',
        [no('Not now'), yes('Update now', downloadUpdate, wait)]]),
    downloading: () => [`Getting Breezetake ${offer.version}`, 'You can go on working. It opens again by itself when nothing is unfinished.', $('update-small').textContent, [no('Stop', () => invoke('stop_update')), yes('Hide', close)]],
    ready: () => ['Ready to install', wait ? waits : 'Breezetake closes for a moment and opens again.', '', [no('Not now'), yes('Install', () => installUpdate(false), wait)]],
    words: () => ['Install the update now?', 'You are not done yet. The words you fixed and the photos you placed are lost when Breezetake opens again.', '',
      [no('Install anyway', () => installUpdate(true)), yes('Keep going', () => { setUpdate('ready'); close(); })]],
    installing: () => [`Installing Breezetake ${offer.version}`, 'It opens again by itself in a moment.', '', []],
    failed: () => ['That did not work', update.error, '', [no('Close'), yes('Try again', () => retryUpdate(offer))]],
  }[state]();
  $('update-title').textContent = head;
  $('update-text').textContent = text;
  const lines = state === 'found' ? offer.notes : [];
  $('update-notes').replaceChildren(...lines.map((line) => make('li', { textContent: line })));
  $('update-notes').hidden = !lines.length;
  $('update-meter').hidden = state !== 'downloading';
  $('update-small').textContent = small;
  $('update-small').hidden = !small;
  $('update-buttons').replaceChildren(...buttons);
  $('update-buttons').hidden = !buttons.length;
  if ($('update').open) focusUpdate();
}
const focusUpdate = () => ($('update-buttons').querySelector('.main:not(:disabled)') ?? $('update-title')).focus();
function setUpdate(state, more = {}) {
  Object.assign(update, { state }, more);
  showUpdate();
}
function openUpdate() {
  if (document.querySelector('dialog[open]')) return;
  $('update').showModal();
  // What was found when the app opened can be old by now.
  if (['downloading', 'ready', 'installing'].includes(update.state)) focusUpdate(); else checkUpdate();
}
async function checkUpdate() {
  if (update.state === 'checking') return;
  const known = update.offer;
  setUpdate('checking');
  try {
    const offer = await invoke('check_update');
    const place = offer && await invoke('update_place');
    setUpdate(offer ? 'found' : 'latest', { offer, place });
  } catch (error) { setUpdate('failed', { offer: known, error }); }
}
// The answer from GitHub may be better now, so it is asked again. Yes was said to this version only.
async function retryUpdate(offer) {
  await checkUpdate();
  if (offer && update.state === 'found' && !update.place && update.offer.version === offer.version) downloadUpdate();
}
async function downloadUpdate() {
  setUpdate('downloading', { done: 0, total: 0 });
  try {
    if (!await invoke('download_update')) { setUpdate('found'); return; }
  } catch (error) { setUpdate('failed', { error }); return; }
  // Who hid the window or began something else in the meantime is not interrupted.
  if ($('update').open && !busy()) installUpdate(false); else setUpdate('ready');
}
async function installUpdate(lose) {
  await closeWord();
  setUpdate('installing');
  try {
    const left = await invoke('install_update', { lose });
    if (left) setUpdate(left === 'words' ? 'words' : 'ready');
  } catch (error) { setUpdate('failed', { error }); $('update').open || $('update').showModal(); }
}
$('update-open').onclick = openUpdate;
$('update').oncancel = (event) => { if (update.state === 'installing') event.preventDefault(); };
$('update').onclose = () => { if (['latest', 'failed'].includes(update.state)) setUpdate(update.offer ? 'found' : 'none'); };
listen('update', ({ payload }) => { if (update.state === 'downloading') setUpdate('downloading', payload); });
window.__TAURI__.app.getVersion().then((version) => {
  update.version = version;
  $('version').textContent = `Version ${version}`;
  if (localStorage.version && localStorage.version !== version) toast(`Breezetake is now version ${version}.`);
  localStorage.version = version;
});
// Quietly: without internet nobody hears of it.
setTimeout(async () => {
  if (update.state !== 'none') return;
  const offer = await invoke('check_update').catch(() => null);
  if (!offer || update.state !== 'none') return;
  setUpdate('found', { offer });
}, 3000);
invoke('settings').then((saved) => { settings = saved; showSettings(); });
refresh();
