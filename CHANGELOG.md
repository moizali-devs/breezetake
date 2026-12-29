# Changelog

Breezetake is a changed version of [Nuzky](https://github.com/nuzkyapp/nuzky) 0.1.21-alpha.

## 0.7.0, 29 December 2026

- Add B-roll. Something new comes on screen every few seconds, on the word it belongs to: the steps you count, a list that builds up, a number, a quote with its key words marked, a small drawing.
- The app suggests it all from what you say. Beside the video you see a simple list: swap a card for another design, take it out, or put in your own picture or clip.
- Captions stay where they are, on top of everything. Cards over the video sit above your head or below your chin, clear of your face, the captions and the buttons of the app.
- It works without the internet and costs nothing: the cards are drawn by the app.
- Without B-roll your videos look the same as in 0.6.0.
- You can jump to any second of a finished video. Before, some Mac programs showed no picture after about 8 seconds when you jumped there; playing was always fine.

## 0.6.0, 25 December 2026

- Add a song. Pick one from a list sorted by mood and hear it with your video at once.
- Every video has its own song. A new video starts with the last one you used.
- Use my own song takes any sound file, or the sound of a video.
- The song stays quiet under your voice, repeats when the video is longer, and fades out at the end.
- Without a song nothing changes: test exports match 0.5.0 byte for byte.

## 0.5.0, 24 December 2026

- Breezetake updates itself. Click Check for updates at the bottom of the window.
- You see what is new first. Nothing is downloaded until you click Update now.
- An update never interrupts a video, and your settings stay.
- When it opens, the app asks GitHub for the newest version. It sends nothing about you.

## 0.4.0, 24 December 2026

- Drag a photo anywhere on the video, and pull one of its corners to make it larger or smaller. The finished video has it in the same place and size. Reset photo puts it back where the app had it.
- With the keys: Tab to the photo, then the arrows move it (with Shift, farther), plus and minus change its size and 0 resets it.
- A photo keeps its place on another word, with other cuts, and when you stop a video, make it again or undo its removal.
- After a video is ready, click a photo beside it to go there and move it. Make again uses the change.
- Clicking a placed photo in the list shows it on the video. The play button moves aside for a photo.
- Photos you do not drag are laid out as before: two test exports match 0.3.1 byte for byte.

## 0.3.1, 22 December 2026

- Words you corrected and photos you placed stay when you stop a video or make it again, also with other cuts. Closing the app in the middle of that asks first.
- After a video is ready, a new title, look, photo or word shows in the window at once, and Make again says that it is needed.
- A folder that cannot be saved to is noticed before the work starts, and the setting for it opens.
- A removed video can be put back with Undo.
- Stopping Make again brings back the finished video and Show in Finder.
- The preview uses the same places for the title and captions as the export.
- A title that mixes Arabic or Hebrew with English has the same order in the preview as in the export.
- An original that is deleted while it is worked on, and a video that is already in the list, are said plainly.
- What a crash leaves in your folder is deleted at the next start.
- Stronger colours for the focus ring, the cut marks and switches that are off.
- Mac: Command and Backspace delete text while you type. Command and W close the window. The question before quitting has the safe answer on Return.

## 0.3.0, 22 December 2026

- New name: Breezetake, called Talking Cut before. Your settings and the downloaded speech tools are taken over.
- A new window with the video in the middle. It plays with your title, captions and photos over it, laid out by the same code as the export, and skips the pauses as soon as they are found.
- A strip shows the sound of the video and what was cut. When a video is done, compare Before and After.
- Photos and words are placed beside the video. Click a word and the video goes there.
- Light and dark mode, Mac title bar and menus, keyboard shortcuts, and calm motion when Reduce Motion is on.
- A new icon and an About panel.
- The window fits small screens.
- The way videos are cut, captioned and exported did not change: test exports match 0.2.0 byte for byte.

## 0.2.0, 22 December 2026

- Photo pop-ups. Drop photos on a video, or pick them, then click the word where each one appears and choose how long it stays. JPG, PNG with transparency, HEIC and WebP.
- Corrections stay when you close the words with "Not now" and come back.
- Engine: a HEIC photo stored as a single picture, without tiles, is read as a photo instead of a one-frame video.
- Repository: a new README, this file, and the documents and scripts of the removed editor taken out.

## 0.1.0, 22 December 2026

- First version: cuts the pauses, writes captions in TikTok Sans, adds a title and exports in the original size and frame rate.
- Titles, three caption looks, two cut styles, a word check, own spellings and batches.
- Mac app for Apple Silicon, built and tested on GitHub.
- Taken out of Nuzky: the editor, accounts, AI panel, phone app and updater.
