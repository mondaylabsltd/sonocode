<script lang="ts">
	import { onMount } from 'svelte';
	import { t as tr, type Key } from '#lib/i18n';
	import { fmtBytes, fmtTime } from '#lib/format';
	import { BUILD } from '#lib/build';
	import { RecvController, TEXT_NAME } from '#lib/recv/receiver.svelte';
	import { isJson, formatJson, linkParts, safeName } from '#lib/text-view';
	import Seo from '#lib/ui/Seo.svelte';
	import TopBar from '#lib/ui/TopBar.svelte';
	import Footer from '#lib/ui/Footer.svelte';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();
	const lang = $derived(data.lang);
	const t = (key: Key, vars?: Record<string, string | number>) => tr(lang, key, vars);

	let rx = $state<RecvController | null>(null);
	let canvas = $state<HTMLCanvasElement>();
	let copied = $state(false);
	let secure = $state(true);

	const st = $derived(rx?.status ?? null);
	const prog = $derived(st?.progress ?? null);
	const heard = $derived(!!st?.sender && st.sender.age < 4);
	const frac = $derived(
		prog && prog.needed ? Math.min(1, prog.received / prog.needed) : prog && prog.done ? 1 : 0
	);
	// payload bytes per second over the last 10 s (168-byte packets)
	const rate = $derived(st ? (st.recent * 168) / Math.min(10, Math.max(1, st.seconds)) : 0);
	const left = $derived(
		prog && prog.needed && rate > 0 ? ((prog.needed - prog.received) * 168) / rate : NaN
	);
	const advice = $derived(rx ? rx.advice : { kind: 'none' as const });
	const res = $derived(rx?.result ?? null);
	const json = $derived(res?.text != null && isJson(res.text));
	const speedName = (s: string) => t(`speed${s[0].toUpperCase()}${s.slice(1)}` as Key);

	onMount(() => {
		const c = new RecvController();
		rx = c;
		(window as unknown as { __rx: RecvController }).__rx = c;
		secure = window.isSecureContext && !!navigator.mediaDevices;
		console.info('SonoCode', BUILD);
		let raf = 0;
		const draw = () => {
			raf = requestAnimationFrame(draw);
			paint(c);
		};
		raf = requestAnimationFrame(draw);
		const onVisible = () => document.visibilityState === 'visible' && c.wakeUp();
		document.addEventListener('visibilitychange', onVisible);
		return () => {
			cancelAnimationFrame(raf);
			document.removeEventListener('visibilitychange', onVisible);
			c.destroy();
		};
	});

	// what the microphone hears, 1–8 kHz
	let spec: Uint8Array<ArrayBuffer> | null = null;
	const smooth = new Float32Array(48);
	function paint(c: RecvController) {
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
		if (a) {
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
		g.fillStyle = heard ? '#5ee6c3' : '#3a4258';
		for (let i = 0; i < n; i++) {
			const v = Math.max(0.02, smooth[i]);
			const bh = v * h * 0.62;
			g.beginPath();
			g.roundRect(i * bw + bw * 0.22, h * 0.42 - bh / 2, bw * 0.56, bh, bw * 0.28);
			g.fill();
		}
	}

	async function copy() {
		if (!res?.text) return;
		try {
			await navigator.clipboard.writeText(res.text);
			copied = true;
			setTimeout(() => (copied = false), 1500);
		} catch {
			/* not allowed */
		}
	}
</script>

<Seo {lang} page="recv" title={t('titleRecv')} description={t('descRecv')} />

<div class="app">
	<TopBar {lang} page="recv" />
	<main>
		<h1>{t('recvTitle')}</h1>

		{#if res}
			<div class="panel" data-result>
				<div class="row">
					<span class="pill live">{t('doneIn', { t: fmtTime(res.seconds) })}</span>
					<span class="tip grow">{fmtBytes(res.bytes.length)}</span>
				</div>
				{#if res.text != null}
					{#if res.name !== TEXT_NAME}<p class="tip">{safeName(res.name)}</p>{/if}
					{#if json}
						<div class="reader mono">
							<!-- eslint-disable-next-line svelte/no-at-html-tags -- formatJson escapes every token -->
							{@html formatJson(res.text, { html: true }).join('\n')}
						</div>
					{:else}
						<div class="reader" data-text>
							{#each linkParts(res.text) as p, i (i)}{#if p.href}<a
										href={p.href}
										rel="external noopener noreferrer"
										target="_blank">{p.text}</a
									>{:else}{p.text}{/if}{/each}
						</div>
					{/if}
				{:else if res.mime.startsWith('image/') && res.mime !== 'image/svg+xml'}
					<img class="preview" src={res.url} alt={safeName(res.name)} />
				{:else}
					<div class="filecard">
						<span class="icon">{safeName(res.name).split('.').pop()?.slice(0, 4)}</span>
						<b>{safeName(res.name)}</b>
					</div>
				{/if}
				<div class="row" style="margin-top:14px">
					{#if res.text != null}
						<button type="button" class="btn primary" onclick={copy}
							>{copied ? t('copied') : t('copy')}</button
						>
					{/if}
					<a
						class="btn"
						class:primary={res.text == null}
						href={res.url}
						download={safeName(res.name)}>{t('save')}</a
					>
					<button type="button" class="btn ghost" onclick={() => rx?.again()}>{t('again')}</button>
				</div>
			</div>
		{:else if !rx || rx.state === 'idle' || rx.state === 'denied' || rx.state === 'error'}
			<div class="panel">
				<h2 style="margin:0 0 6px;font-size:19px">{t('recvStartTitle')}</h2>
				<p class="tip" style="margin-bottom:16px">{t('recvStartDesc')}</p>
				{#if !secure}<p class="tip err">{t('notSecure')}</p>{/if}
				{#if rx?.state === 'denied'}<p class="tip err">{t('denied')}</p>{/if}
				{#if rx?.state === 'error'}<p class="tip err">{t('failed')} {rx.error}</p>{/if}
				<button type="button" class="btn primary big" onclick={() => rx?.start()}
					>{rx?.state === 'denied' || rx?.state === 'error'
						? t('tryAgain')
						: t('recvStart')}</button
				>
			</div>
		{:else}
			<div class="stage">
				<canvas bind:this={canvas} aria-hidden="true"></canvas>
				<div class="over">
					<div class="name">
						{prog?.name ? safeName(prog.name) : heard ? t('heard') : t('listening')}
					</div>
					<span class="pill" class:live={heard}>{heard ? t('heard') : t('listening')}</span>
				</div>
			</div>

			{#if prog && prog.needed}
				<div class="field">
					<div class="row">
						<span class="grow"
							>{fmtBytes(Math.min(prog.size ?? 0, (prog.size ?? 0) * frac))} / {fmtBytes(
								prog.size ?? 0
							)}
							{t('receivedOf')}</span
						>
						<span class="tip">{isFinite(left) ? t('eta', { t: fmtTime(left) }) : ''}</span>
					</div>
					<div class="bar"><i style={`width:${(frac * 100).toFixed(1)}%`}></i></div>
				</div>
			{:else if !heard}
				<p class="tip">{t('waiting')}</p>
			{/if}

			<div class="stats">
				<div class="stat">
					<span>{t('quality')}</span><b>{st?.sender ? `${st.sender.snr.toFixed(0)} dB` : '–'}</b>
				</div>
				<div class="stat">
					<span>{t('senderSpeed')}</span><b>{st?.sender ? st.sender.name : '–'}</b>
				</div>
				<div class="stat">
					<span>{t('rateNow')}</span><b>{rate ? `${fmtBytes(rate)}/s` : '–'}</b>
				</div>
				<div class="stat">
					<span>{t('level')}</span><b
						>{st ? `${(20 * Math.log10(st.level + 1e-9)).toFixed(0)} dB` : '–'}</b
					>
				</div>
			</div>

			{#if advice.kind === 'weak'}
				<div class="advice warn">{t('adviceWeak')}</div>
			{:else if advice.kind === 'faster' && advice.speed}
				<div class="advice">{t('adviceFaster', { s: speedName(advice.speed) })}</div>
			{/if}
			{#if rx.checksumFails}<p class="tip err">{t('checksum')}</p>{/if}

			<div class="row">
				<button type="button" class="btn" onclick={() => rx?.stop()}>{t('recvStop')}</button>
				{#if st?.drift != null}<span class="tip">{t('clock')}: {st.drift.toFixed(0)} ppm</span>{/if}
			</div>
		{/if}
	</main>
	<Footer {lang} />
</div>
