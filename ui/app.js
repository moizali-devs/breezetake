// The window. What a video goes through is decided in crates/pipeline; this only shows it and passes clicks on.
const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const $ = (id) => document.getElementById(id);
const mac = navigator.userAgent.includes('Mac');
const make = (tag, set = {}, ...inside) => {
  const element = Object.assign(document.createElement(tag), set);
  element.append(...inside);
  return element;
};

// Loud bars and hushed ones, like a sentence with pauses.
for (const h of [22, 46, 70, 40, 58, 26, 0, 0, 0, 0, 34, 78, 52, 66, 30, 0, 0, 0, 48, 72, 36, 60, 24]) {
  $('wave').append(make('i', { className: h ? '' : 'hush', style: h ? `height:${h}px` : '' }));
}

const time = (us) => {
  const seconds = Math.round(us / 1e6);
  return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, '0')}`;
};
const size = ({ width, height, fps }) => {
  const short = Math.min(width, height);
  return `${short >= 2160 ? '4K' : `${short}p`}, ${fps} fps`;
};

// Cards stay the same elements from one update to the next, so a title being typed is never disturbed.
const cards = new Map();

function newCard(card) {
  const title = make('textarea', { rows: 1, maxLength: 120, placeholder: 'Type a title, or leave it empty', value: card.title });
  title.setAttribute('aria-label', `Title for ${card.name}`);
  const fit = () => { title.style.height = 'auto'; title.style.height = `${title.scrollHeight + 2}px`; };
  title.addEventListener('input', () => { fit(); invoke('set_title', { id: card.id, title: title.value }); });
  const view = {
    title, fit,
    thumb: make('div', { className: 'thumb' }),
    name: make('span', { className: 'name', textContent: card.name, title: card.name }),
    facts: make('span', { className: 'facts' }),
    remove: make('button', { className: 'link', textContent: 'Remove', onclick: () => invoke('remove', { id: card.id }) }),
    photos: make('div', { className: 'photos' }),
    state: make('div', { className: 'state' }),
    shown: '',
  };
  view.root = make('li', {}, view.thumb,
    make('div', { className: 'body' }, make('div', { className: 'top' }, view.name, view.facts, view.remove), title, view.photos, view.state));
  view.root.dataset.id = card.id;
  $('cards').append(view.root);
  fit();
  return view;
}

// Photos. Their small pictures are fetched once and used on the card and beside the words.
const pictures = new Map();
function photoTile(id, photo) {
  const tile = make('span', { className: `photo ${photo.status}`, title: photo.name });
  if (photo.status !== 'ready') { tile.textContent = photo.status === 'opening' ? '' : '!'; return tile; }
  if (!pictures.has(photo.id)) pictures.set(photo.id, invoke('photo_picture', { id, photo: photo.id }));
  pictures.get(photo.id).then((url) => { if (url) tile.style.backgroundImage = `url(${url})`; });
  return tile;
}
function takeAway(id, photo) {
  const off = make('button', { className: 'off', textContent: '\u00d7', onclick: () => invoke('remove_photo', { id, photo: photo.id }) });
  off.setAttribute('aria-label', `Remove ${photo.name}`);
  return off;
}
const addPhotos = (id) => make('button', { className: 'link', textContent: 'Add photos', onclick: () => invoke('pick_photos', { id }) });
// Once the words are checked and the video is being drawn, its photos stay as they are.
const locked = (card) => ['waiting', 'working'].includes(card.status) && card.cut_us !== null;

function showPhotos(view, card) {
  if (card.status !== 'done') view.made = card.photos.map((photo) => photo.id);
  const key = JSON.stringify([card.photos.map((photo) => [photo.id, photo.status]), card.status, locked(card)]);
  if (key === view.photosShown) return;
  view.photosShown = key;
  const bad = card.photos.find((photo) => photo.status === 'unusable');
  const fresh = card.photos.some((photo) => !view.made.includes(photo.id));
  const hint = bad ? `${bad.name}: ${bad.error}`
    : card.status === 'done' && fresh ? 'Press Make again to put it in the video.'
    : card.status === 'ready' && card.photos.length ? 'After the cut, you click the word where each one appears.' : '';
  view.photos.hidden = card.status === 'unusable' || (locked(card) && !card.photos.length);
  view.photos.replaceChildren(
    ...card.photos.map((photo) => {
      const tile = photoTile(card.id, photo);
      if (!locked(card)) tile.append(takeAway(card.id, photo));
      return tile;
    }),
    ...(locked(card) ? [] : [addPhotos(card.id)]),
    make('small', { className: bad ? 'bad' : '', textContent: hint }));
}

const button = (text, onclick, className = 'quiet') => make('button', { className, textContent: text, onclick });
const say = (text, className = '') => make('div', { className: `say ${className}`, textContent: text });

function showState(view, card) {
  const { id, status } = card;
  const photos = card.photos.length > 0;
  const key = [status, card.stage, card.error, card.cut_us, photos].join('|');
  if (key !== view.shown) {
    view.shown = key;
    const parts = {
      opening: () => [say('Opening')],
      ready: () => [say('Ready')],
      waiting: () => [say('Waiting for its turn'), button('Stop', () => invoke('cancel', { id }))],
      working: () => {
        view.bar = make('i');
        const words = say(card.stage);
        words.append(make('div', { className: 'bar' }, view.bar));
        return [words, button('Stop', () => invoke('cancel', { id }))];
      },
      checking: () => [say(photos ? 'Ready for you to place the photos' : 'Ready for you to check the words'),
        button('Stop', () => invoke('cancel', { id })), button(photos ? 'Place the photos' : 'Check the words', () => openChecker(id), 'go')],
      done: () => [
        say(card.clip && card.cut_us ? `Done. ${time(card.clip.duration_us)} is now ${time(card.cut_us)}` : 'Done', 'good'),
        button('Make again', () => invoke('start', { id })),
        button(mac ? 'Show in Finder' : 'Show in folder', async () => {
          if (!await invoke('reveal', { id })) view.state.firstChild.textContent = 'The finished video is no longer there. Press Make again.';
        }, 'go')],
      failed: () => [say(card.error, 'bad'), button('Try again', () => invoke('start', { id }))],
      unusable: () => [say(card.error, 'bad')],
    }[status]();
    view.state.replaceChildren(...parts);
  }
  if (status === 'working' && view.bar) view.bar.style.width = `${card.progress * 100}%`;
}

let shownCards = [];
function show({ setup, cards: list }) {
  shownCards = list;
  const failed = setup.status === 'failed';
  $('setup').hidden = setup.status === 'ready';
  $('setup').classList.toggle('failed', failed);
  $('setup-retry').hidden = !failed;
  $('setup-title').textContent = failed ? 'The speech tools are missing' : 'Getting the speech tools, only this once';
  $('setup-text').textContent = failed ? setup.error
    : `${(setup.progress * 1.3).toFixed(2)} of 1.3 GB. You can already add videos and type titles.`;
  $('setup-bar').style.width = `${setup.progress * 100}%`;

  document.body.classList.toggle('has-cards', list.length > 0);
  for (const [id, view] of cards) {
    if (!list.some((card) => card.id === id)) { view.root.remove(); cards.delete(id); }
  }
  for (const card of list) {
    if (!cards.has(card.id)) cards.set(card.id, newCard(card));
    const view = cards.get(card.id);
    view.facts.textContent = card.clip ? `${time(card.clip.duration_us)}, ${size(card.clip)}` : '';
    view.title.hidden = card.status === 'unusable';
    view.title.disabled = card.status === 'working';
    if (card.has_picture && !view.asked) {
      view.asked = true;
      invoke('picture', { id: card.id }).then((url) => { if (url) view.thumb.style.backgroundImage = `url(${url})`; });
    }
    showPhotos(view, card);
    showState(view, card);
    if (card.status !== 'checking') drafts.delete(card.id);
    if (card.id === checker.id) showTray(card);
  }

  const ready = list.filter((card) => card.status === 'ready').length;
  const busy = list.filter((card) => ['waiting', 'working'].includes(card.status)).length;
  const checks = list.filter((card) => card.status === 'checking').length;
  $('go').disabled = ready === 0;
  $('go').textContent = ready > 1 ? `Make my ${ready} videos` : 'Make my video';
  $('summary').textContent = note || [
    busy && `${busy} being made`,
    checks && `${checks} waiting for you`,
  ].filter(Boolean).join(', ') || (list.length ? '' : 'Your original videos are never changed.');
  if (checker.id !== null && !list.some((card) => card.id === checker.id && card.status === 'checking')) $('checker').close();
}

// One update at a time, and one more when something changed meanwhile.
let asking = false;
let again = false;
let note = '';
let asked = null;
function refresh() {
  if (asking) { again = true; return asked; }
  asking = true;
  asked = (async () => {
    do { again = false; show(await invoke('view')); } while (again);
    asking = false;
  })();
  return asked;
}

// Options.
let settings;
function showSettings() {
  document.querySelector(`[name=cuts][value=${settings.cuts}]`).checked = true;
  document.querySelector(`[name=look][value=${settings.look}]`).checked = true;
  document.querySelector(`[name=title][value=${settings.title_fades ? 'fades' : 'stays'}]`).checked = true;
  $('check').checked = settings.check_words;
  $('cuts-note').textContent = settings.cuts === 'tight' ? 'Almost no pauses. Fast and punchy.' : 'Long pauses go, a short breath stays.';
  $('words').replaceChildren(...settings.words.map((word) => {
    const off = make('button', { textContent: '\u00d7', onclick: () => save({ words: settings.words.filter((w) => w !== word) }) });
    off.setAttribute('aria-label', `Remove ${word}`);
    return make('span', {}, word, off);
  }));
  $('folder').textContent = settings.folder.split(/[\\/]/).filter(Boolean).slice(-2).join(' / ');
  $('folder').title = `${settings.folder}\nClick to choose another folder`;
}
async function save(change) {
  settings = await invoke('save_settings', { settings: { ...settings, ...change } });
  showSettings();
}
for (const input of document.querySelectorAll('aside input[type=radio]')) {
  input.onchange = () => save(input.name === 'title' ? { title_fades: input.value === 'fades' } : { [input.name]: input.value });
}
$('check').onchange = () => save({ check_words: $('check').checked });
$('add-word').onsubmit = (event) => {
  event.preventDefault();
  const word = $('new-word').value.trim();
  $('new-word').value = '';
  if (word) save({ words: [...settings.words, word] });
};
$('folder').onclick = () => invoke('pick_folder');

// Checking the words.
const checker = { id: null, words: [], fixes: {}, spots: [], photos: [], held: null, trayShown: '' };
// Corrections are kept when the person closes the words and comes back.
const drafts = new Map();
async function openChecker(id) {
  if (!drafts.has(id)) drafts.set(id, {});
  Object.assign(checker, { id, words: await invoke('words', { id }), fixes: drafts.get(id), spots: [], photos: [], held: null, trayShown: '' });
  const paragraphs = [make('p')];
  let sentences = 0;
  checker.words.forEach((word, i) => {
    checker.spots.push(make('span', {}, wordButton(i)));
    paragraphs.at(-1).append(checker.spots[i], ' ');
    if (/[.!?\u2026]["\u201d]?$/.test(word.text) && ++sentences % 3 === 0) paragraphs.push(make('p'));
  });
  $('text').replaceChildren(...paragraphs);
  $('text').scrollTop = 0;
  await refresh();
  showFixed();
  if (checker.id === id && !$('checker').open) $('checker').showModal();
}
// The photos above the words, and a small copy of each in front of its word.
function showTray(card) {
  const isNew = (photo) => !checker.photos.some((old) => old.id === photo.id);
  const next = card.photos.find((photo) => isNew(photo) && photo.status !== 'unusable' && photo.word === null);
  checker.photos = card.photos;
  if (!card.photos.some((photo) => photo.id === checker.held && photo.status !== 'unusable')) checker.held = null;
  checker.held ??= next ? next.id : null;
  const key = JSON.stringify([card.photos, checker.held, checker.fixes]);
  if (key === checker.trayShown) return;
  checker.trayShown = key;
  const some = card.photos.length > 0;
  $('checker-title').textContent = some ? 'Place your photos and check the words' : 'Check the words';
  $('photo-help').hidden = !some;
  $('text').classList.toggle('placing', checker.held !== null);
  const hold = (photo) => { checker.held = checker.held === photo.id ? null : photo.id; showTray(card); };
  $('tray').replaceChildren(...card.photos.map((photo) => {
    if (photo.status === 'unusable') {
      return make('div', { className: 'placed' }, photoTile(card.id, photo), make('small', { className: 'bad', textContent: photo.error }), takeAway(card.id, photo));
    }
    const held = photo.id === checker.held;
    const where = photo.word === null ? (held ? 'Now click its word' : 'No word yet')
      : held ? 'Click its new word' : `On \u201c${checker.fixes[photo.word] || checker.words[photo.word].text}\u201d`;
    const pick = make('button', { className: 'pick', onclick: () => hold(photo) }, photoTile(card.id, photo), make('b', { textContent: where }));
    pick.setAttribute('aria-pressed', held);
    pick.setAttribute('aria-label', `${photo.name}. ${where}`);
    const stay = make('select', { onchange: (event) => invoke('place_photo', { id: card.id, photo: photo.id, word: photo.word, seconds: Number(event.target.value) }) },
      ...[2, 3, 5, 8].map((s) => make('option', { value: s, textContent: `${s} seconds`, selected: s === photo.seconds })));
    stay.setAttribute('aria-label', `How long ${photo.name} stays`);
    return make('div', { className: `placed ${held ? 'held' : ''}` }, pick, stay, takeAway(card.id, photo));
  }), addPhotos(card.id));
  document.querySelectorAll('#text .pin').forEach((pin) => pin.remove());
  for (const photo of card.photos.filter((photo) => photo.word !== null && photo.status !== 'unusable')) {
    const pin = make('button', { className: 'pin', title: 'Click to move this photo', onclick: () => hold(photo) }, photoTile(card.id, photo));
    pin.setAttribute('aria-label', `${photo.name}, click to move`);
    checker.spots[photo.word].querySelector(':scope > :last-child').before(pin);
  }
  showFixed();
}
async function placeHeld(word) {
  const photo = checker.photos.find((one) => one.id === checker.held);
  const next = checker.photos.find((one) => one.id !== photo.id && one.word === null && one.status !== 'unusable');
  checker.held = next ? next.id : null;
  await invoke('place_photo', { id: checker.id, photo: photo.id, word, seconds: photo.seconds });
  refresh();
}
function wordButton(i) {
  const { text, sure } = checker.words[i];
  const fix = checker.fixes[i];
  const kind = fix === undefined ? (sure < 0.65 ? 'unsure' : '') : fix ? 'changed' : 'hidden';
  return make('button', { textContent: fix || text, className: kind, 
    onclick: (event) => (checker.held === null ? editWord(i, event.currentTarget) : placeHeld(i)) });
}
function editWord(i, from) {
  const input = make('input', { value: from.classList.contains('hidden') ? '' : from.textContent, maxLength: 60 });
  input.size = Math.max(4, input.value.length + 1);
  input.oninput = () => { input.size = Math.max(4, input.value.length + 1); };
  let open = true;
  const close = (keep) => {
    if (!open) return;
    open = false;
    const text = input.value.trim().replace(/\s+/g, ' ');
    if (keep && text === checker.words[i].text) delete checker.fixes[i];
    else if (keep) checker.fixes[i] = text;
    const word = wordButton(i);
    input.replaceWith(word);
    refresh();
    showFixed();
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
function showFixed() {
  const count = Object.keys(checker.fixes).length;
  const loose = checker.photos.filter((photo) => photo.word === null && photo.status !== 'unusable').length;
  $('fixed').textContent = [
    loose && `${loose} ${loose === 1 ? 'photo has' : 'photos have'} no word yet and will be left out`,
    count && `${count} ${count === 1 ? 'word' : 'words'} changed`,
  ].filter(Boolean).join(', ');
  $('finish').disabled = checker.photos.some((photo) => photo.status === 'opening');
}
$('later').onclick = () => $('checker').close();
$('finish').onclick = () => {
  invoke('words_checked', { id: checker.id, fixes: checker.fixes });
  $('checker').close();
};
$('checker').onclose = () => { checker.id = null; };

$('drop').onclick = () => invoke('pick_videos');
$('go').onclick = () => invoke('start', { id: null });
$('setup-retry').onclick = () => invoke('retry_setup');
$('about-open').onclick = () => $('about').showModal();
$('about-close').onclick = () => $('about').close();

listen('changed', refresh);
// Files over the window: videos go anywhere, photos onto the video they belong to.
let photosOver = false;
const takes = (id) => { const card = shownCards.find((one) => one.id === id); return card && card.status !== 'unusable' && !locked(card); };
function cardAt([x, y]) {
  if (checker.id !== null) return checker.id;
  const id = Number(document.elementFromPoint(x, y)?.closest('.cards li')?.dataset.id);
  if (id) return takes(id) ? id : null;
  const open = shownCards.filter((card) => takes(card.id));
  return shownCards.length === 1 && open.length === 1 ? open[0].id : null;
}
function aim(at) {
  const id = photosOver && at ? cardAt(at) : null;
  for (const [one, view] of cards) view.root.classList.toggle('target', one === id);
}
function drag(files) {
  document.body.classList.toggle('dragging', !!files?.videos);
  photosOver = !!files?.photos.length;
  aim(files?.at);
}
async function dropPhotos({ photos, at }) {
  await refresh();
  const id = cardAt(at);
  if (id !== null && await invoke('add_photos', { id, paths: photos })) return;
  note = shownCards.length ? 'Drop the photos on the video they belong to.' : 'Add your video first, then drop the photos on it.';
  refresh();
  setTimeout(() => { note = ''; refresh(); }, 6000);
}
listen('dragging', ({ payload }) => drag(payload));
listen('dragged', ({ payload }) => aim(payload));
listen('photos-dropped', ({ payload }) => dropPhotos(payload));
listen('settings', ({ payload }) => { settings = payload; showSettings(); });
settings = undefined;
invoke('settings').then((saved) => { settings = saved; showSettings(); });
refresh();
