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
    state: make('div', { className: 'state' }),
    shown: '',
  };
  view.root = make('li', {}, view.thumb,
    make('div', { className: 'body' }, make('div', { className: 'top' }, view.name, view.facts, view.remove), title, view.state));
  $('cards').append(view.root);
  fit();
  return view;
}

const button = (text, onclick, className = 'quiet') => make('button', { className, textContent: text, onclick });
const say = (text, className = '') => make('div', { className: `say ${className}`, textContent: text });

function showState(view, card) {
  const { id, status } = card;
  const key = [status, card.stage, card.error, card.cut_us].join('|');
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
      checking: () => [say('Ready for you to check the words'), button('Stop', () => invoke('cancel', { id })),
        button('Check the words', () => openChecker(id), 'go')],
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

function show({ setup, cards: list }) {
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
    showState(view, card);
  }

  const ready = list.filter((card) => card.status === 'ready').length;
  const busy = list.filter((card) => ['waiting', 'working'].includes(card.status)).length;
  const checks = list.filter((card) => card.status === 'checking').length;
  $('go').disabled = ready === 0;
  $('go').textContent = ready > 1 ? `Make my ${ready} videos` : 'Make my video';
  $('summary').textContent = [
    busy && `${busy} being made`,
    checks && `${checks} waiting for you`,
  ].filter(Boolean).join(', ') || (list.length ? '' : 'Your original videos are never changed.');
  if (checker.id !== null && !list.some((card) => card.id === checker.id && card.status === 'checking')) $('checker').close();
}

// One update at a time, and one more when something changed meanwhile.
let asking = false;
let again = false;
async function refresh() {
  if (asking) { again = true; return; }
  asking = true;
  do { again = false; show(await invoke('view')); } while (again);
  asking = false;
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
const checker = { id: null, words: [], fixes: {} };
async function openChecker(id) {
  Object.assign(checker, { id, words: await invoke('words', { id }), fixes: {} });
  const paragraphs = [make('p')];
  let sentences = 0;
  checker.words.forEach((word, i) => {
    paragraphs.at(-1).append(wordButton(i), ' ');
    if (/[.!?\u2026]["\u201d]?$/.test(word.text) && ++sentences % 3 === 0) paragraphs.push(make('p'));
  });
  $('text').replaceChildren(...paragraphs);
  $('text').scrollTop = 0;
  showFixed();
  $('checker').showModal();
}
function wordButton(i) {
  const { text, sure } = checker.words[i];
  const fix = checker.fixes[i];
  const kind = fix === undefined ? (sure < 0.65 ? 'unsure' : '') : fix ? 'changed' : 'hidden';
  return make('button', { textContent: fix || text, className: kind, onclick: (event) => editWord(i, event.currentTarget) });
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
  $('fixed').textContent = count ? `${count} ${count === 1 ? 'word' : 'words'} changed` : '';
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
listen('dragging', ({ payload }) => document.body.classList.toggle('dragging', payload));
listen('settings', ({ payload }) => { settings = payload; showSettings(); });
settings = undefined;
invoke('settings').then((saved) => { settings = saved; showSettings(); });
refresh();
