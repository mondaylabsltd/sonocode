<script lang="ts">
	import { onMount } from 'svelte';
	import { t as tr, type Key } from '#lib/i18n';
	import { fmtBytes, fmtTime } from '#lib/format';
	import { BUILD } from '#lib/build';
	import { SPEED_LIST, SPEEDS, payloadRate, type Speed } from '#lib/protocol';
	import { SendController, TEXT_NAME } from '#lib/send/sender.svelte';
	import Seo from '#lib/ui/Seo.svelte';
	import TopBar from '#lib/ui/TopBar.svelte';
	import Footer from '#lib/ui/Footer.svelte';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();
	const lang = $derived(data.lang);
	const t = (key: Key, vars?: Record<string, string | number>) => tr(lang, key, vars);

	let tx = $state<SendController | null>(null);
	let canvas = $state<HTMLCanvasElement>();
	let fileInput = $state<HTMLInputElement>();
	let text = $state('');
	let dropOver = $state(false);
	let ios = $state(false);
	const source = $derived(tx ? tx.prefs.source : 'file');
	const speed = $derived<Speed>(tx ? tx.prefs.speed : 'fast');
	const volume = $derived(tx ? tx.prefs.volume : 0.9);
	const style = $derived(tx ? tx.prefs.style : 'music');
	const textBytes = $derived(new TextEncoder().encode(text).length);
	const speedName = (s: Speed) => t(`speed${s[0].toUpperCase()}${s.slice(1)}` as Key);
	const rateOf = (s: Speed) => payloadRate(SPEEDS[s].mod, SPEEDS[s].rate);

	onMount(() => {
		const c = new SendController();
		tx = c;
		console.info('SonoCode', BUILD);
		ios = /iPhone|iPad|iPod/.test(navigator.userAgent);
		let raf = 0;
		const draw = () => {
			raf = requestAnimationFrame(draw);
			paint(c);
		};
		raf = requestAnimationFrame(draw);
		const onVisible = () => document.visibilityState === 'visible' && c.wakeUp();
		document.addEventListener('visibilitychange', onVisible);
		// test hook: ?demo=<bytes> starts with random data, ?text=<message> with a message
		const q = new URLSearchParams(location.search);
		if (q.get('demo')) {
			const n = Math.max(1, Number(q.get('demo')) || 2000);
			const bytes = new Uint8Array(n);
			for (let i = 0; i < n; i += 65536) crypto.getRandomValues(bytes.subarray(i, i + 65536));
			c.start(`demo-${n}.bin`, bytes);
		} else if (q.get('text')) {
			const s = q.get('text')!;
			c.start(TEXT_NAME, new TextEncoder().encode(s), s);
		}
		return () => {
			cancelAnimationFrame(raf);
			document.removeEventListener('visibilitychange', onVisible);
			c.destroy();
		};
	});

	// the spectrum of what plays, 1–8 kHz
	let spec: Uint8Array<ArrayBuffer> | null = null;
	const smooth = new Float32Array(48);
	function paint(c: SendController) {
		const cv = canvas;
		if (!cv) return;
		const dpr = window.devicePixelRatio || 1;
		const w = Math.round(cv.clientWidth * dpr);
		const h = Math.round(cv.clientHeight * dpr);
		if (cv.width !== w || cv.height !== h) {
			cv.width = w;
			cv.height = h;
		}
		const g = cv.getContext('2d')!;
		g.clearRect(0, 0, w, h);
		const a = c.analyser;
		const n = smooth.length;
		if (a && c.playing) {
			if (!spec || spec.length !== a.frequencyBinCount) spec = new Uint8Array(a.frequencyBinCount);
			a.getByteFrequencyData(spec);
			const hz = a.context.sampleRate / a.fftSize;
			for (let i = 0; i < n; i++) {
				const f0 = 1000 * Math.pow(8, i / n);
				const f1 = 1000 * Math.pow(8, (i + 1) / n);
				let m = 0;
				for (let k = Math.floor(f0 / hz); k <= Math.ceil(f1 / hz); k++)
					m = Math.max(m, spec[k] || 0);
				smooth[i] = 0.6 * smooth[i] + 0.4 * (m / 255);
			}
		} else for (let i = 0; i < n; i++) smooth[i] *= 0.92;
		const bw = w / n;
		const grad = g.createLinearGradient(0, h, 0, 0);
		grad.addColorStop(0, '#5ee6c3');
		grad.addColorStop(1, '#7c9cff');
		g.fillStyle = grad;
		for (let i = 0; i < n; i++) {
			const v = Math.max(0.02, smooth[i]);
			const bh = v * h * 0.62;
			const x = i * bw + bw * 0.22;
			const y = h * 0.42 - bh / 2;
			g.beginPath();
			g.roundRect(x, y, bw * 0.56, bh, bw * 0.28);
			g.fill();
		}
	}

	async function startFile(f: File | undefined | null) {
		if (f && tx) tx.start(f.name || 'file', new Uint8Array(await f.arrayBuffer()));
	}
	function sendText() {
		if (text && tx) tx.start(TEXT_NAME, new TextEncoder().encode(text), text);
	}
	function stop() {
		tx?.stop();
		if (fileInput) fileInput.value = '';
	}
	function onDragOver(e: DragEvent) {
		e.preventDefault();
		dropOver = true;
	}
	function onDrop(e: DragEvent) {
		e.preventDefault();
		dropOver = false;
		const f = e.dataTransfer?.files[0];
		if (f) return startFile(f);
		const s = e.dataTransfer?.getData('text/plain');
		if (s && !tx?.sending) {
			tx?.setSource('text');
			text = s;
		}
	}
	function onPaste(e: ClipboardEvent) {
		if (!tx || tx.sending || (e.target as HTMLElement)?.tagName === 'TEXTAREA') return;
		const f = e.clipboardData?.files[0];
		if (f) return startFile(f);
		const s = e.clipboardData?.getData('text');
		if (s) {
			e.preventDefault();
			tx.setSource('text');
			text = s;
		}
	}
	function onKey(e: KeyboardEvent) {
		if (e.key === ' ' && tx?.sending && (e.target as HTMLElement)?.tagName !== 'TEXTAREA') {
			e.preventDefault();
			tx.toggle();
		}
	}
