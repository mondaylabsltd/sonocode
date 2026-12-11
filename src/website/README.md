# SonoCode website

The web app at <https://sonocode.link>: the home page, the sender and the receiver, in English
(at the root) and Chinese (under `/zh`). SvelteKit and Svelte 5 for Cloudflare Workers. Every page
is prerendered; scripts add the moving parts.

The protocol is not implemented here: the pages use the zero-dependency JavaScript library in
[`src/core`](../core).

```sh
bun install
bun run dev          # http://localhost:5173 (the microphone needs localhost or HTTPS)
bun run dev:https    # https://<lan-ip>:5173 for phones (self-signed certificate)
bun run build        # .svelte-kit/cloudflare: the Worker and the prerendered pages
bun run preview      # the build in the local Workers runtime, http://localhost:4173
bun run check        # types (svelte-check)
bun run lint         # prettier + eslint
bun run test:unit -- --run
bun run test:e2e     # Playwright, Chromium with a fake microphone
```

## Layout

| Path                              | What                                                                   |
| --------------------------------- | ---------------------------------------------------------------------- |
| `src/routes/[[lang=lang]]/`       | the pages; `lang` is absent (English) or `zh`                          |
| `src/lib/send/sender.svelte.ts`   | the sender: Web Audio playback without gaps, speed, volume             |
| `src/lib/send/send.worker.ts`     | the sender's ggwave messages, made off the page (`sound.ts` drives it) |
| `src/lib/recv/receiver.svelte.ts` | the receiver: microphone, AudioWorklet, worker, result                 |
| `src/lib/recv/recv.worker.ts`     | decoding off the main thread (sound -> ggwave messages -> file)        |
| `static/capture-worklet.js`       | the AudioWorklet that hands microphone samples to the worker           |
| `src/lib/i18n.ts`                 | all text, both languages, and the page paths                           |
| `src/lib/legal.ts`                | privacy policy and terms                                               |
| `e2e/`                            | Chromium receives a message from a fake microphone; sender; home page  |

## Notes

- The microphone is opened with echo cancellation, noise suppression and automatic gain off.
  Firefox cannot feed a 48 kHz context from a microphone at another rate; the receiver then uses
  the microphone's rate and the worker converts.
- The worklet is a static file: the page's CSP refuses the `data:` URL that Vite would inline.
- `_headers` allows the microphone (`Permissions-Policy: microphone=(self)`).
- `?dump` on the receive page keeps 60 s of raw microphone samples in the worker for diagnosis
  (`window.__rx.requestDump()`, then `window.__dump`).
- `?text=<message>` and `?demo=<bytes>` on the send page start a transfer at once (tests).