</script>

<Seo {lang} page="send" title={t('titleSend')} description={t('descSend')} />
<svelte:window
	onpaste={onPaste}
	onkeydown={onKey}
	ondragover={onDragOver}
	ondrop={onDrop}
	ondragleave={() => (dropOver = false)}
/>

<div class="app">
	<TopBar {lang} page="send" />
	<main>
		<h1>{t('sendTitle')}</h1>

		{#if !tx?.sending}
			<div class="row">
				<div class="seg" role="group" aria-label={t('sendTitle')}>
					<button
						type="button"
						aria-pressed={source === 'file'}
						onclick={() => tx?.setSource('file')}>{t('tabFile')}</button
					>
					<button
						type="button"
						aria-pressed={source === 'text'}
						onclick={() => tx?.setSource('text')}>{t('tabText')}</button
					>
				</div>
			</div>

			{#if source === 'file'}
				<button type="button" class="drop" class:over={dropOver} onclick={() => fileInput?.click()}>
					<b>{t('dropTitle')}</b>
					<p>{t('dropDesc')}</p>
				</button>
				<input
					bind:this={fileInput}
					type="file"
					class="hidden"
					onchange={(e) => startFile((e.currentTarget as HTMLInputElement).files?.[0])}
				/>
			{:else}
				<textarea bind:value={text} placeholder={t('textPh')} aria-label={t('textPh')}></textarea>
				<div class="row">
					<span class="tip grow"
						>{text ? `${[...text].length} ${t('chars')} · ${fmtBytes(textBytes)}` : ''}</span
					>
					<button
						type="button"
						class="btn primary"
						disabled={!text || tx?.preparing}
						onclick={sendText}>{t('sendText')}</button
					>
				</div>
			{/if}
		{:else}
			<div class="stage">
				<canvas bind:this={canvas} aria-hidden="true"></canvas>
				<div class="over">
					<div class="name">{tx.isText ? `${t('message')}: ${tx.label}` : tx.label}</div>
					<span class="pill" class:live={tx.playing}>{tx.playing ? t('playing') : t('paused')}</span
					>
				</div>
			</div>
			<div class="stats">
				<div class="stat"><span>{t('onAir')}</span><b>{fmtBytes(tx.payload)}</b></div>
				<div class="stat"><span>{t('onePass')}</span><b>{fmtTime(tx.estimate)}</b></div>
				<div class="stat"><span>{t('played')}</span><b>{fmtTime(tx.seconds)}</b></div>
			</div>
			<div class="row">
				<button type="button" class="btn primary" onclick={() => tx?.toggle()}
					>{tx.playing ? t('pause') : t('play')}</button
				>
				<button type="button" class="btn" onclick={stop}>{t('close')}</button>
			</div>
		{/if}

		{#if tx?.preparing}<p class="tip">{t('preparing')}</p>{/if}
		{#if tx?.error}<p class="tip err">{tx.error}</p>{/if}

		<div class="field">
			<span>{t('speed')}</span>
			<div class="speeds" role="group" aria-label={t('speed')}>
				{#each SPEED_LIST as s (s)}
					<button type="button" aria-pressed={speed === s} onclick={() => tx?.setSpeed(s)}>
						<b>{speedName(s)}</b>
						<small>{fmtBytes(rateOf(s))}/s</small>
					</button>
				{/each}
			</div>
		</div>
		<div class="field">
			<span>{t('sound')}</span>
			<div class="row">
				<div class="seg" role="group" aria-label={t('sound')}>
					<button
						type="button"
						aria-pressed={style === 'music'}
						onclick={() => tx?.setStyle('music')}>{t('styleMusic')}</button
					>
					<button
						type="button"
						aria-pressed={style === 'plain'}
						onclick={() => tx?.setStyle('plain')}>{t('stylePlain')}</button
					>
				</div>
				<span class="tip">{t('styleTip')}</span>
			</div>
		</div>
		<label class="field">
			<span>{t('volume')} · {Math.round(volume * 100)}%</span>
			<input
				type="range"
				min="0.05"
				max="1"
				step="0.05"
				value={volume}
				oninput={(e) => tx?.setVolume(Number((e.currentTarget as HTMLInputElement).value))}
			/>
		</label>
		<p class="tip">{t('sendTip')}</p>
		{#if ios}<p class="tip">{t('iosTip')}</p>{/if}
	</main>
	<Footer {lang} />
</div>
